#!/usr/bin/env python3
# spec: pdf.standard, pdf.looks
"""Checks PDFs of every example and of the hard cases in tests/cases with
programs that aren't ours. What it needs: pikepdf, numpy, Pillow, poppler
(pdftotext, pdftoppm) and qpdf. With --verapdf COMMAND it also asks veraPDF,
the reference checker, about PDF/A-2a and PDF/UA-1.

    python3 tests/pdf.py target/release/lilavati [names…] [--verapdf "docker run …"]
"""
import argparse, collections, glob, html, os, re, subprocess, sys, tempfile
import pikepdf

HERE = os.path.dirname(os.path.abspath(__file__))
p = argparse.ArgumentParser()
p.add_argument("lilavati")
p.add_argument("names", nargs="*")
p.add_argument("--verapdf")
p.add_argument("--keep", help="folder for the files")
args = p.parse_args()
out = args.keep or tempfile.mkdtemp()
os.makedirs(out, exist_ok=True)
bad = []
run = lambda *a: subprocess.run(a, capture_output=True, text=True)


def tags(node, pdf, up=()):
    """Every tag with those above it."""
    if isinstance(node, pikepdf.Array):
        for k in node:
            yield from tags(k, pdf, up)
    elif isinstance(node, pikepdf.Dictionary) and "/S" in node:
        yield node, up
        if "/K" in node:
            yield from tags(node.K, pdf, up + (str(node.S),))


def structure(name, pdf):
    """The points of the Matterhorn Protocol (PDF Association) that a program can decide."""
    say = lambda s: bad.append(f"{name}: {s}")
    root = pdf.Root
    numbers = root.StructTreeRoot.ParentTree.Nums
    parents = {int(numbers[i]): numbers[i + 1] for i in range(0, len(numbers), 2)}
    all_tags = list(tags(root.StructTreeRoot.K, pdf))
    owned = collections.defaultdict(set)
    level = 0
    for t, up in all_tags:
        role, kids = str(t.S), t.get("/K", [])
        for k in kids if isinstance(kids, pikepdf.Array) else [kids]:
            if isinstance(k, int):
                owned[t.Pg.objgen].add((k, t.objgen))
            elif "/Obj" in k:
                if role != "/Link": say(f"28-011 a link is in {role}")
                if parents.get(int(k.Obj.StructParent)).objgen != t.objgen: say("a link and its tag don't find each other")
        if role == "/Figure" and not str(t.get("/Alt", "")): say("13-004 a figure without words")
        if re.fullmatch("/H[1-6]", role):
            now = int(role[2])
            if now > level + 1: say(f"14-003 heading {now} comes after {level}")
            level = now
        if role == "/TR" and up[-1] != "/Table" or role in ("/TD", "/TH") and up[-1] != "/TR": say(f"15 {role} in {up}")
        if role == "/TH" and "/Scope" not in t.A: say("15-003 a heading of a table that doesn't say of what")
        if role == "/Table": table(t, say)
    if not root.get("/Lang"): say("11-006 no language")
    if not root.ViewerPreferences.DisplayDocTitle: say("07-001 the title isn't shown")
    about = root.Metadata.read_bytes().decode()
    if "<pdfuaid:part>1<" not in about: say("06-002 not marked as PDF/UA")
    if not re.search(r'<rdf:li xml:lang="x-default">[^<]+<', about): say("06-003 no title")
    for n, page in enumerate(pdf.pages):
        marks, deep, saved, font = [], [], 0, None
        for ops, op in pikepdf.parse_content_stream(page):
            op = str(op)
            if op in ("BDC", "BMC"):
                deep.append(ops)
                if op == "BDC" and "/MCID" in ops[1]: marks.append(int(ops[1].MCID))
            elif op == "EMC":
                deep.pop()
            elif op in ("q", "Q"):
                saved += 1 if op == "q" else -1
                if saved < 0: say(f"page {n + 1}: Q without q")
            elif op == "Tf":
                font = str(ops[0])
            elif op == "TJ":
                for s in ops[0]:
                    if isinstance(s, pikepdf.String) and b"\0\0" in [bytes(s)[i:i + 2] for i in range(0, len(bytes(s)), 2)]:
                        say(f"31-030 page {n + 1}: a letter that {font} doesn't have")
            if op in ("TJ", "f", "S", "s", "Do", "B") and not any(str(d[0]) == "/Artifact" or len(d) > 1 and "/MCID" in d[1] for d in deep):
                say(f"01-005 page {n + 1}: {op} is neither tagged nor decoration")
        if deep or saved: say(f"page {n + 1}: something isn't closed")
        if marks != sorted(set(marks)): say(f"page {n + 1}: marks {marks[:20]}")
        tree = parents.get(int(page.StructParents), [])
        if {(m, tree[m].objgen) for m in marks if m < len(tree)} != owned[page.objgen]: say(f"page {n + 1}: the tree and the page disagree")
        for a in page.get("/Annots", []):
            if str(a.Subtype) == "/Link" and (not str(a.get("/Contents", "")) or int(a.StructParent) not in parents): say("28-012 a link that says nothing")
    for f in {f.objgen: f for page in pdf.pages for f in page.Resources.get("/Font", {}).values()}.values():
        text = f.ToUnicode.read_bytes().decode()
        known = set(re.findall(r"^<(\w{4})><", text, re.M))
        used = f.DescendantFonts[0].W
        lost = {f"{int(used[i]):04X}" for i in range(0, len(used), 2)} - known
        if lost: say(f"10-001 {f.BaseFont} letters without a meaning: {sorted(lost)[:5]}")


