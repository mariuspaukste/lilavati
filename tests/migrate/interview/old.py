#!/usr/bin/env python3
"""The report as an office would make it: a Word template is filled, and LibreOffice prints it.
    python3 old.py people/ina.json out.pdf"""
import copy, json, os, re, shutil, subprocess, sys, tempfile
import openpyxl
from docx import Document
HERE = os.path.dirname(os.path.abspath(__file__))
def main(file, to):
    p = json.load(open(file, encoding="utf-8")); rows = list(openpyxl.load_workbook(f"{HERE}/narratives.xlsx").active.iter_rows(values_only=True))[1:]
    def say(scale, part, score):
        for s, q, band, text in rows:
            a, b = map(int, band.split("-"))
            if (s, q) == (scale, part) and a <= score <= b: return text.replace("{first}", p["person"]["first"])
    def put(par, scope):
        text = "".join(r.text for r in par.runs)
        def one(m):
            k = m[1]
            if k.startswith("say "): return say(scope["id"], re.search(r"part=(\w+)", k)[1], scope["score"])
            if k[0] in "#/": return ""
            v = scope
            if k.split(".")[0] not in v: v = p
            for q in k.split("."): v = v[q]
            return str(v)
        new = re.sub(r"\{((?:[^{}]|\{[^{}]*\})*)\}", one, text)
        if new != text:
            par.runs[0].text = new
            for r in par.runs[1:]: r.text = ""
    d = Document(f"{HERE}/template.docx")
    for t in d.tables:
        for r in list(t.rows):
            if "{#steps}" in r.cells[0].text:
                for st in p["steps"]:
                    n = copy.deepcopy(r._tr); r._tr.addprevious(n); from docx.table import _Row
                    for c in _Row(n, t).cells: [put(q, st) for q in c.paragraphs]
                r._tr.getparent().remove(r._tr)
    body = d.paragraphs; a = next(i for i, q in enumerate(body) if q.text == "{#scales}"); b = next(i for i, q in enumerate(body) if q.text == "{/scales}")
    from docx.text.paragraph import Paragraph
    for s in p["scales"]:
        for q in body[a + 1:b]:
            n = copy.deepcopy(q._p); body[a]._p.addprevious(n); put(Paragraph(n, q._parent), s)
    for q in body[a:b + 1]: q._p.getparent().remove(q._p)
    for q in d.paragraphs: put(q, {})
    foot = d.sections[0].footer.paragraphs[0]; foot.runs[0].text = foot.runs[0].text.replace("{person.name}", p["person"]["name"])
    with tempfile.TemporaryDirectory() as tmp:
        d.save(f"{tmp}/r.docx")
        subprocess.run(["soffice", f"-env:UserInstallation=file://{tmp}/u", "--headless", "--convert-to", "pdf", "--outdir", tmp, f"{tmp}/r.docx"], check=True, capture_output=True)
        shutil.copy(f"{tmp}/r.pdf", to)
if __name__ == "__main__": main(*sys.argv[1:3])
