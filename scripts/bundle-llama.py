#!/usr/bin/env python3
"""Copies llama.cpp's server and every library it needs into src-tauri/llama, so the
app does not depend on Homebrew. Needs `brew install llama.cpp` on the build Mac only.

The result is a folder that works from anywhere: each file finds the others next to it.
"""
import os, re, shutil, subprocess, sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
OUT = os.path.join(ROOT, "src-tauri", "llama")
SERVER = os.path.realpath("/opt/homebrew/bin/llama-server")
SEARCH = [
    os.path.join(os.path.dirname(os.path.dirname(SERVER)), "lib"),
    "/opt/homebrew/opt/ggml/lib",
    "/opt/homebrew/opt/openssl@4/lib",
    "/opt/homebrew/opt/libomp/lib",
]
BACKENDS = "/opt/homebrew/opt/ggml/libexec"
SIGNER = os.environ.get("SIGN_IDENTITY", "Voice Flow Dev")


def run(*args):
    return subprocess.run(args, check=True, capture_output=True, text=True).stdout


def libs_of(path):
    """Libraries a file loads that are not part of macOS."""
    found = []
    for line in run("otool", "-L", path).splitlines()[1:]:
        name = line.strip().split(" (")[0]
        if not name.startswith(("/usr/lib/", "/System/")):
            found.append(name)
    return found


def locate(name):
    if name.startswith("/") and os.path.exists(name):
        return os.path.realpath(name)
    base = os.path.basename(name)
    for folder in SEARCH:
        if os.path.exists(os.path.join(folder, base)):
            return os.path.realpath(os.path.join(folder, base))
    sys.exit(f"Cannot find {name}")


def copy(source, name):
    target = os.path.join(OUT, name)
    if not os.path.exists(target):
        shutil.copyfile(source, target)
        os.chmod(target, 0o755)
    return target


shutil.rmtree(OUT, ignore_errors=True)
os.makedirs(OUT)
queue = [copy(SERVER, "llama-server")]
for backend in sorted(os.listdir(BACKENDS)):
    if backend.endswith(".so"):
        queue.append(copy(os.path.join(BACKENDS, backend), backend))

done = set()
while queue:
    path = queue.pop()
    if path in done:
        continue
    done.add(path)
    for dep in libs_of(path):
        base = os.path.basename(dep)
        if base == os.path.basename(path):
            continue  # a library's own name
        if not os.path.exists(os.path.join(OUT, base)):
            queue.append(copy(locate(dep), base))

blanked = []
for path in sorted(done):
    name = os.path.basename(path)
    if name.endswith(".dylib"):
        run("install_name_tool", "-id", f"@rpath/{name}", path)
    for dep in libs_of(path):
        base = os.path.basename(dep)
        if base != name and dep != f"@rpath/{base}":
            run("install_name_tool", "-change", dep, f"@rpath/{base}", path)
    rpaths = [l.split()[1] for l in run("otool", "-l", path).splitlines() if l.strip().startswith("path ") ]
    for rpath in rpaths:
        subprocess.run(["install_name_tool", "-delete_rpath", rpath, path], capture_output=True)
    run("install_name_tool", "-add_rpath", "@loader_path", path)
    # ggml has Homebrew's backend folder built in and loads from it when the Mac has
    # one. That brings in a second copy of libomp, and the server crashes. Blank it.
    with open(path, "rb") as f:
        data = f.read()
    patched = re.sub(rb"/opt/homebrew/(?:Cellar|opt)/ggml[^\0]*libexec", lambda m: b"/dev/null".ljust(len(m[0]), b"\0"), data)
    if patched != data:
        with open(path, "wb") as f:
            f.write(patched)
        blanked.append(name)
    identity = SIGNER if subprocess.run(["security", "find-identity", "-p", "codesigning"], capture_output=True, text=True).stdout.find(SIGNER) >= 0 else "-"
    run("codesign", "-f", "-s", identity, path)

if not blanked:
    sys.exit("Did not find the built-in backend folder to blank; check how ggml was built.")
print(f"Bundled {len(done)} files into {OUT}:")
for name in sorted(os.listdir(OUT)):
    print(f"  {name}  {os.path.getsize(os.path.join(OUT, name)) / 1e6:.1f} MB")
