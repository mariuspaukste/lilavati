#!/usr/bin/env python3
# spec: compare.moved
"""The reports in this folder against the PDFs that their old systems made, which are kept beside
them. With --old they are made again, which needs those systems (Chrome, ReportLab, LibreOffice, LaTeX).
    python3 tests/migrate/all.py [names…] [--old]"""
import glob, json, os, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
names, again, bad = [a for a in sys.argv[1:] if not a.startswith("-")], "--old" in sys.argv, []
for plan in sorted(glob.glob(f"{HERE}/*/plan.json")):
    folder = os.path.dirname(plan); name = os.path.basename(folder)
    if names and name not in names: continue
    out = os.path.join(os.environ.get("KEEP", "/tmp/lilavati-moved"), name)
    p = json.load(open(plan, encoding="utf-8"))
    if not again: p["old"] = {"folder": "old"}
    own = f"{folder}/.plan.json"
    json.dump(p, open(own, "w"))
    try: r = subprocess.run([sys.executable, f"{HERE}/../../tools/compare.py", "--plan", own, "--out", out], capture_output=True, text=True)
    finally: os.remove(own)
    lines = [l for l in r.stdout.splitlines() if " different " in l or " close " in l or " failed " in l]
    print(f"{name:12} {(r.stdout.strip().splitlines() or [r.stderr[-300:]])[-1].split('. See')[0]}")
    if r.returncode: bad.append(name); print("\n".join(lines[:12]) or r.stderr[-600:])
    elif again:
        os.makedirs(f"{folder}/old", exist_ok=True)
        for f in glob.glob(f"{out}/pdf/*.old.pdf"): os.replace(f, f"{folder}/old/{os.path.basename(f)[:-8]}.pdf")
print(f"{'WRONG: ' + ', '.join(bad) if bad else 'All moved reports are the same'}")
sys.exit(bool(bad))
