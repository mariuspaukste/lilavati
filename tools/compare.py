#!/usr/bin/env python3
"""Compares PDFs: the same words, in the same places, looking the same.

    python3 tools/compare.py old.pdf new.pdf [--out folder]
    python3 tools/compare.py old/ new/ --out folder          files of the same name
    python3 tools/compare.py --plan plan.json --out folder    makes both for many people

A plan says how the old and the new PDF of each payload are made:

    { "payloads": "people/*.json",
      "old": { "url": "https://reports.example.com/render", "headers": { "Authorization": "$OLD_TOKEN" } },
      "new": { "template": "report.lua" },
      "tolerance": 2, "ignore": ["\\\\d{4}-\\\\d\\\\d-\\\\d\\\\d"], "areas": [[1, 400, 20, 150, 30]], "workers": 4 }

A side is one of
    { "folder": "old" }                 PDFs named like the payloads
    { "template": "report.lua" }        made by the lilavati program, "options" are added to its command
    { "command": ["python3", "old.py"] }   a program, which gets the payload and the PDF to write
    { "url", "headers", "method", "body" }   asked by HTTP. The body is the payload, or "body" with
                                        "$payload" in it. $NAMES in headers come from the environment
Needs poppler (pdftoppm, pdfinfo, pdffonts), pdfplumber, numpy and OpenCV. Writes index.html and
results.json, and ends with 1 if a pair isn't the same. See docs/COMPARE.md.
"""
import argparse, collections, concurrent.futures, glob, html, json, os, re, shutil, subprocess, sys, tempfile, time, unicodedata, urllib.request

import cv2
import numpy as np
import pdfplumber

HERE = os.path.dirname(os.path.abspath(__file__))
run = lambda *a: subprocess.run(a, capture_output=True, text=True, errors="replace")
Word = collections.namedtuple("Word", "page x0 y0 x1 y1 text size bold color")


def color(c):
    """Any color as red, green and blue from 0 to 255."""
    c = [float(v) for v in (c if isinstance(c, (list, tuple)) else [c]) if isinstance(v, (int, float))]
    if len(c) == 4: c = [(1 - v) * (1 - c[3]) for v in c[:3]]
    return tuple(round(v * 255) for v in (c * 3 if len(c) == 1 else c)[:3]) or (0, 0, 0)


def words(path):
    """Every word with its place, and the size of each page, in points. y1 is the line that its letters stand on."""
    pages, out = [], []
    try: pdf = pdfplumber.open(path)
    except Exception as e: raise ValueError(f"{path} can't be read: {type(e).__name__} {e}")
    with pdf:
        for n, page in enumerate(pdf.pages, 1):
            pages.append((float(page.width), float(page.height)))
            now, last = [], None
            def done():
                # ﬁ and fi are the same letters, a soft hyphen is none, and Word has a dot of its own.
                t = unicodedata.normalize("NFKC", "".join(c["text"] for c in now)).replace("\u00ad", "").replace("\uf0b7", "•").strip()
                if t:
                    c = now[0]
                    out.append(Word(n, c["x0"], c["foot"] - c["size"], now[-1]["x1"], c["foot"], t, c["size"], bool(re.search("bold|black|heavy|semi", c["fontname"], re.I)), color(c["non_stroking_color"] or 0)))
                now.clear()
            for c in page.chars:
                if not c["text"].strip(): done(); continue
                m = c["matrix"]
                c["foot"] = page.height - m[5]
                # A leaning letter reaches out of its place, so go by how far it moves on.
                if abs(m[1]) < 1e-6: c["x0"], c["x1"] = m[4], m[4] + c["adv"] * m[0]
                if now and (abs(c["foot"] - now[-1]["foot"]) > 0.6 or not -0.4 < (c["x0"] - now[-1]["x1"]) / max(c["size"], 1) < 0.22): done()
                now.append(c)
            done()
    return pages, out


