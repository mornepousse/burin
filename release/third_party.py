"""The crates inside the program, with their licences, from `cargo metadata` on standard input."""
import json
import sys

meta = json.load(sys.stdin)
# Burin's own crates have no source: they come from nowhere else.
used = {node["id"] for node in meta["resolve"]["nodes"]}
print("Burin is built with these open source components, each under its own licence.\n")
for name, version, licence in sorted((p["name"], p["version"], p.get("license") or "see its own files") for p in meta["packages"] if p["id"] in used and p["source"]):
    print(f"{name} {version}: {licence}")

# The single-line fonts carry their notice, which must go with them.
print("\nSingle-line fonts (assets/fonts/single-line/).\n")
with open("assets/fonts/single-line/LICENCES.txt", encoding="utf-8") as notice:
    print(notice.read())
print("\nSingle-line fonts (assets/fonts/*.jhf, and some of assets/fonts/single-line/): the Hershey fonts.\n")
with open("assets/fonts/HERSHEY-NOTICE.txt", encoding="utf-8") as notice:
    print(notice.read())

# The interface letter is Noto Sans, under the SIL Open Font License, whose text must go with it.
print("\nInterface font (assets/fonts/NotoSans-Medium-latin.ttf): Noto Sans.\n")
with open("assets/fonts/NOTO-OFL.txt", encoding="utf-8") as notice:
    print(notice.read())
