"""Writes the 4 Word files that LibreOffice prints to PDF. Run by ../render/render.py inside its container."""

import sys
from pathlib import Path

from docx import Document
from docx.enum.text import WD_TAB_ALIGNMENT
from docx.oxml import OxmlElement
from docx.oxml.ns import qn
from docx.shared import Cm, Pt

OUT = Path(sys.argv[1])


def field(paragraph, code):
    for kind, text in (("begin", None), (None, code), ("end", None)):
        run = paragraph.add_run()
        if kind:
            mark = OxmlElement("w:fldChar")
            mark.set(qn("w:fldCharType"), kind)
        else:
            mark = OxmlElement("w:instrText")
            mark.text = text
        run._r.append(mark)


def job(document, header, bullets):
    document.add_paragraph().add_run(header).bold = True
    for bullet in bullets:
        document.add_paragraph(bullet, style="List Bullet")


def marguerite():
    document = Document()
    document.add_paragraph("Marguerite Oyelaran", style="Title")
    document.add_paragraph("Leeds, England | +44 7700 900733 | marguerite.oyelaran@example.com")
    document.add_heading("Summary", 1)
    document.add_paragraph(
        "Payroll manager who has paid 2,300 people on time, every month, for 9 years. "
        "I turn a messy set of contracts into 1 rule table that a new colleague can read in a day."
    )
    document.add_heading("Experience", 1)
    job(document, "Payroll manager, Thornbury Mills, June 2018 – Present", [
        "Moved payroll for 2,300 staff to a new system in 1 quarter with 0 late payments",
        "Cut manual corrections from 140 to 12 a month",
        "Wrote the overtime rules that the union and the company both signed",
    ])
    job(document, "Payroll officer, Aire Valley Transport, March 2014 – May 2018", [
        "Ran weekly pay for 480 drivers across 6 depots",
        "Recovered £61,000 of overpaid tax",
    ])
    document.add_heading("Education", 1)
    document.add_paragraph("BA Accounting, Wharfedale University, 2010 – 2013")
    document.add_heading("Skills", 1)
    table = document.add_table(rows=0, cols=3)
    for row in (("Sage 200", "9 years", "Expert"), ("Excel", "12 years", "Expert"), ("SQL", "3 years", "Working")):
        for cell, text in zip(table.add_row().cells, row):
            cell.text = text
    document.save(OUT / "marguerite-oyelaran.docx")


def desmond():
    document = Document()
    section = document.sections[0]
    section.header.paragraphs[0].text = "Desmond Achterberg | +1 (312) 555-0163 | desmond.achterberg@example.com"
    footer = section.footer.paragraphs[0]
    footer.add_run("Page ")
    field(footer, "PAGE")
    footer.add_run(" of ")
    field(footer, "NUMPAGES")
    document.add_paragraph("Desmond Achterberg", style="Title")
    document.add_heading("Profile", 1)
    document.add_paragraph(
        "Warehouse operations lead with 14 years on the floor and in the office. "
        "I plan the shift so that nobody waits for a truck, and no truck waits for us."
    )
    document.add_heading("Experience", 1)
    job(document, "Operations lead, Lakeshore Cold Storage, 2019 – Present", [
        "Lead 85 people over 3 shifts in a 40,000 square metre cold store",
        "Raised orders shipped on time from 91% to 99.2% in 14 months",
        "Cut the average time a truck stands at the dock from 74 to 31 minutes",
        "Planned the move of 18,000 pallets to a second building, done in 2 weekends",
        "Set up a lift truck licence course on site, and 46 people passed it",
        "Agreed a new rota with the crew, and sick days fell by a third",
    ])
    job(document, "Shift supervisor, Prairie Freight Lines, 2014 – 2019", [
        "Ran the night shift of 32 people and 11 lift trucks",
        "Found why 1 pallet in 90 went missing, and brought it to 1 in 2,600",
        "Rebuilt the pick path of 7,400 bins so that a picker walks 5 km less a night",
        "Wrote the handover sheet that all 4 sites of the company use",
        "Trained 60 new starters, 9 of whom became supervisors",
    ])
    job(document, "Lift truck driver, Prairie Freight Lines, 2010 – 2014", [
        "Loaded and unloaded 30 trailers a shift with no accident in 4 years",
        "Checked 11 lift trucks each morning and kept the repair log",
        "Taught 2 new drivers each season",
    ])
    job(document, "Stock clerk, Calumet Hardware, 2008 – 2010", [
        "Counted 5,200 articles twice a year, with a difference under 0.3%",
        "Moved the stock list from paper to a spreadsheet that the shop still uses",
        "Packed and labelled 120 parcels a day in the season",
    ])
    document.add_heading("Education", 1)
    document.add_paragraph("Associate degree in Logistics, Harold Prairie College, 2012")
    document.add_heading("Certificates", 1)
    for text in ("Lift truck trainer, 2016", "Food safety manager, 2020", "First aid, renewed in 2025"):
        document.add_paragraph(text, style="List Bullet")
    document.add_heading("Skills", 1)
    document.add_paragraph("Shift planning, SAP EWM, Excel, lean methods, Spanish (fluent), Polish (basic)")
    document.save(OUT / "desmond-achterberg.docx")


