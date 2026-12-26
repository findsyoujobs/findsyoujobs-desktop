"""Writes the Word file of the second set. Run by ../render/render.py inside its container."""

import sys

from docx import Document
from docx.shared import Cm, Pt

document = Document()
normal = document.styles["Normal"]
normal.font.name = "Liberation Sans"
normal.font.size = Pt(10)
normal.paragraph_format.space_after = Pt(2)


def line(parent, text, bold=False, size=None, style=None):
    run = parent.add_paragraph(style=style).add_run(text)
    run.bold = bold
    if size:
        run.font.size = Pt(size)


def section(text):
    line(document, text, bold=True, size=12)


def entry(title, dates, *bullets):
    table = document.add_table(rows=1, cols=2)
    table.autofit = False
    left, right = table.rows[0].cells
    left.width = Cm(12.2)
    right.width = Cm(3.6)
    left.paragraphs[0].add_run(title).bold = True
    for bullet in bullets:
        line(left, bullet, style="List Bullet")
    right.paragraphs[0].add_run(dates)


line(document, "Thaddeus Okonjo-Pryce", bold=True, size=18)
line(document, "Swansea, Wales  •  +44 7700 900554  •  thaddeus.op@example.net")
section("Employment")
entry(
    "Structural engineer, Gower Bridgeworks",
    "2019 – Present",
    "Checked the fatigue life of 41 footbridges and closed 3 of them before a failure",
    "Wrote the inspection guide that 5 councils now follow, with 1 page for each kind of joint and a photo of every fault",
)
entry(
    "Graduate engineer, Severnside Rail",
    "2016 – 2019",
    "Drew 120 details for the electrification of 28 km of track",
)
section("Education")
entry("MEng Civil Engineering, University of Rhossili", "2012 – 2016")
section("Skills")
line(document, "Robot Structural Analysis, AutoCAD, Eurocode 3, Python, site inspection")
document.save(sys.argv[1])