def skipped(ws, ignore, areas):
    def off(w):
        x, y = (w.x0 + w.x1) / 2, (w.y0 + w.y1) / 2
        return any(re.search(i, w.text) for i in ignore) or any(p in (0, w.page) and ax <= x <= ax + aw and ay <= y <= ay + ah for p, ax, ay, aw, ah in areas)
    return [w for w in ws if not off(w)]


def pair(old, new):
    """Each old word with the nearest new one of the same letters, on the same page first."""
    left, pairs = collections.defaultdict(list), []
    for w in new: left[w.text].append(w)
    way = lambda a, b: abs(a.page - b.page) * 1e4 + abs(a.y0 - b.y0) + abs(a.x0 - b.x0) / 4
    groups = collections.defaultdict(list)
    for w in old: groups[w.text].append(w)
    missing = []
    for t, a in groups.items():
        b = left.pop(t, [])
        near = sorted(((way(p, q), i, j) for i, p in enumerate(a) for j, q in enumerate(b))) if len(a) * len(b) < 2e5 else [(0, i, i) for i in range(min(len(a), len(b)))]
        ai, bi = set(), set()
        for _, i, j in near:
            if i not in ai and j not in bi: ai.add(i); bi.add(j); pairs.append((a[i], b[j]))
        missing += [w for i, w in enumerate(a) if i not in ai]
        left[t] = [w for j, w in enumerate(b) if j not in bi]
    added = [w for l in left.values() for w in l]
    return pairs, *rejoined(missing, added)


def rejoined(missing, added):
    """`2 024` against `2024`, `well-` `known` against `well-known`: neighbors that say the same together."""
    def lines(ws):
        o = collections.defaultdict(list)
        for w in ws: o[w.page, round(w.y0 / 4)].append(w)
        return {k: sorted(v, key=lambda w: w.x0) for k, v in o.items()}
    a, b = lines(missing), lines(added)
    drop = set()
    for k, v in a.items():
        for d in (0, -1, 1):
            u = b.get((k[0], k[1] + d))
            if u and "".join(w.text for w in v) == "".join(w.text for w in u):
                drop |= {id(w) for w in v + u}
                break
    order = lambda ws: sorted((w for w in ws if id(w) not in drop), key=lambda w: (w.page, round(w.y0), w.x0))
    return order(missing), order(added)


def steps(pairs, tolerance):
    """Where on a page things begin to be higher or lower than before."""
    out = []
    by = collections.defaultdict(list)
    for a, b in pairs:
        if a.page == b.page: by[a.page].append((a.y1, b.y1 - a.y1, b.x0 - a.x0, a.text))
    for page, l in sorted(by.items()):
        l.sort()
        was = 0
        for i, (y, d, _, t) in enumerate(l):
            # Most of the next words agree, so it isn't one that was matched wrongly.
            now = float(np.median([m[1] for m in l[i:i + 9]]))
            if abs(now - was) > tolerance and abs(d - now) < tolerance / 2:
                out.append({"page": page, "y": round(y, 1), "word": t, "lower": round(now, 1)})
                was = now
    return out


def pictures(path, dpi, folder, name):
    run("pdftoppm", "-r", str(dpi), path, f"{folder}/{name}")
    return [cv2.imread(p) for p in sorted(glob.glob(f"{folder}/{name}-*.ppm"))]


