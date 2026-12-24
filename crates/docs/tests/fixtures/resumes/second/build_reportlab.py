"""Writes the ReportLab PDF of the second set: a font that is not embedded, and a sidebar drawn after the main column.
Run by ../render/render.py inside its container."""

import sys

from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.units import mm
from reportlab.platypus import BaseDocTemplate, Frame, FrameBreak, ListFlowable, ListItem, PageTemplate, Paragraph

BODY = ParagraphStyle("body", fontName="Helvetica", fontSize=10, leading=13)
SECTION = ParagraphStyle("section", parent=BODY, fontName="Helvetica-Bold", fontSize=13, leading=17, spaceBefore=8)
TITLE = ParagraphStyle("title", parent=BODY, fontName="Helvetica-Bold", fontSize=22, leading=27)


def bullets(*texts):
    items = [ListItem(Paragraph(text, BODY)) for text in texts]
    return ListFlowable(items, bulletType="bullet", bulletFontSize=8, leftIndent=12)


document = BaseDocTemplate(sys.argv[1], pagesize=A4)
main = Frame(65 * mm, 15 * mm, 130 * mm, 265 * mm)
sidebar = Frame(12 * mm, 15 * mm, 48 * mm, 265 * mm)
document.addPageTemplates(PageTemplate(frames=[main, sidebar]))
document.build([
    Paragraph("Leopold Vance-Marchetti", TITLE),
    Paragraph("Hotel manager who kept 3 hotels open and staffed through 2 floods.", BODY),
    Paragraph("Experience", SECTION),
    Paragraph("<b>General manager, Harbourlight Hotel, March 2018 - Present</b>", BODY),
    bullets(
        "Lifted the average yearly occupancy from 61% to 78% with a winter package for walkers and a new contract "
        "with 2 ferry lines",
        "Cut staff turnover by half",
    ),
    Paragraph("<b>Front desk manager, Pinecrest Inn, 2013 - 2018</b>", BODY),
    bullets("Trained 34 receptionists"),
    Paragraph("Education", SECTION),
    Paragraph("BA Hospitality, Saltmarsh College, 2013", BODY),
    FrameBreak(),
    Paragraph("Contact", SECTION),
    *[Paragraph(text, BODY) for text in ("Cork, Ireland", "+353 20 910 0142", "leopold@example.com")],
    Paragraph("Languages", SECTION),
    *[Paragraph(text, BODY) for text in ("English", "Italian", "Irish")],
])