def table(t, say):
    """Rows are equally long once merged cells are counted."""
    taken = collections.defaultdict(set)
    rows = list(t.K)
    for y, r in enumerate(rows):
        x = 0
        for c in r.get("/K", []):
            a = c.get("/A", {})
            w, h = int(a.get("/ColSpan", 1)), int(a.get("/RowSpan", 1))
            while x in taken[y]: x += 1
            for dy in range(h):
                for dx in range(w):
                    if x + dx in taken[y + dy]: say("15-005 cells on top of each other")
                    taken[y + dy].add(x + dx)
    wide = {len(taken[y]) for y in range(len(rows))}
    if len(wide) > 1 or len(taken) != len(rows): say(f"15-004 rows of {sorted(wide)} cells, {len(taken)} for {len(rows)}")


def archive(name, path):
    """PDF/A-2b as pikepdf sees it. It doesn't know the mark of PDF/UA and expects B where we say A.
    Gradients it can't judge and says so; veraPDF does."""
    try:
        from pikepdf import pdfa
    except ImportError:
        return
    known = ("pdfaExtension", "pdfaSchema", "pdfaProperty", "pdfuaid", "expected 'B'", "shadings are not supported", "shadings (sh) are not supported")
    for f in pdfa.validate_written(path, "2b").findings:
        if not any(k in str(f) for k in known): bad.append(f"{name}: {f}")


def look(name, path, own):
    """Poppler's picture beside ours."""
    import numpy as np
    from PIL import Image, ImageFilter
    said = run("pdftoppm", "-r", "96", "-png", path, f"{out}/{name}-poppler").stderr.strip()
    if said: bad.append(f"{name}: poppler says {said[:200]}")
    pages = sorted(glob.glob(f"{glob.escape(out)}/{name}-poppler-*.png"))
    mine = [own] + sorted(glob.glob(f"{glob.escape(own[:-4])}-[0-9]*.png"), key=lambda s: int(s.rsplit("-", 1)[1][:-4]))
    if len(pages) != len(mine): bad.append(f"{name}: {len(pages)} pages, not {len(mine)}")
    worst = 0
    for n, (a, b) in enumerate(zip(mine, pages)):
        a = Image.open(a).convert("RGB")
        b = Image.open(b).convert("RGB").resize(a.size, Image.BILINEAR)
        a, b = (np.asarray(i.filter(ImageFilter.GaussianBlur(2)), np.int16) for i in (a, b))
        off = float((np.abs(a - b).max(axis=2) > 40).mean() * 100)
        worst = max(worst, off)
        if off > 0.3: bad.append(f"{name}: page {n + 1} looks different on {off:.2f} % of it")
    return len(pages), worst


