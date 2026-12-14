#!/usr/bin/env python3
"""Writes NOTICES.txt: the licence of everything that ships inside the app.
Run after adding a dependency. Needs the Homebrew llama.cpp used for bundling."""
import glob, json, os, subprocess

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
NAMES = ("LICENSE*", "LICENCE*", "COPYING*", "NOTICE*", "THIRD-PARTY*")


def texts(folder):
    found = []
    for pattern in NAMES:
        for path in sorted(glob.glob(os.path.join(folder, pattern))):
            if os.path.isfile(path):
                with open(path, encoding="utf-8", errors="replace") as f:
                    found.append(f.read().strip())
    return found


parts = []  # (name, licence name, texts)
for name, licence, folder in [
    ("llama.cpp", "MIT", "/opt/homebrew/opt/llama.cpp"),
    ("ggml", "MIT", "/opt/homebrew/opt/ggml"),
    ("OpenSSL", "Apache-2.0", "/opt/homebrew/opt/openssl@4"),
    ("LLVM OpenMP (libomp)", "Apache-2.0 with LLVM exception", "/opt/homebrew/opt/libomp"),
]:
    found = texts(folder)
    assert found, f"no licence file in {folder}"
    parts.append((name, licence, found))

# Rust crates built into the app on this Mac.
meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--filter-platform", "aarch64-apple-darwin"],
    cwd=os.path.join(ROOT, "src-tauri")))
used = {node["id"] for node in meta["resolve"]["nodes"]}
for package in sorted(meta["packages"], key=lambda p: p["name"]):
    if package["id"] in used and package["source"]:
        folder = os.path.dirname(package["manifest_path"])
        parts.append((f"{package['name']} {package['version']}", package["license"] or "see text", texts(folder)))

# JavaScript packages built into the windows.
seen, queue = set(), list(json.load(open(os.path.join(ROOT, "package.json")))["dependencies"])
while queue:
    name = queue.pop()
    folder = os.path.join(ROOT, "node_modules", name)
    if name in seen or not os.path.isdir(folder):
        continue
    seen.add(name)
    package = json.load(open(os.path.join(folder, "package.json")))
    queue += list(package.get("dependencies", {}))
    parts.append((f"{name} {package['version']}", package.get("license", "see text"), texts(folder)))

# Many packages share a licence text; print each once and point to it.
numbers, printed = {}, []
with open(os.path.join(ROOT, "NOTICES.txt"), "w") as out:
    out.write("Wispr Blow includes the software below. Thank you to the people who wrote it.\n"
              "Speech and text models are downloaded separately; each model's page and licence\n"
              "are linked in Settings > Models. The list of speech models comes from Handy (MIT).\n\n")
    for name, licence, found in parts:
        refs = []
        for text in found:
            if text not in numbers:
                numbers[text] = len(numbers) + 1
                printed.append(text)
            refs.append(f"[{numbers[text]}]")
        out.write(f"{name}: {licence} {' '.join(refs)}\n")
    for number, text in enumerate(printed, 1):
        out.write(f"\n\n{'=' * 70}\n[{number}]\n\n{text}\n")
print(f"{len(parts)} packages, {len(printed)} licence texts")
