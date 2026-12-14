#!/usr/bin/env python3
"""Writes release/latest.json, which the app reads to find a new version.
Usage: latest-json.py <signature file> <archive name>
DOWNLOAD_URL and NOTES override where the archive is and what is said about it."""
import datetime, json, os, pathlib, sys

root = pathlib.Path(__file__).resolve().parent.parent
config = json.loads((root / "src-tauri/tauri.conf.json").read_text())
signature, archive = pathlib.Path(sys.argv[1]).read_text().strip(), sys.argv[2]
# The one address: the archive sits next to latest.json.
address = config["plugins"]["updater"]["endpoints"][0]
url = os.environ.get("DOWNLOAD_URL") or address.rsplit("/", 1)[0] + "/" + archive
latest = {
    "version": config["version"],
    "notes": os.environ.get("NOTES", ""),
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {"darwin-aarch64": {"signature": signature, "url": url}},
}
(root / "release/latest.json").write_text(json.dumps(latest, indent=2) + "\n")
if "REPLACE-ME" in url:
    print("Note: updates are not set up yet; set the address in src-tauri/tauri.conf.json.", file=sys.stderr)