def look(a, b, dpi, areas, page, tolerance=2.0):
    """Share of what is drawn that looks alike, and boxes around what doesn't."""
    h, w = max(a.shape[0], b.shape[0]), max(a.shape[1], b.shape[1])
    fit = lambda i: cv2.copyMakeBorder(i, 0, h - i.shape[0], 0, w - i.shape[1], cv2.BORDER_CONSTANT, value=(255, 255, 255))
    a, b = fit(a), fit(b)
    # What is off by less than the tolerance is told by "in place", so a dot may be found nearby.
    r = max(1, round(tolerance * dpi / 72 * 0.75))
    k = np.ones((2 * r + 1, 2 * r + 1), np.uint8)
    over = cv2.subtract(cv2.erode(a, k), b), cv2.subtract(cv2.erode(b, k), a)
    under = cv2.subtract(a, cv2.dilate(b, k)), cv2.subtract(b, cv2.dilate(a, k))
    diff = np.maximum.reduce([*over, *under]).max(axis=2)
    for p, x, y, aw, ah in areas:
        if p in (0, page): s = dpi / 72; diff[int(y * s):int((y + ah) * s), int(x * s):int((x + aw) * s)] = 0
    wrong = (diff > 48).astype(np.uint8)
    paper = np.median(a.reshape(-1, 3), axis=0)
    ink = ((np.abs(a.astype(np.int16) - paper).max(axis=2) > 24) | (np.abs(b.astype(np.int16) - paper).max(axis=2) > 24)).sum()
    joined = cv2.dilate(wrong, np.ones((7, 15), np.uint8))
    n, _, stats, _ = cv2.connectedComponentsWithStats(joined)
    boxes = [tuple(int(v) for v in s[:4]) for s in stats[1:n] if s[4] > 60]
    return 100 * (1 - min(1, wrong.sum() / max(ink, 1))), boxes, a, b


def facts(path):
    info = dict(l.split(":", 1) for l in run("pdfinfo", path).stdout.splitlines() if ":" in l)
    fonts = [l[:36].strip() for l in run("pdffonts", path).stdout.splitlines()[2:]]
    return {"title": info.get("Title", "").strip(), "maker": info.get("Producer", "").strip(), "fonts": sorted({re.sub(r"^[A-Z]{6}\+", "", f) for f in fonts}), "size": os.path.getsize(path)}


def compare(old, new, out=None, name="pair", tolerance=2.0, ignore=(), areas=(), dpi=72):
    """Everything that two PDFs differ in. Pictures go into `out`."""
    (pa, a), (pb, b) = words(old), words(new)
    a, b = skipped(a, ignore, areas), skipped(b, ignore, areas)
    pairs, missing, added = pair(a, b)
    here = [(p, q) for p, q in pairs if p.page == q.page]
    off = [max(abs(q.x0 - p.x0), abs(q.x1 - p.x1), abs(q.y1 - p.y1)) for p, q in here]
    # Letters of the same size, weight and color.
    styled = [abs(p.size - q.size) < 0.4 and p.bold == q.bold and max(abs(a - b) for a, b in zip(p.color, q.color)) <= 12 for p, q in pairs]
    odd = collections.Counter((round(p.size, 1), p.bold, p.color, round(q.size, 1), q.bold, q.color) for (p, q), ok in zip(pairs, styled) if not ok)
    r = {
        "name": name, "pages": [len(pa), len(pb)], "same_size": pa == pb or len(pa) == len(pb) and all(abs(x - y) < 1 for p, q in zip(pa, pb) for x, y in zip(p, q)),
        "words": [len(a), len(b)], "text": round(100 * (2 * len(pairs) / max(len(a) + len(b), 1)) if missing or added else 100.0, 2),
        "placed": round(100 * sum(d <= tolerance for d in off) / max(len(pairs), 1), 2) if pairs else 100.0,
        "styled": round(100 * sum(styled) / max(len(styled), 1), 2), "styles": [[*k, n] for k, n in odd.most_common(12)],
        "moved": round(float(np.median(off)), 2) if off else 0.0,
        "missing": [[w.page, round(w.x0), round(w.y0), w.text] for w in missing[:200]], "added": [[w.page, round(w.x0), round(w.y0), w.text] for w in added[:200]],
        "other_page": len(pairs) - len(here), "steps": steps(pairs, tolerance), "old": facts(old), "new": facts(new), "look": [],
    }
    with tempfile.TemporaryDirectory() as tmp:
        ia, ib = pictures(old, dpi, tmp, "a"), pictures(new, dpi, tmp, "b")
        for i in range(max(len(ia), len(ib))):
            blank = np.full_like((ia + ib)[0], 255)
            x, y = ia[i] if i < len(ia) else blank, ib[i] if i < len(ib) else blank
            share, boxes, x, y = look(x, y, dpi, areas, i + 1, tolerance)
            r["look"].append(round(share, 2))
            if out:
                x, y = x.copy(), y.copy()
                for q in boxes: cv2.rectangle(x, q[:2], (q[0] + q[2], q[1] + q[3]), (60, 60, 230), 1); cv2.rectangle(y, q[:2], (q[0] + q[2], q[1] + q[3]), (60, 60, 230), 1)
                s = dpi / 72
                for ws, img in ((missing, x), (added, y)):
                    for w in ws:
                        if w.page == i + 1: cv2.rectangle(img, (int(w.x0 * s) - 1, int(w.y0 * s) - 1), (int(w.x1 * s) + 1, int(w.y1 * s) + 1), (0, 140, 255), 2)
                cv2.imwrite(f"{out}/{name}-{i + 1}.png", np.hstack([x, np.full((x.shape[0], 12, 3), 200, np.uint8), y]))
    all_look = sum(r["look"]) / max(len(r["look"]), 1)
    r["is"] = "same" if r["pages"][0] == r["pages"][1] and r["same_size"] and not missing and not added and r["placed"] >= 99 and r["styled"] >= 99 and all_look >= 97 else "close" if r["pages"][0] == r["pages"][1] and r["text"] >= 99 and r["placed"] >= 90 else "different"
    r["score"] = round(0.4 * r["text"] + 0.3 * r["placed"] + 0.1 * r["styled"] + 0.2 * all_look, 1)
    return r


