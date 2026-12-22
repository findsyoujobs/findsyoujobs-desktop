"""Write the User flows and Persona boards into work/ and place them on the canvas.

Each flow is 1 board. A row is 1 step: the screen (a link to its board), what
you do, what the app does, and a status card when the step had a gap in round 5.
A green card names the rule that fixed it, an amber card needs the maintainer's
yes, a grey card is a note. Each card and each arrow is its own placed element,
so the canvas editor can move them.
"""
import html
import json
import math
import os

W = os.path.join(os.path.dirname(os.path.abspath(__file__)), "work")

FIX, ASK, NOTE = "fix", "ask", "note"

# (screen board or '', screen label, you, the app, (kind, text) or None)
FLOWS = [
    ("FlowFirstRun", "Flow 1. First run with a resume", "", [
        ("Main", "Language and country", "Pick English and India.", "The country sets defaults: currency, dates and job boards. Each one is a setting.", (FIX, "R4.20 and R4.30. Country is back, for defaults only.")),
        ("OnbAI", "AI model", "Claude Code is signed in on this Mac. Keep it, or paste a key.", "Names the account, plan and sign-in end date. Checks a pasted key with 1 small call.", (FIX, "R4.29 and R4.31. Step 2, and each CLI row names its account.")),
        ("OnbResumeDrop", "Your resume", "Drop a PDF, Word, Pages or text file.", "Reads it with your AI model and shows each job, date, project, grade and language it found.", None),
        ("OnbResumeError", "Your resume, unreadable", "If the file is a scan, paste the text or build the profile by hand (flow 2).", "Says which page it could not read. Keeps nothing from the file.", None),
        ("OnbPrefs", "What you want", "Titles, places, pay floor, job types.", "These set the scan and the fit score. Countries come from Places.", None),
        ("OnbChromeMissing", "Google Chrome", "Only shown when Chrome is missing: download it.", "Checks again by itself. With Chrome found, this step is skipped and marked done.", None),
        ("OnbMailbox", "Job-search mailbox", "Optional. Sign in to Gmail, or IMAP.", "Reads codes, receipts and replies. Never sends mail.", (FIX, "R4.29. The step says it: if you skip, each application stays Not confirmed until you mark it.")),
        ("OnbLinkedIn", "LinkedIn", "Optional. Sign in, or skip.", "Skipped: no referral asks and no LinkedIn sources.", None),
        ("OnbAutopilot", "Autopilot and schedule", "Auto-apply on or off, scan every 4 hours, minimum score 75.", "Off means the app applies only when you press Apply now.", None),
        ("OnbDone", "Done", "Open Discover.", "Starts the first scan now.", (FIX, "R11.1. Onboarding asks no applicant details. Casey asks each one at the first form.")),
        ("DiscoverEmpty", "Discover, first scan", "Wait about 3 minutes.", "Scans 19 sources, scores each new job, fills the list.", (FIX, "R4.28. If you quit during onboarding, it reopens at the first unfinished step with your answers kept.")),
    ]),
    ("FlowBuildProfile", "Flow 2. First run without a resume", "", [
        ("OnbResumeDrop", "Your resume", "Press Build one here.", "Opens the profile by hand, 4 pages. The AI model is already set, because it came first.", (FIX, "R4.29. The AI step moved before the resume, so these pages can call the model.")),
        ("OnbBuildStart", "Page 1, you", "Name, email, phone, city.", "Saves each field as you leave it.", None),
        ("OnbBuildJob", "Page 2, jobs", "Each job: employer, title, start and end month, bullet points. A new graduate can skip it.", "Checks every job has an employer, a title and dates. Newest first.", None),
        ("OnbBuildEdu", "Page 3, education and more", "Degree, school, grade with its scale, month finished. Languages. GitHub, portfolio, projects.", "Suggests skills from the jobs and projects you typed.", (FIX, "R4.27. Projects, links, languages and grades are part of the profile.")),
        ("OnbBuildReview", "Page 4, the whole profile", "Read it, edit any part.", "Runs the resume check and marks each weak bullet.", None),
        ("OnbBuildResume", "The master resume", "Press Next.", "Writes the master resume from the profile. With no jobs, projects go above education.", None),
        ("OnbPrefs", "What you want", "Continue as in flow 1.", "", None),
    ]),
    ("FlowAutopilot", "Flow 3. A day of autopilot", "", [
        ("DiscoverLoading", "Discover, scanning", "Nothing. The schedule fires every 4 hours.", "Scans each source. The status reads Scanning, 4 of 19 sources.", None),
        ("Discover", "Discover", "Read the list if you want.", "Scores each new job against your profile and Places. 75 or more joins the Queue. Under 75 stays in Discover.", None),
        ("Queue", "Queue", "Move a job up, down, to the top, or out.", "Runs 1 form at a time, in Queue order. Each row shows when it starts.", (FIX, "R11.22. The app has no daily cap, so 40 jobs over 75 all queue, and each row shows its start time.")),
        ("AppDocs", "The tailored resume", "Nothing.", "Tailors the resume from the master resume, then runs the fact check. A failed check stops this job, not the queue.", None),
        ("RefAsk", "Referral ask", "Nothing.", "If LinkedIn is connected and someone works there, sends up to 3 invites with the ask.", None),
        ("RefWait", "The 2-day wait", "Nothing, or press Apply now to skip the wait.", "Waits up to 2 days for a yes. A yes gets named on the form. No reply means the form goes without a referral.", None),
        ("Live", "Live application", "Watch, or take control.", "Fills every page in Chrome, reads each answer back, then submits.", None),
        ("LiveSent", "Sent and confirmed", "Nothing.", "Settles by reading: the confirmation page, then the receipt mail.", None),
        ("Apps", "Applications", "Read the column it moved to.", "Applied. Later mail moves it to Interview or Rejected. A coding test shows as Next step with its due date.", (NOTE, "Still open: a spend limit that stops autopilot has no drawn state. The Queue's error names Chrome quitting only.")),
    ]),
    ("FlowApplyNow", "Flow 4. Apply now, by hand", "", [
        ("JobDetail", "Job detail", "Press Apply now, or Apply with referral.", "Apply now puts the job at the top of the Queue. Apply with referral asks first and waits up to 2 days.", None),
        ("Queue", "Queue", "See it at the top.", "Starts it when the form in front of it ends.", None),
        ("Live", "Live application", "Watch.", "Fills, reads back, submits.", None),
        ("LiveSent", "Sent", "Nothing.", "Settles by reading, as in flow 3.", (NOTE, "Apply now on a job under 75 works the same way. The score only decides what autopilot picks by itself.")),
    ]),
    ("FlowNeedsYou", "Flow 5. Casey asks, answered once", "", [
        ("Live", "Live application", "Nothing.", "Page 4 asks for the notice period. No fact on file, so the run stops before it guesses a fact it cannot know.", None),
        ("CaseyNeeds", "Casey asks", "The Casey bubble shows 1 unread. Open Casey.", "Casey shows the notice facts as a card.", None),
        ("CaseyNotice", "Notice card", "Pick 1 of 3: not working, working with a notice length, or serving until a date.", "Stores the state. A length has a unit and a rule, such as 3 months to the end of a quarter.", (FIX, "R11.39. 3 notice states, and the earliest start date is computed on the day each form is filled.")),
        ("FactsNew", "Applicant details", "Nothing. Open it to check or edit.", "Each form gets the days left on the day it is filled: 56 today, 30 in 26 days.", None),
        ("Live", "Live application", "Nothing.", "The run resumes on page 4 with the answer.", (FIX, "R11.39. After the last working day, forms get available immediately, and Casey asks nothing.")),
        ("AppQ", "Questions to answer", "Correct a guess the app made on a sent form.", "The correction goes to Applicant details and to later forms. The sent form keeps the guess.", (FIX, "R11.5 and R11.43. Casey asks, unless you said take the nearest guess.")),
    ]),
    ("FlowReferral", "Flow 6. A referral, start to the form", "", [
        ("Ref", "Referrals, People", "Nothing, or press Ask on a person.", "Lists people at each queued employer: connections first, then alumni and past colleagues.", None),
        ("RefAsk", "The ask", "Read the note before it goes, or let autopilot send it.", "Sends the invite with the note. LinkedIn allows 3 notes a month on a free account.", None),
        ("RefAskPending", "Waiting for a reply", "Nothing.", "Reads replies at the pace of its other LinkedIn work.", None),
        ("RefAsks", "A yes", "Nothing.", "Records: Mira K. said yes for Lumen Health, at 9:31.", None),
        ("JobDetail", "Someone outside LinkedIn", "Press Add a referrer on the job's Referral step. Name, email or phone, tick They said I may use their name.", "Saves the referrer for this job only.", (FIX, "R12.26. Add a referrer. Without the tick, the form answers No.")),
        ("AppDetail", "The application", "Nothing.", "The form asks Were you referred by an employee. The app answers Yes with the name, from this job's referral record.", None),
        ("RefQuota", "Monthly notes used up", "Nothing.", "Sends a bare invite, then the ask after they accept.", None),
        ("RefRestricted", "LinkedIn restricted the account", "Sign in on LinkedIn and pass its check.", "Stops every ask. Applications go on without referrals.", None),
    ]),
    ("FlowMail", "Flow 7. Mail changes an application", "", [
        ("SetMail", "Mailbox", "Nothing.", "Reads new mail from senders tied to an application or a sign-in.", None),
        ("LiveCode", "A sign-in code", "Nothing.", "Reads the code during an apply and types it. Gives up after 3 minutes.", None),
        ("Apps", "Applications", "Nothing.", "A receipt confirms Applied. A rejection moves it to Rejected. An invite moves it to Interview and notifies you.", None),
        ("Apps", "A coding test", "Take the test yourself, by its date.", "Shows Next step: coding test, due Dec 23, and notifies with the date. Never opens the test.", (FIX, "R10.18. Assessments show their due date.")),
        ("Activity", "Mail it cannot place", "Press Attach to an application.", "Lists it under Unmatched mail. After you attach it, the application moves and later mail from that sender matches.", (FIX, "R10.17. Unmatched mail in Activity.")),
    ]),
    ("FlowPostJob", "Flow 8. A job from a LinkedIn post", "", [
        ("SetSearch", "Job search, sources", "Turn on Also find jobs people post on LinkedIn. Off by default.", "Searches posts for your titles. A post that links a job the app has adds the poster to it. A post with no link makes a new job.", (FIX, "R12.24 and R5.30. Boolean queries go to search engines for career pages. Post search uses your titles.")),
        ("Discover", "Discover", "Nothing.", "Drops a post that asks for a fee, for ID or bank details before an interview, or moves the talk to a chat app. A model check trained on labeled scam posts reads the rest.", None),
        ("JobPost", "Job detail, from a post", "Read who posted it and how they asked to be contacted.", "Shows Kavya S., Engineering Manager at Meridian Freight since 2021, and the way the post asks you to apply.", None),
        ("Live", "Apply", "Nothing.", "A link in the post: the Applier fills that page. Message me: the app sends the poster 1 LinkedIn message with your resume, counted with referral asks.", (FIX, "R11.21. Email me only: a LinkedIn message instead. The app never sends mail from your address.")),
    ]),
    ("FlowCasey", "Flow 9. Casey does what a screen does", "", [
        ("CaseyJob", "Casey on a job", "Ask: apply to this one with a referral.", "Calls the same action Apply with referral calls. Same checks, same autopilot switches.", None),
        ("CaseyWorking", "Casey working", "Watch the steps, or press Stop.", "Each step names the screen it changed.", None),
        ("CaseyRule", "A rule", "Say: never apply to staffing agencies.", "Saves a rule in Job search, which every scan then applies.", None),
    ]),
    ("FlowCrash", "Flow 10. A crash or lost network mid-apply", "", [
        ("Live", "Live application", "Nothing.", "Page 4 of 5 is half filled. The app quits, or the network drops.", None),
        ("Queue", "After restart", "Nothing.", "The run is still in Queue at its last confirmed step. The form is gone, so it opens the form again and fills from page 1.", None),
        ("LiveUnconfirmed", "Submit pressed, no proof", "Read the page again, or say I know it went in.", "The app does not retry. It checks the mailbox and the site account first.", (FIX, "Maintainer, round 6. With no mailbox and no site account, the job stays Not confirmed and is never submitted twice.")),
        ("ActivityRun", "Activity, the run", "Open the run.", "The step log shows where it stopped and what it read after.", None),
    ]),
    ("FlowMcp", "Flow 11. An outside agent drives the app (v0.1.1)", "", [
        ("", "Claude Desktop or ChatGPT Desktop", "Ask the agent: record that I applied to Acme today.", "The agent calls the findsyoujobs tool, a small program the app installs.", (NOTE, "v0.1.1, after a 1-hour prototype: the tool lists jobs, and both desktop apps call it.")),
        ("", "The app's action path", "Nothing.", "The tool reaches the running app over a local socket with a per-install token. It runs the action the Add application button runs.", (NOTE, "The app must be running. If it is not, the tool fails with: Open Finds you jobs first.")),
        ("Apps", "Applications", "See it.", "Activity shows Started by Claude Desktop.", (NOTE, "Each call is limited to Casey's actions, and the autopilot switches refuse the same things.")),
    ]),
]