files = []
for src in sorted(glob.glob(f"{HERE}/../web/examples/*.lua") + glob.glob(f"{HERE}/cases/*.lua")):
    name = os.path.basename(src)[:-4]
    if args.names and name not in args.names: continue
    path, own = f"{out}/{name}.pdf", f"{out}/{name}.png"
    r = run(args.lilavati, src, "--today", "2026-12-24", "--charts", f"node {HERE}/../web/charts.mjs", "-o", path, "-o", own)
    if r.returncode:
        bad.append(f"{name}: {r.stderr[:300]}")
        continue
    files.append(path)
    r = run("qpdf", "--check", path)
    if r.returncode: bad.append(f"{name}: qpdf says {(r.stdout + r.stderr)[-300:]}")
    with pikepdf.open(path) as pdf:
        structure(name, pdf)
    archive(name, path)
    # Letters in the PDF are those in the document, with the right spaces.
    text = run("pdftotext", path, "-").stdout
    if "\ufffd" in text or re.search("[\ue000-\uf8ff]", text): bad.append(f"{name}: text that can't be copied")
    wanted = f"{HERE}/cases/{name}.txt"
    if os.path.exists(wanted):
        flat = " ".join(text.split())
        for line in open(wanted, encoding="utf-8").read().splitlines():
            if line not in flat: bad.append(f"{name}: can't find {line!r}")
    pages, worst = look(name, path, own)
    print(f"{name:14} {pages:3} pages  {os.path.getsize(path) // 1024:5} KB  {worst:.2f} % different")

# A password, files inside, an author.
if not args.names:
    src, path = f"{out}/shut.lua", f"{out}/shut.pdf"
    body = 'sample{ code = "ąžuolas-7", n = 4 }\npage{ title = "Shut" }\nwatermark("DRAFT")\npdf{ author = "Ann (A) \\\\ Žy", keywords = { "a", "b" }, attach = { ["answers.json"] = payload }%s }\nheading("Only for you")\ntext("[A link](https://example.com/a?b=1)")\n'
    open(src, "w").write(body % ", password = payload.code, copy = false")
    r = run(args.lilavati, src, "-o", path)
    say = lambda s: bad.append(f"shut: {s}")
    if r.returncode: say(r.stderr[:300])
    if "invalid password" not in run("qpdf", "--check", path).stderr: say("it opens without its password")
    if run("qpdf", "--password=ąžuolas-7", "--check", path).returncode: say("qpdf doesn't open it")
    if "Only for you" not in run("pdftotext", "-upw", "ąžuolas-7", path, "-").stdout: say("poppler doesn't read it")
    with pikepdf.open(path, password="ąžuolas-7") as pdf:
        if str(pdf.docinfo.Author) != "Ann (A) \\ Žy": say(f"author is {pdf.docinfo.Author}")
        if bytes(pdf.attachments["answers.json"].get_file().read_bytes()) != '{"code":"ąžuolas-7","n":4}'.encode(): say("the file inside is another")
        if pdf.allow.extract or not pdf.allow.accessibility or not pdf.allow.print_highres: say(f"it allows {pdf.allow}")
        if str(pdf.pages[0].Annots[0].A.URI) != "https://example.com/a?b=1": say("the link is another")
    open(src, "w").write(body % "")
    run(args.lilavati, src, "-o", path)
    with pikepdf.open(path) as pdf:
        structure("open", pdf)
        with pdf.open_metadata() as m:
            if m.pdfa_status != "3A": say(f"it says {m.pdfa_status}")
            if m.get("dc:creator") != ["Ann (A) \\ Žy"]: say(f"creator is {m.get('dc:creator')}")

if args.verapdf:
    for flavour in ("2a", "ua1"):
        said = run(*args.verapdf.split(), "--format", "xml", "--flavour", flavour, *files).stdout
        jobs = re.findall(r"<job>.*?</job>", said, re.S)
        print(f"veraPDF {flavour}: {sum('isCompliant=\"true\"' in j for j in jobs)} of {len(files)}")
        if len(jobs) != len(files): bad.append(f"veraPDF {flavour} looked at {len(jobs)} files only: {said[:500]}")
        for j in jobs:
            name = os.path.basename(re.search(r"<name>(.*?)</name>", j)[1])
            for clause, number, count, about in re.findall(r'<rule [^>]*clause="([^"]*)" testNumber="(\d+)" status="failed"[^>]*failedChecks="(\d+)"[^>]*>\s*<description>(.*?)</description>', j, re.S):
                bad.append(f"{name}: {flavour} {clause}-{number}, {count} times: {html.unescape(about)[:200]}")

count = collections.Counter(re.sub(r"\d+", "#", b.split(": ", 1)[1]) for b in bad)
seen = collections.Counter()
for b in bad:
    kind = re.sub(r"\d+", "#", b.split(": ", 1)[1])
    seen[kind] += 1
    if seen[kind] <= 3: print("WRONG", b)
    elif seen[kind] == 4: print(f"      … and {count[kind] - 3} more like it")
print(f"{len(files)} documents, {len(bad)} faults")
sys.exit(bool(bad))
