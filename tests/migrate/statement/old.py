#!/usr/bin/env python3
"""The statement as LaTeX sets it.   python3 old.py people/north.json out.pdf"""
import json, os, re, shutil, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
TEX = r"""\documentclass[11pt]{article}
\usepackage[a4paper,left=25mm,right=25mm,top=25mm,bottom=25mm,headheight=14pt,headsep=8mm,footskip=12mm]{geometry}
\usepackage{fontspec,xcolor,array,colortbl,fancyhdr}
\setmainfont[Path=%s/,BoldFont=Caladea-Bold.ttf]{Caladea-Regular.ttf}
\definecolor{ink}{HTML}{1F3A5F}\definecolor{soft}{HTML}{EEF2F6}
\pagestyle{fancy}\fancyhf{}\renewcommand{\headrulewidth}{0pt}\fancyfoot[C]{\small \thepage}\fancyhead[R]{\small NAME}
\setlength{\parindent}{0pt}\setlength{\parskip}{7pt}\hyphenpenalty=10000\exhyphenpenalty=10000\raggedright
\newcommand{\head}[1]{\vspace{8pt}{\large\bfseries\color{ink}#1\par}}
\begin{document}
{\huge\bfseries\color{ink}Statement of the year\par}
NAME, YEAR

RESULT

COST

\head{Income}
INCOME

\head{Costs}
COSTS

\head{What we advise}
ADVICE

This statement was made from the books that we were given. It says what they say, and we did not count the flour ourselves.
\end{document}
""" % HERE
def main(file, to):
    p = json.load(open(file, encoding="utf-8")); lib = json.load(open(f"{HERE}/narratives.json", encoding="utf-8"))
    e = lambda s: re.sub(r"([&%$#_])", r"\\\1", str(s)); n = lambda v: f"{v:,}"
    total = lambda k: [sum(r[i] for r in p[k]) for i in (1, 2)]
    def say(part, a, b):
        g = (b - a) * 100 / a; band = "below" if g < -2 else "above" if g > 2 else "near"
        return e(lib[part][f"text_en_{band}"].replace("[Gap]", f"{abs(g):.0f} percent"))
    def table(k):
        t = total(k); rows = "".join(f"{e(a)} & {n(b)} & {n(c)} & {n(c - b)} \\\\\n" for a, b, c in p[k])
        return r"\begin{tabular}{@{}p{70mm}>{\raggedleft\arraybackslash}p{26mm}>{\raggedleft\arraybackslash}p{26mm}>{\raggedleft\arraybackslash}p{26mm}@{}}\rowcolor{soft}\bfseries Item & \bfseries Plan & \bfseries Year & \bfseries Change\\\hline " + rows + rf"\hline \bfseries Total & \bfseries {n(t[0])} & \bfseries {n(t[1])} & \bfseries {n(t[1] - t[0])}\end{{tabular}}"
    i, c = total("income"), total("costs")
    s = TEX.replace("NAME", e(p["name"])).replace("YEAR", str(p["year"])).replace("RESULT", say("result", *i)).replace("COSTS", table("costs")).replace("COST", say("cost", *c)).replace("INCOME", table("income")).replace("ADVICE", say("advice", i[1] and c[1], i[1]))
    with tempfile.TemporaryDirectory() as tmp:
        open(f"{tmp}/r.tex", "w", encoding="utf-8").write(s)
        for _ in range(2): r = subprocess.run(["xelatex", "-interaction=nonstopmode", "-output-directory", tmp, f"{tmp}/r.tex"], capture_output=True, text=True, errors="replace")
        if not os.path.exists(f"{tmp}/r.pdf"): sys.exit(r.stdout[-1500:])
        shutil.copy(f"{tmp}/r.pdf", to)
if __name__ == "__main__": main(*sys.argv[1:3])
