#!/usr/bin/env python3
# spec: compare.finds
"""Whether tools/compare.py sees what it should: each change made on purpose is told, and nothing else."""
import os, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, f"{HERE}/../tools")
import compare
cli = f"{HERE}/../target/release/lilavati"
BASE = 'page{ size = "A4", title = "T" }\nheading("A small report")\ntext("Eleven words stand here, so that some of them can change.")\nbox{ h = 40, w = 200, color = "#1f5f56" }\ntext("The last line is below the box.")\n'
bad = []
with tempfile.TemporaryDirectory() as tmp:
    def pdf(name, src):
        open(f"{tmp}/{name}.lua", "w").write(src)
        r = subprocess.run([cli, f"{tmp}/{name}.lua", "-o", f"{tmp}/{name}.pdf"], capture_output=True, text=True)
        assert r.returncode == 0, r.stderr
        return f"{tmp}/{name}.pdf"
    old = pdf("old", BASE)
    def check(what, src, want, **more):
        r = compare.compare(old, pdf("new", src), tmp, "x", **more)
        ok = want(r)
        print(f"  {'ok   ' if ok else 'WRONG'} {what}")
        if not ok: bad.append(what); print({k: v for k, v in r.items() if k not in ("old", "new")})
    check("the same is the same", BASE, lambda r: r["is"] == "same" and r["score"] == 100)
    check("another word", BASE.replace("Eleven", "Twelve"), lambda r: r["is"] != "same" and r["missing"][0][3] == "Eleven" and r["added"][0][3] == "Twelve")
    check("a word that may differ", BASE.replace("Eleven", "Twelve"), lambda r: not r["missing"], ignore=["Eleven|Twelve"])
    check("a word that comes once instead of twice", BASE.replace("the box", "box"), lambda r: [m[3] for m in r["missing"]] == ["the"])
    check("a color of letters", BASE.replace("change.\")", 'change.", { color = "#c02020" })'), lambda r: r["is"] != "same" and r["styled"] < 80 and r["text"] == 100)
    check("a size", BASE.replace("change.\")", 'change.", { size = 15 })'), lambda r: r["styled"] < 80)
    check("bold", BASE.replace("Eleven words", "**Eleven words**"), lambda r: r["styles"][0][1] is False and r["styles"][0][4] is True)
    check("a color of a box", BASE.replace("#1f5f56", "#5f1f56"), lambda r: r["text"] == 100 and r["placed"] == 100 and r["look"][0] < 97 and r["is"] == "close")
    check("where things begin to be lower", BASE.replace("h = 40", "h = 52"), lambda r: r["steps"] and r["steps"][0]["word"] == "The" and abs(r["steps"][0]["lower"] - 9) < 0.2)
    check("half a point is no difference", BASE.replace("h = 40", "h = 40.6"), lambda r: r["is"] == "same")
    check("a page more", BASE + 'newpage()\ntext("More")', lambda r: r["pages"] == [1, 2] and r["is"] == "different")
    check("an area that may differ", BASE.replace("#1f5f56", "#5f1f56"), lambda r: r["is"] == "same", areas=[[1, 0, 90, 600, 60]])
    r = subprocess.run([sys.executable, f"{HERE}/../tools/compare.py", old, f"{tmp}/none.pdf", "--out", f"{tmp}/o"], capture_output=True, text=True)
    if r.returncode != 1 or "failed" not in r.stdout: bad.append("a file that isn't there"); print("  WRONG a file that isn't there", r.stdout, r.stderr)
print(f"Comparing PDFs: {13 - len(bad)} of 13 right")
sys.exit(bool(bad))
