#!/usr/bin/env python3
"""The report as a web service would make it: HTML from a template, printed by Chrome.
    python3 old.py people/ada.json out.pdf"""
import json, os, re, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
WORDS = json.load(open(f"{HERE}/words.json", encoding="utf-8"))
CSS = """@page{size:A4;margin:18mm 20mm}*{box-sizing:border-box}body{margin:0;font:11pt/1.5 'Liberation Sans';color:#22303c}
h1{font:bold 26pt/1.15 'Liberation Serif';margin:0 0 4pt;color:#123b4a}.sub{color:#5f6f7a;margin:0 0 18pt}
h2{font:bold 18pt/1.2 'Liberation Serif';color:#123b4a;margin:0 0 8pt;padding-bottom:4pt;border-bottom:1.5pt solid #d8a13a;break-after:avoid}
section{break-before:page}p{margin:0 0 8pt}.lead{font-style:italic;color:#44555f}
h3{font:bold 11.5pt/1.3 'Liberation Sans';margin:10pt 0 2pt;break-after:avoid;color:#123b4a}
.bars{width:100%;border-collapse:collapse;margin:0 0 16pt}.bars td{padding:4pt 0;vertical-align:middle}.bars .n{width:44mm;font-weight:bold}.bars .v{width:14mm;text-align:right}
.track{height:9pt;background:#e8edf0}.fill{height:9pt;background:#2b7a8c}.fill.high{background:#1f5a3f}.fill.low{background:#b06a2c}
.mine{background:#f3f6f7;border-left:3pt solid #2b7a8c;padding:8pt 10pt;margin:0 0 10pt;break-inside:avoid}.mine p{margin:0}"""

def html(p):
    lang = p["language"]; w = WORDS[lang]
    texts = {d["domain"]: d for d in json.load(open(f"{HERE}/narratives/{lang}.json", encoding="utf-8"))}
    level = lambda s: "low" if s < 40 else "high" if s > 60 else "neutral"
    paras = lambda t: "".join(f"<p>{' '.join(x.split())}</p>" for x in re.split(r"(?:<br\s*/?>\s*){2,}", t) if x.strip())
    bar = lambda s: f"<div class=track><div class='fill {level(s)}' style='width:{s}%'></div></div>"
    o = [f"<!doctype html><html lang={lang}><meta charset=utf-8><style>{CSS}</style><h1>{w['title']}</h1><p class=sub>{p['person']['name']} · {p['date']}</p><p>{w['intro']}</p><table class=bars>"]
    for d in "OCEAN": o.append(f"<tr><td class=n>{texts[d]['title']}<td>{bar(p['scores'][d]['score'])}<td class=v>{p['scores'][d]['score']}")
    o.append("</table>")
    for d in "OCEAN":
        t, s = texts[d], p["scores"][d]
        o.append(f"<section><h2>{t['title']}</h2><p class=lead>{t['shortDescription']}</p>" + paras(t["description"]))
        o.append(f"<div class=mine>{paras(next(r['text'] for r in t['results'] if r['score'] == level(s['score'])))}</div><table class=bars>")
        for f in t["facets"]: o.append(f"<tr><td class=n>{f['title']}<td>{bar(s['facets'][int(f['facet']) - 1])}<td class=v>{s['facets'][int(f['facet']) - 1]}")
        o.append("</table>" + "".join(f"<h3>{f['title']}</h3>{paras(f['text'])}" for f in t["facets"]) + "</section>")
    return "".join(o)

def main(file, to):
    with tempfile.TemporaryDirectory() as tmp:
        open(f"{tmp}/r.html", "w", encoding="utf-8").write(html(json.load(open(file, encoding="utf-8"))))
        chrome = os.environ.get("CHROME") or "chromium"
        subprocess.run([chrome, "--headless=new", "--no-sandbox", "--disable-gpu", f"--user-data-dir={tmp}/c", "--no-pdf-header-footer", f"--print-to-pdf={os.path.abspath(to)}", f"file://{tmp}/r.html"], check=True, capture_output=True)

if __name__ == "__main__": main(*sys.argv[1:3])
