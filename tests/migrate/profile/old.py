#!/usr/bin/env python3
"""The report as a program with ReportLab draws it: a fixed first page, and pages that fill themselves.
    python3 old.py people/ona.json out.pdf"""
import json, os, sys
import xml.etree.ElementTree as ET
from reportlab.lib.colors import HexColor
from reportlab.lib.styles import ParagraphStyle
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen import canvas
from reportlab.platypus import Paragraph
HERE = os.path.dirname(os.path.abspath(__file__))
pdfmetrics.registerFont(TTFont("Car", f"{HERE}/Carlito-Regular.ttf")); pdfmetrics.registerFont(TTFont("CarB", f"{HERE}/Carlito-Bold.ttf"))
W, H = 612, 792
NAVY, TEAL, SOFT, INK, AMBER = map(HexColor, ("#1c2f4a", "#2a8c82", "#e6eaf0", "#27303c", "#d9912b"))

def main(file, to):
    p = json.load(open(file, encoding="utf-8")); who = p["candidate"]
    fill = lambda s: " ".join(s.split()).replace("%FIRSTNAME%", who["first"]).replace("%THEMSELF%", who["themself"])
    lib = ET.parse(f"{HERE}/narratives.xml").getroot()
    say = lambda c, kind, v: next(fill(s.text) for s in c if s.get("kind") == kind and int(s.get("from")) <= v <= int(s.get("to")))
    c = canvas.Canvas(to, pagesize=(W, H)); c.setTitle("Profile for the job")
    def boxes(x, y, v):
        for i in range(5):
            c.setFillColor(TEAL if i < v else SOFT); c.rect(x + i * 22, y, 19, 11, stroke=0, fill=1)
    def foot(n):
        c.setFont("Car", 8); c.setFillColor(HexColor("#7a8494")); c.drawString(48, 30, f"{who['first']} {who['last']}"); c.drawRightString(W - 48, 30, f"Page {n}")
    # The first page.
    c.setFillColor(NAVY); c.rect(0, H - 150, W, 150, stroke=0, fill=1); c.setFillColor(AMBER); c.rect(0, H - 156, W, 6, stroke=0, fill=1)
    c.setFillColor(HexColor("#ffffff")); c.setFont("CarB", 26); c.drawString(48, H - 74, "Profile for the job"); c.setFont("Car", 13); c.drawString(48, H - 98, f"{who['first']} {who['last']}"); c.drawString(48, H - 116, f"{p['job']['title']}, {p['job']['place']}")
    c.drawRightString(W - 48, H - 116, p["date"])
    ratings = {r["id"]: r["stars"] for r in p["results"]}
    total = round(sum(ratings.values()) / len(ratings) * 20)
    c.setFillColor(INK); c.setFont("CarB", 15); c.drawString(48, H - 196, "At a glance")
    y = H - 228
    for k in lib:
        c.setFillColor(INK); c.setFont("Car", 11); c.drawString(48, y, k.get("name")); boxes(300, y - 2, ratings[k.get("id")]); c.setFont("CarB", 11); c.setFillColor(INK); c.drawRightString(W - 48, y, f"{ratings[k.get('id')]} of 5")
        c.setStrokeColor(SOFT); c.setLineWidth(0.75); c.line(48, y - 10, W - 48, y - 10); y -= 26
    c.setFont("CarB", 11); c.drawString(48, y - 6, "Fit for the job"); c.setFillColor(SOFT); c.rect(300, y - 8, 264, 11, stroke=0, fill=1); c.setFillColor(AMBER); c.rect(300, y - 8, 264 * total / 100, 11, stroke=0, fill=1)
    c.setFillColor(INK); c.drawString(300, y - 24, f"{total} %")
    body = ParagraphStyle("b", fontName="Car", fontSize=10.5, leading=14.5, textColor=INK); quiet = ParagraphStyle("q", parent=body, textColor=HexColor("#5a6473"))
    q = Paragraph("This profile compares the answers with what the job needs. It helps to prepare a conversation and should never be the only reason for a decision. Each part has a question that you may want to ask.", quiet)
    w, h = q.wrap(W - 96, 400); q.drawOn(c, 48, y - 60 - h); foot(1); c.showPage()
    # The parts, as many on a page as there is room for.
    n, y = 2, H - 60
    for k in lib:
        v = ratings[k.get("id")]; a, b = Paragraph(say(k, "fit", v), body), Paragraph(say(k, "ask", v), quiet)
        (_, ha), (_, hb) = a.wrap(W - 96, 400), b.wrap(W - 96 - 14, 400)
        need = 24 + ha + 8 + 14 + hb + 30
        if y - need < 60: foot(n); c.showPage(); n += 1; y = H - 60
        c.setFillColor(NAVY); c.setFont("CarB", 14); c.drawString(48, y, k.get("name")); boxes(W - 48 - 107, y - 1, v); y -= 24 - 14
        a.drawOn(c, 48, y - ha); y -= ha + 8
        c.setFillColor(AMBER); c.rect(48, y - 14 - hb, 3, 14 + hb, stroke=0, fill=1); c.setFont("CarB", 10.5); c.setFillColor(AMBER); c.drawString(62, y - 11, "Ask")
        b.drawOn(c, 62, y - 14 - hb); y -= 14 + hb + 30
    foot(n); c.save()

if __name__ == "__main__": main(*sys.argv[1:3])