# ---- making both sides

def filled(v, payload):
    if v == "$payload": return payload
    if isinstance(v, dict): return {k: filled(x, payload) for k, x in v.items()}
    if isinstance(v, list): return [filled(x, payload) for x in v]
    return v


def make(side, file, name, to, folder):
    """The PDF of one payload on one side. Gives how long it took."""
    t = time.perf_counter()
    at = lambda p: p if os.path.isabs(p) else os.path.join(folder, p)
    if "folder" in side:
        found = at(f"{side['folder']}/{name}.pdf")
        if not os.path.exists(found): raise ValueError(f"there is no {found}")
        shutil.copy(found, to)
    elif "command" in side:
        r = subprocess.run([*side["command"], file, os.path.abspath(to)], cwd=folder, capture_output=True, text=True)
        if r.returncode or not os.path.exists(to): raise ValueError(f"{side['command'][0]}: {r.stderr.strip()[-300:]}")
    elif "template" in side:
        # What the options name stands beside the plan.
        r = subprocess.run([os.path.abspath(side.get("program") or os.environ.get("LILAVATI") or f"{HERE}/../target/release/lilavati"), at(side["template"]), "--payload", os.path.abspath(file), "-o", os.path.abspath(to), *side.get("options", [])], cwd=folder, capture_output=True, text=True)
        if r.returncode or not os.path.exists(to): raise ValueError(f"lilavati: {r.stderr.strip()[:300]}")
    else:
        payload = json.load(open(file, encoding="utf-8"))
        url = re.sub(r"\{(\w+)\}", lambda m: urllib.request.quote(str(payload.get(m[1], name))), side["url"])
        if not re.match(r"https?://", url): raise ValueError(f"{url} is no web address")
        heads = {"content-type": "application/json", **{k: re.sub(r"\$(\w+)", lambda m: os.environ.get(m[1], ""), v) for k, v in side.get("headers", {}).items()}}
        method = side.get("method", "POST")
        ask = urllib.request.Request(url, method=method, headers=heads, data=None if method == "GET" else json.dumps(filled(side.get("body", "$payload"), payload), ensure_ascii=False).encode())
        try: got = urllib.request.urlopen(ask, timeout=side.get("timeout", 60)).read()
        except urllib.error.HTTPError as e: raise ValueError(f"{url} says {e.code}: {e.read()[:200].decode(errors='replace')}")
        if not got.startswith(b"%PDF"): raise ValueError(f"{url} gives no PDF: {got[:120]!r}")
        open(to, "wb").write(got)
    return time.perf_counter() - t