def rukmini():
    document = Document()
    normal = document.styles["Normal"]
    normal.font.name = "Carlito"
    normal.font.size = Pt(11)
    normal.paragraph_format.space_after = Pt(4)

    def line(text, bold=False, size=None, right=None):
        paragraph = document.add_paragraph()
        run = paragraph.add_run(text)
        run.bold = bold
        if size:
            run.font.size = Pt(size)
        if right:
            paragraph.paragraph_format.tab_stops.add_tab_stop(Cm(15.2), WD_TAB_ALIGNMENT.RIGHT)
            paragraph.add_run("\t" + right).bold = bold

    def bullets(*texts):
        for text in texts:
            document.add_paragraph(text, style="List Bullet")

    line("Rukmini Devadhar", bold=True, size=20)
    line("Pune, India | +91 00000 00042 | rukmini.devadhar@example.com | rukmini.d@example.org")
    line("WORK EXPERIENCE", bold=True)
    line("Data engineer, Sahyadri Insights", bold=True, right="Jan 2022 – Present")
    bullets(
        "Built the pipeline that loads 90 million rows a night in 40 minutes",
        "Cut the monthly warehouse bill by 45% with partitioned tables",
    )
    line("Junior data engineer, Mulshi Analytics", bold=True, right="07/2019 – 12/2021")
    bullets("Moved 60 reports from Excel to dbt models with tests on each column")
    line("Analyst, Koregaon Retail", bold=True, right="2018-06 to 2019-06")
    bullets("Forecast the weekly stock of 220 shops within 6% of the real sales")
    line("Intern, Deccan Textile Exchange", bold=True, right="15 May 2017 – 31 July 2017")
    bullets("Wrote the script that finds duplicate suppliers, and removed 1,140 of them")
    line("Campus lead, Bhima Coding Club", bold=True, right="2015 – 2016")
    bullets("Taught Python to 85 first-year students")
    line("EDUCATION", bold=True)
    line("BTech Computer Engineering, Indrayani Institute of Technology, 2018, CGPA 8.4/10")
    line("TECHNICAL SKILLS", bold=True)
    line("Python, SQL, dbt, Airflow, Snowflake, Spark, Terraform")
    document.save(OUT / "rukmini-devadhar.docx")


def kaveri():
    document = Document()
    for name in ("Normal", "Title", "Heading 1", "List Bullet"):
        fonts = document.styles[name].element.get_or_add_rPr().get_or_add_rFonts()
        for script in ("w:ascii", "w:hAnsi", "w:cs"):
            fonts.set(qn(script), "Noto Sans Devanagari")
        for theme in ("w:asciiTheme", "w:hAnsiTheme", "w:cstheme"):
            fonts.attrib.pop(qn(theme), None)

    def bold(text):
        run = document.add_paragraph().add_run(text)
        run.bold = True
        run._r.get_or_add_rPr().append(OxmlElement("w:bCs"))

    document.add_paragraph("कावेरी नंदगिरी", style="Title")
    document.add_paragraph("इंदौर, भारत | +91 00000 00043 | kaveri.nandgiri@example.com")
    document.add_heading("अनुभव", 1)
    bold("वरिष्ठ शिक्षिका, मालवा विद्यालय, 2019 – वर्तमान")
    for text in (
        "कक्षा 9 और 10 के 240 छात्रों को गणित पढ़ाती हूँ",
        "बोर्ड परीक्षा में पास होने वाले छात्र 78% से 94% हुए",
    ):
        document.add_paragraph(text, style="List Bullet")
    bold("शिक्षिका, नर्मदा पब्लिक स्कूल, 2014 – 2019")
    document.add_paragraph("विज्ञान मेले के लिए 35 परियोजनाओं का मार्गदर्शन किया", style="List Bullet")
    document.add_heading("शिक्षा", 1)
    document.add_paragraph("एम.एससी. गणित, अवंतिका विश्वविद्यालय, 2013")
    document.add_heading("कौशल", 1)
    document.add_paragraph("पाठ योजना, हिंदी, अंग्रेज़ी, GeoGebra, Excel")
    document.save(OUT / "kaveri-nandgiri.docx")


for build in (marguerite, desmond, rukmini, kaveri):
    build()
