#!/usr/bin/env python3
"""Writes template.docx and narratives.xlsx, as somebody in an office would have done by hand."""
from docx import Document
from docx.enum.table import WD_TABLE_ALIGNMENT
from docx.enum.text import WD_ALIGN_PARAGRAPH
from docx.oxml import OxmlElement
from docx.oxml.ns import qn
from docx.shared import Cm, Pt, RGBColor
import openpyxl
d = Document(); s = d.sections[0]
s.page_width, s.page_height, s.left_margin, s.right_margin, s.top_margin, s.bottom_margin = Cm(21), Cm(29.7), Cm(2.2), Cm(2.2), Cm(2.5), Cm(2.2)
def style(name, size, bold=False, color="222B36", before=0, after=6, line=1.15):
    st = d.styles[name]; st.font.name = "Carlito"; st.font.size = Pt(size); st.font.bold = bold; st.font.color.rgb = RGBColor.from_string(color); st.font.italic = False
    st.element.rPr.rFonts.set(qn("w:eastAsia"), "Carlito")
    for k in ("w:asciiTheme", "w:hAnsiTheme", "w:eastAsiaTheme", "w:cstheme"): st.element.rPr.rFonts.attrib.pop(qn(k), None)
    f = st.paragraph_format; f.space_before, f.space_after, f.line_spacing = Pt(before), Pt(after), line
    return st
style("Normal", 11); style("Title", 26, True, "7A1F3D", 0, 4, 1); style("Heading 1", 15, True, "7A1F3D", 16, 5, 1); style("Heading 2", 12, True, "222B36", 10, 3, 1); style("List Bullet", 11, after=3)
b = d.styles["Title"].element.pPr.find(qn("w:pBdr"))
if b is not None: d.styles["Title"].element.pPr.remove(b)
def fill(cell, color):
    x = OxmlElement("w:shd"); x.set(qn("w:val"), "clear"); x.set(qn("w:color"), "auto"); x.set(qn("w:fill"), color); cell._tc.get_or_add_tcPr().append(x)
def field(p, code):
    for t, v in (("begin", None), (None, code), ("end", None)):
        r = p.add_run()
        if v: e = OxmlElement("w:instrText"); e.text = v; e.set(qn("xml:space"), "preserve")
        else: e = OxmlElement("w:fldChar"); e.set(qn("w:fldCharType"), t)
        r._r.append(e)
h = s.header.paragraphs[0]; h.text = "Interview guide"; h.alignment = WD_ALIGN_PARAGRAPH.RIGHT; h.runs[0].font.size = Pt(9)
f = s.footer.paragraphs[0]; f.add_run("{person.name}, page "); field(f, "PAGE"); [setattr(r.font, "size", Pt(9)) for r in f.runs]
d.add_paragraph("Interview guide", style="Title")
d.add_paragraph("{person.name} for {job}, {date}")
d.add_paragraph("This guide helps two people to lead a conversation of one hour. It chooses its questions by the answers that {person.first} gave. Ask what helps you, leave out the rest, and write down what was said and not what you think of it.")
d.add_paragraph("The conversation", style="Heading 1")
t = d.add_table(rows=1, cols=3); t.style = "Table Grid"; t.alignment = WD_TABLE_ALIGNMENT.LEFT; t.autofit = False
wide = [Cm(2.6), Cm(9.4), Cm(4.6)]
def row(cells, head=False, tag=None):
    r = t.rows[0] if head else t.add_row()
    for c, w, x in zip(r.cells, wide, cells):
        c.width = w; p = c.paragraphs[0]; p.paragraph_format.space_after = Pt(2); p.paragraph_format.space_before = Pt(2); p.paragraph_format.line_spacing = 1; run = p.add_run(x)
        if head: run.bold = True; run.font.color.rgb = RGBColor(255, 255, 255); fill(c, "7A1F3D")
row(["Minutes", "What", "Who"], True); row(["{#steps}{minutes}", "{what}", "{who}{/steps}"])
d.add_paragraph("What to ask", style="Heading 1")
d.add_paragraph("{#scales}")
d.add_paragraph("{name}: {score} of 10", style="Heading 2")
d.add_paragraph("{say library scale={id} part=text score={score}}")
d.add_paragraph("{say library scale={id} part=ask score={score}}", style="List Bullet")
d.add_paragraph("{say library scale={id} part=listen score={score}}", style="List Bullet")
d.add_paragraph("{/scales}")
d.add_paragraph("Afterwards", style="Heading 1")
d.add_paragraph("Compare your notes before you talk about a decision. Thank {person.first} within two days, whatever the answer is.")
d.save("template.docx")
R = [
 ("order", "text", "1-3", "Order comes from outside for {first}. Without a list, small things are forgotten, and they are usually the ones that others wait for."), ("order", "text", "4-7", "{first} keeps things in order where it matters and lets the rest be. On full weeks the balance may shift."), ("order", "text", "8-10", "Things have their place, and {first} knows it. The question is how much disorder of others is bearable before it takes strength."),
 ("order", "ask", "1-5", "Show us how you keep track of what you have promised."), ("order", "ask", "6-10", "When was the last time that a plan of yours was useless by noon? What did you do in the afternoon?"),
 ("order", "listen", "1-5", "Listen for a method, however simple. A notebook counts."), ("order", "listen", "6-10", "Listen for what happened to the people around, not only to the plan."),
 ("trust", "text", "1-3", "{first} trusts slowly. This protects from disappointments, and it costs time with new people, who may take it for coldness."), ("trust", "text", "4-7", "{first} trusts people until there is a reason not to, and checks what is important."), ("trust", "text", "8-10", "{first} expects the best of others and says so. Most people live up to it. Agree on who looks at contracts."),
 ("trust", "ask", "1-5", "Who in your last job could you rely on without checking? How did that come about?"), ("trust", "ask", "6-10", "Tell us about a time when trust was a mistake. What do you do differently since then?"),
 ("trust", "listen", "1-10", "Listen for names and for details. General answers are often about how things should be."),
 ("pace", "text", "1-3", "Work goes at a steady pace with {first}. What is finished is finished. Sudden changes of direction are hard, and an early word about them helps more than a good reason later."), ("pace", "text", "4-7", "The pace of {first} follows that of the others."), ("pace", "text", "8-10", "{first} is quick, and is already at the next thing while others look at the first. That carries a team along when it knows where it is going."),
 ("pace", "ask", "1-5", "What do you need to do good work under time pressure?"), ("pace", "ask", "6-10", "What did you overlook lately because you were quick?"),
 ("pace", "listen", "1-10", "Listen for whether the pace is chosen or suffered."),
 ("voice", "text", "1-3", "{first} says little in larger groups. The thoughts are there, and they come when somebody asks for them by name."), ("voice", "text", "4-7", "{first} speaks when there is something to say. In heated moments it may be left to others."), ("voice", "text", "8-10", "{first} says what others only think. That is worth a lot in a meeting, and worth even more if it leaves room for an answer."),
 ("voice", "ask", "1-5", "How do people find out that you disagree?"), ("voice", "ask", "6-10", "Whose mind did you change this year, and who changed yours?"),
 ("voice", "listen", "1-10", "Listen for the other person in the story."),
]
w = openpyxl.Workbook(); x = w.active; x.title = "library"; x.append(["scale", "part", "score", "en"]); [x.append(list(r)) for r in R]; w.save("narratives.xlsx")