def one(job):
    name, old, new, file, plan, folder, out = job
    try:
        took = [None, None]
        if file:
            os.makedirs(f"{out}/pdf", exist_ok=True)
            a, b = f"{out}/pdf/{name}.old.pdf", f"{out}/pdf/{name}.new.pdf"
            took = [make(plan["old"], file, name, a, folder), make(plan["new"], file, name, b, folder)]
            old, new = a, b
        r = compare(old, new, out, name, plan.get("tolerance", 2.0), plan.get("ignore", []), plan.get("areas", []), plan.get("dpi", 72))
        return {**r, "took": took}
    except Exception as e:
        return {"name": name, "is": "failed", "score": 0, "error": str(e)}


# ---- the report

STYLE = """body{font:15px/1.5 system-ui,sans-serif;margin:24px auto;max-width:1320px;padding:0 16px;color:#1d2433;background:#f6f7f9}
table{border-collapse:collapse;width:100%;background:#fff}td,th{padding:7px 10px;border-bottom:1px solid #e3e6ec;text-align:right}td:first-child,th:first-child{text-align:left}
.same{color:#137a4b}.close{color:#9a6200}.different,.failed{color:#c02b2b}details{background:#fff;margin:14px 0;padding:10px 16px;border:1px solid #e3e6ec;border-radius:8px}summary{cursor:pointer;font-weight:600}
img{max-width:100%;border:1px solid #d5d9e2;margin:8px 0}code{background:#eef0f4;padding:1px 5px;border-radius:4px;margin:2px;display:inline-block}small{color:#5c6578}"""


def told(r):
    e = html.escape
    if "error" in r: return f"<p class=failed>{e(r['error'])}</p>"
    o = [f"<p><small>{e(r['old']['maker'] or '?')} → {e(r['new']['maker'] or '?')}. Fonts: {e(', '.join(r['old']['fonts']))} → {e(', '.join(r['new']['fonts']))}. {r['old']['size'] // 1024} → {r['new']['size'] // 1024} KB</small></p>"]
    for k, what in (("missing", "Words that are gone"), ("added", "Words that weren't there")):
        if r[k]: o.append(f"<p><b>{what}</b> ({len(r[k])}): " + " ".join(f"<code title='page {p}, {x} from the left, {y} from the top'>{e(t)}</code>" for p, x, y, t in r[k][:80]) + "</p>")
    if r["other_page"]: o.append(f"<p>{r['other_page']} words are on another page.</p>")
    for a, ab, ac, b, bb, bc, n in r["styles"]: o.append(f"<p>{n} words were {a} pt{' bold' if ab else ''} <span style='background:rgb{ac};color:transparent'>██</span> and are {b} pt{' bold' if bb else ''} <span style='background:rgb{bc};color:transparent'>██</span></p>")
    for s in r["steps"][:20]: o.append(f"<p>Page {s['page']}: from “{e(s['word'])}” ({s['y']} from the top) on, everything is {abs(s['lower'])} pt {'lower' if s['lower'] > 0 else 'higher'} than before.</p>")
    for i, l in enumerate(r["look"]): o.append(f"<p>Page {i + 1}: {l} % looks alike</p><img loading=lazy src='{e(urllib.request.quote(r['name']))}-{i + 1}.png' alt='Page {i + 1}, old and new'>")
    return "".join(o)