PERSONAS = [
    ("PersonaPriya", "Priya, new graduate, Pune",
     "B.Tech computer engineering, finishes June 2027. 2 internships, 3 GitHub projects, CGPA 8.1 of 10. Wants SDE 1 in Bengaluru, Pune, Hyderabad or remote India.", [
        ("OnbResume", "Resume read", "Drops a 1-page resume with projects and no jobs.", "Fills projects, the GitHub link and the grade with its scale. Projects go above education.", (FIX, "R4.27")),
        ("Discover", "Discover", "Sets the minimum score toward broad.", "Finds jobs on career pages and Naukri, most asking 0 to 2 years.", None),
        ("CaseyNeeds", "Class 10 and 12 marks, backlogs", "Answers each once.", "Every later form reuses the answers.", (FIX, "R11.36")),
        ("Live", "When can you join?", "Nothing.", "Answers the first day after June 2027, from the graduation month.", (FIX, "R11.39")),
        ("Live", "Expected CTC", "Answers once, in lakh per annum.", "Writes 6 LPA on each Indian form.", (FIX, "R11.40")),
        ("Apps", "A HackerRank invite", "Takes the test.", "Shows Next step: coding test, due Dec 23. Never opens it.", (FIX, "R10.18")),
        ("Discover", "Pay INR 15,000 for training", "Nothing.", "Drops the post with its reason in Activity.", (FIX, "R12.24")),
        ("CaseyNeeds", "Will you sign a 2-year bond?", "Decides. It is her call.", "Casey asks once.", None),
    ]),
    ("PersonaArjun", "Arjun, senior backend engineer, Berlin",
     "9 years, EU Blue Card, English C2, German B1. 3 months' notice to the end of a quarter. Wants senior backend in Berlin or remote Germany.", [
        ("SetSearch", "Excluded employers", "Leaves the chip, or removes it.", "His current employer is an excluded chip that says why.", (FIX, "R5.36")),
        ("Discover", "A posting in German", "Reads the Fit card.", "The Language row says whether German is required.", (FIX, "R6.25")),
        ("Live", "Earliest start date", "Nothing.", "On 10 November, writes 31 March.", (FIX, "R11.39")),
        ("Live", "Salary expectation", "Answers once in euros.", "Writes EUR 95,000 gross a year.", (FIX, "R11.40")),
        ("Live", "Photo and reference letters", "Adds Arbeitszeugnisse to Other files.", "No photo on any resume. Uploads each letter by its kind.", (FIX, "R11.41")),
        ("Live", "Privacy and talent pool", "Nothing.", "Ticks required consent boxes.", (FIX, "R11.44. Casey asks once whether to tick a talent-pool box.")),
        ("Live", "Answers in German", "Nothing.", "Writes the resume and answers in German.", (FIX, "R7.22. The posting's language.")),
    ]),
    ("PersonaDana", "Dana, senior product manager, Austin",
     "US citizen, 8 years in product. Wants Senior or Group PM in Austin or remote US.", [
        ("Discover", "Remote in CA, NY", "Nothing.", "Drops it. A job remote in TX, CA, NY passes, and the Location row lists the states.", (FIX, "R5.37")),
        ("Live", "Authorization and sponsorship", "Nothing.", "Answers yes and no from the US row.", None),
        ("Live", "Voluntary self-identification", "Nothing.", "Answers I don't wish to answer unless Dana saved answers.", None),
        ("Live", "Why this company?", "Nothing.", "Writes it from the master resume. The fact gate blocks a metric Dana never claimed.", (FIX, "R11.42")),
        ("Live", "Easy Apply only", "Nothing.", "Runs it on the LinkedIn lane, inside its cap.", None),
        ("LiveCode", "Workday account", "Types the code if there is no mailbox.", "Parks the run and notifies.", (NOTE, "No board draws typing the code by hand yet.")),
    ]),
    ("PersonaAsha", "Asha, Bengaluru, aiming at Berlin and Sydney",
     "Backend engineer, 6 years. Serving 60 days' notice. Wants Bengaluru, Berlin and Sydney.", [
        ("FactsNew", "Work authorization", "1 row per country.", "Berlin and Sydney say needs sponsorship. A no-sponsorship job shows a gap and keeps its score.", None),
        ("Live", "Expected pay", "Answers once per country.", "INR in India, EUR in Germany, AUD base plus super in Australia.", (FIX, "R11.40")),
        ("Live", "Location on a Berlin form", "Nothing.", "Berlin, with no move mentioned.", None),
        ("Live", "Notice", "Nothing.", "Days left on the day of each form. After the last day: available immediately.", (FIX, "R11.37 and R11.39")),
    ]),
    ("PersonaMei", "Mei, data analyst after a layoff, Sydney",
     "Australian citizen. Lost her job in November 2026. Can start at once.", [
        ("CaseyNotice", "Notice state", "Picks not working.", "Every form gets available now.", (FIX, "R11.39")),
        ("CaseyNeeds", "Why did you leave?", "Says it once: the role was made redundant.", "The model words it per form, and never changes the fact.", (FIX, "R11.42")),
        ("Live", "Expected salary", "Answers once.", "AUD base plus super.", (FIX, "R11.40")),
        ("Discover", "Seek", "Nothing.", "Reads Seek as a source.", (FIX, "R11.45. Applies through Seek's own form, paced like Easy Apply.")),
        ("Discover", "Under stress", "Nothing.", "No streaks, no rejection counts, no pressure.", None),
    ]),
]

