"""The crates inside the program, with their licences, from `cargo metadata` on standard input."""
import json
import sys

meta = json.load(sys.stdin)
# Burin's own crates are the workspace's; the patched copies in vendor/ have no source either, but
# are someone else's.
used = {node["id"] for node in meta["resolve"]["nodes"]}
own = set(meta["workspace_members"])
print("Burin is built with these open source components, each under its own licence.\n")
for name, version, licence, source in sorted((p["name"], p["version"], p.get("license") or "see its own files", p["source"]) for p in meta["packages"] if p["id"] in used and p["id"] not in own):
    patched = "" if source else " (with a small change, in vendor/)"
    print(f"{name} {version}: {licence}{patched}")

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