def report(results, out, seconds):
    e, count = html.escape, collections.Counter(r["is"] for r in results)
    ms = lambda i: [r["took"][i] * 1000 for r in results if r.get("took", [None, None])[i] is not None] if results else []
    speed = "".join(f"<p>{who}: {np.median(t):.0f} ms for half of them, {np.percentile(t, 95):.0f} ms for 95 %.</p>" for who, t in (("Old", ms(0)), ("New", ms(1))) if t)
    rows = "".join(f"<tr><td><a href='#{e(r['name'])}'>{e(r['name'])}</a><td class={r['is']}>{r['is']}<td>{r['score']}" + (f"<td>{r['pages'][0]} → {r['pages'][1]}<td>{r['text']} %<td>{r['placed']} %<td>{r['styled']} %<td>{r['moved']} pt<td>{min(r['look'] or [0])} %" if "text" in r else "<td colspan=6>") for r in results)
    open(f"{out}/index.html", "w", encoding="utf-8").write(f"<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'><title>PDFs compared</title><style>{STYLE}</style><h1>PDFs compared</h1><p>{len(results)} pairs in {seconds:.1f} s: " + ", ".join(f"<b class={k}>{v} {k}</b>" for k, v in count.items()) + f".</p>{speed}<table><tr><th>Document<th>Is<th>Score<th>Pages<th>Words alike<th>In place<th>Same letters<th>Usually moved<th>Worst page looks alike</tr>{rows}</table>"
        + "".join(f"<details id='{e(r['name'])}'><summary>{e(r['name'])}: <span class={r['is']}>{r['is']}</span></summary>{told(r)}</details>" for r in results))
    json.dump(results, open(f"{out}/results.json", "w", encoding="utf-8"), ensure_ascii=False, indent=1)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("old", nargs="?"); p.add_argument("new", nargs="?")
    p.add_argument("--plan"); p.add_argument("--out", default="compared")
    p.add_argument("--tolerance", type=float, help="points that a word may be off, 2 as usual")
    p.add_argument("--ignore", action="append", help="words that may differ, as a regular expression")
    p.add_argument("--workers", type=int); p.add_argument("--limit", type=int, help="only the first so many")
    a = p.parse_args()
    plan = json.load(open(a.plan, encoding="utf-8")) if a.plan else {}
    folder = os.path.dirname(os.path.abspath(a.plan)) if a.plan else os.getcwd()
    if a.tolerance is not None: plan["tolerance"] = a.tolerance
    if a.ignore: plan["ignore"] = plan.get("ignore", []) + a.ignore
    os.makedirs(a.out, exist_ok=True)
    stem = lambda f: os.path.splitext(os.path.basename(f))[0]
    if a.plan:
        files = sorted(os.path.abspath(f) for f in glob.glob(os.path.join(folder, plan["payloads"])))
        jobs = [(stem(f), None, None, f, plan, folder, a.out) for f in files]
    elif a.old and a.new and os.path.isdir(a.old):
        jobs = [(stem(f), f, os.path.join(a.new, os.path.basename(f)), None, plan, folder, a.out) for f in sorted(glob.glob(f"{a.old}/*.pdf"))]
    elif a.old and a.new: jobs = [(stem(a.new), a.old, a.new, None, plan, folder, a.out)]
    else: p.error("give two PDFs, two folders, or --plan")
    if not jobs: p.error("there is nothing to compare")
    t = time.perf_counter()
    with concurrent.futures.ProcessPoolExecutor(a.workers or plan.get("workers", os.cpu_count())) as pool:
        results = list(pool.map(one, jobs[:a.limit]))
    results.sort(key=lambda r: r["score"])
    seconds = time.perf_counter() - t
    report(results, a.out, seconds)
    for r in results[:40]:
        print(f"{r['name'][:36]:36} {r['is']:9} " + (r["error"][:150] if "error" in r else f"{r['score']:5} text {r['text']:6} placed {r['placed']:6} styled {r['styled']:6} moved {r['moved']:5} look {min(r['look'] or [0]):6} pages {r['pages'][0]}/{r['pages'][1]}"))
    count = collections.Counter(r["is"] for r in results)
    print(f"{len(results)} pairs in {seconds:.1f} s: " + ", ".join(f"{v} {k}" for k, v in count.items()) + f". See {a.out}/index.html")
    return count["same"] != len(results)


if __name__ == "__main__": sys.exit(main())
