#!/usr/bin/env python3
"""The report as an older service makes it: HTML through wkhtmltopdf.
    python3 old.py people/rita.json out.pdf"""
import csv, json, os, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
WORDS = {"EN": ["What others see", "asked", "people", "Skill", "You", "Others", "What it means", "In their own words"], "LT": ["Ką mato kiti", "paklausta", "žmonių", "Įgūdis", "Jūs", "Kiti", "Ką tai reiškia", "Jų pačių žodžiais"]}
CSS = """body{font-family:'Liberation Sans';font-size:13px;line-height:18px;color:#2b2b33;margin:0}h1{font-size:28px;line-height:34px;color:#5b2a86;margin:0 0 2px}.sub{color:#77778a;margin:0 0 20px}
h2{font-size:17px;line-height:22px;color:#5b2a86;margin:24px 0 8px}table{border-collapse:collapse;width:100%}th{text-align:left;font-size:12px;color:#fff;background:#5b2a86;padding:5px 8px}td{padding:6px 8px;border-bottom:1px solid #dcd8e6;vertical-align:top}
.n{text-align:center;width:44px}.s{width:130px;font-weight:bold}.b{width:120px}.t{height:7px;background:#ece8f3;margin-top:3px;position:relative}.o{height:7px;background:#a37cc7}tr{page-break-inside:avoid}
blockquote{margin:0 0 10px;padding:6px 12px;border-left:4px solid #a37cc7;background:#f7f5fa}"""
def main(file, to):
    p = json.load(open(file, encoding="utf-8")); L = p["lang"]; w = WORDS[L]
    lib = {r["Skill"]: r for r in csv.DictReader(open(f"{HERE}/narratives.csv", encoding="utf-8"), delimiter=";")}
    band = lambda v: "1-2" if v < 2.5 else "3-3" if v < 3.5 else "4-5"
    rows = "".join(f"<tr><td class=s>{s['name']}</td><td class=n>{s['self']}</td><td class=n>{s['others']:.1f}</td><td class=b><div class=t><div class=o style='width:{s['others'] * 20:.0f}%'></div></div></td><td>{lib[s['id']][L + ' ' + band(s['others'])]}</td></tr>" for s in p["skills"])
    said = "".join(f"<blockquote>{q}</blockquote>" for q in p["quotes"])
    html = f"<!doctype html><meta charset=utf-8><style>{CSS}</style><h1>{w[0]}</h1><p class=sub>{p['name']}, {p['asked']} {w[2]} {w[1]}</p><table><thead><tr><th>{w[3]}</th><th class=n>{w[4]}</th><th class=n>{w[5]}</th><th></th><th>{w[6]}</th></tr></thead><tbody>{rows}</tbody></table><h2>{w[7]}</h2>{said}"
    with tempfile.TemporaryDirectory() as tmp:
        open(f"{tmp}/r.html", "w", encoding="utf-8").write(html)
        subprocess.run(["wkhtmltopdf", "-q", "--page-size", "A4", "-T", "18mm", "-B", "18mm", "-L", "18mm", "-R", "18mm", "--disable-smart-shrinking", f"{tmp}/r.html", os.path.abspath(to)], check=True, capture_output=True, env={**os.environ, "QT_QPA_PLATFORM": "offscreen"})
if __name__ == "__main__": main(*sys.argv[1:3])