CARD = "position: absolute; box-sizing: border-box; padding: 12px 14px; border-radius: 12px; font-size: 13.5px; line-height: 1.45"
COLS = [(40, 320), (380, 360), (760, 440), (1220, 420)]
HEADS = ["Screen", "You", "The app", "Status"]
KIND = {
    FIX: ("Fixed.", "#E8F7EE", "#34C759", "#0B5A2A", "#248A3D"),
    ASK: ("Needs your yes.", "#FFF4E5", "#FFB340", "#6B3A00", "#C93400"),
    NOTE: ("Note.", "#F5F5F7", "#D2D2D7", "#3A3A3C", "#86868B"),
}


def lines(text, w):
    per = max(1, (w - 28) // 7.4)
    return sum(max(1, math.ceil(len(p) / per)) for p in text.split("\n")) if text else 1


def board(name, title, sub, steps):
    out, y = [], 110
    out.append(f'<div style="position: absolute; left: 40px; top: 28px; font-size: 22px; font-weight: 800">{html.escape(title)}</div>')
    if sub:
        out.append(f'<div style="position: absolute; left: 40px; top: 66px; width: 1600px; font-size: 14px; line-height: 1.45; color: #3A3A3C">{html.escape(sub)}</div>')
        y = 140
    for (x, w), h in zip(COLS, HEADS):
        out.append(f'<div style="position: absolute; left: {x}px; top: {y - 34}px; width: {w}px; font-size: 12px; font-weight: 700; letter-spacing: .04em; text-transform: uppercase; color: #6E6E73">{h}</div>')
    spine = COLS[0][0] + COLS[0][1] // 2
    prev_bottom = None
    for i, (board_file, label, you, app, st) in enumerate(steps, 1):
        h = 24 + 20.5 * max(lines(label, COLS[0][1]) + 1, lines(you, COLS[1][1]), lines(app, COLS[2][1]), lines(st[1], COLS[3][1]) + 1 if st else 1)
        h = int(h)
        if prev_bottom is not None:
            out.append(f'<svg style="position: absolute; left: {spine - 7}px; top: {prev_bottom}px" width="14" height="{y - prev_bottom}" viewBox="0 0 14 {y - prev_bottom}" aria-hidden="true"><line x1="7" y1="0" x2="7" y2="{y - prev_bottom - 6}" stroke="#86868B" stroke-width="1.5"/><polygon points="2,{y - prev_bottom - 7} 12,{y - prev_bottom - 7} 7,{y - prev_bottom}" fill="#86868B"/></svg>')
        link = (f'<a href="{board_file}.dc.html" style="color: #167A90; font-weight: 700; text-decoration: none">{html.escape(label)}</a>'
                if board_file else f'<b>{html.escape(label)}</b>')
        out.append(f'<div style="{CARD}; left: {COLS[0][0]}px; top: {y}px; width: {COLS[0][1]}px; height: {h}px; background: #FFFFFF; box-shadow: 0 0 0 1px #D2D2D7"><span style="color: #6E6E73; font-weight: 700">{i}.</span> {link}</div>')
        for (x, w), text in ((COLS[1], you), (COLS[2], app)):
            if text:
                out.append(f'<div style="{CARD}; left: {x}px; top: {y}px; width: {w}px; height: {h}px; background: #F5F5F7">{html.escape(text)}</div>')
        if st:
            lab, bg, ring, ink, line = KIND[st[0]]
            out.append(f'<svg style="position: absolute; left: {COLS[2][0] + COLS[2][1]}px; top: {y + 18}px" width="40" height="12" viewBox="0 0 40 12" aria-hidden="true"><line x1="0" y1="6" x2="40" y2="6" stroke="{line}" stroke-width="1.5" stroke-dasharray="4 3"/></svg>')
            out.append(f'<div style="{CARD}; left: {COLS[3][0]}px; top: {y}px; width: {COLS[3][1]}px; height: {h}px; background: {bg}; box-shadow: 0 0 0 1px {ring}; color: {ink}"><b>{lab}</b> {html.escape(st[1])}</div>')
        prev_bottom = y + h
        y += h + 34
    height = y + 10
    body = "\n".join(out)
    doc = f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{html.escape(title)}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link href="https://fonts.googleapis.com/css2?family=Plus+Jakarta+Sans:wght@400;500;600;700;800&amp;display=swap" rel="stylesheet">
<style>body{{margin:0}}</style>
</helmet>
<div style="position: relative; width: 1680px; height: {height}px; background: #FFFFFF; color: #1D1D1F; font-family: 'Plus Jakarta Sans', -apple-system, sans-serif">
{body}
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":1680,"height":{height}}}}}'>
class Component extends DCLogic {{
  renderVals() {{
    return {{}};
  }}
}}
</script>
</body>
</html>
"""
    open(os.path.join(W, name + ".dc.html"), "w", encoding="utf-8").write(doc)
    return height


def place(c, items, y0, title_key, title):
    c["notes"][title_key] = {"x": 0, "y": y0, "kind": "title1", "maxW": 9000, "text": title}
    x, y, row_h = 0, y0 + 260, 0
    for i, (name, t, sub, steps) in enumerate(items):
        h = board(name, t, sub, steps)
        if i and i % 4 == 0:
            x, y, row_h = 0, y + row_h + 200, 0
        c["boards"][name + ".dc.html"] = {"x": x, "y": y, "w": 1680, "h": h, "title": t}
        if name + ".dc.html" not in c["order"]:
            c["order"].append(name + ".dc.html")
        x += 1680 + 160
        row_h = max(row_h, h)
    return y + row_h


c = json.load(open(os.path.join(W, "canvas.json"), encoding="utf-8"))
end = place(c, FLOWS, 21300, "t_flows", "16. User flows: green cards are fixed, amber cards need your yes")
place(c, [(n, t, s, st) for n, t, s, st in PERSONAS], end + 400, "t_personas",
      "17. Personas: 5 people, what their forms ask, and the rule that answers each")
json.dump(c, open(os.path.join(W, "canvas.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
allst = [st for _, _, _, s in FLOWS + PERSONAS for st in s if st[4]]
print(len(FLOWS), "flows,", len(PERSONAS), "personas,", {k: sum(1 for s in allst if s[4][0] == k) for k in (FIX, ASK, NOTE)})
