"""Write the mockup's own artboards: 1 window per screen, each with the mockup bar."""
import json
import os

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "mockup", "project")
FONTS = (
    '<link href="https://fonts.googleapis.com/css2?family=Plus+Jakarta+Sans:'
    "wght@400;500;600;700;800&amp;family=Fredoka:wght@600&amp;display=swap"
    '" rel="stylesheet">'
)

PAGE = """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{title}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
{fonts}
<style>body{{margin:0}}</style>
</helmet>
<div style="width: 100%; display: flex; flex-direction: column; background: #1B1B1D">
<dc-import name="Bar" where="{where}" theme="{{{{ theme }}}}" flip="{{{{ flip }}}}"{jump} hint-size="100%,44px"></dc-import>
<div style="height: 800px">
{inner}
</div>
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":1280,"height":844}}}}'>
class Component extends DCLogic {{
  renderVals() {{
    const s = this.state || {{}};
    return {{
      theme: s.theme || '{theme}',
      flip: t => this.setState({{ theme: t }})
    }};
  }}
}}
</script>
</body>
</html>
"""

ONB = (
    '<dc-import name="Onboarding" theme="{{ theme }}" step="%s" v="%s"'
    ' hint-size="100%%,800px"></dc-import>'
)
SHELL = (
    '<dc-import name="Shell" theme="{{ theme }}" state="%s" job="northwind" casey="%s"'
    ' chrome="%s" search="false" narrow="false" screen="%s"'
    ' hint-size="100%%,800px"></dc-import>'
)

# file, window title, the line the mockup bar shows, step, variant, theme
STEPS = [
    ("Main", "Onboarding, step 1: language and country",
     "Onboarding, step 1 of 8: language and country", "lang", "", "light"),
    ("OnbLanguageDark", "Language and country, dark",
     "Onboarding, step 1 of 8: language and country", "lang", "", "dark"),
    ("OnbResumeDrop", "Resume: upload",
     "Onboarding, step 3 of 8: your resume, nothing uploaded yet", "resume", "drop", "light"),
    ("OnbResumeReading", "Resume: reading",
     "Onboarding, step 3 of 8: your resume, being read", "resume", "reading", "light"),
    ("OnbResume", "Resume: what the app found",
     "Onboarding, step 3 of 8: your resume, read", "resume", "read", "light"),
    ("OnbResumeDark", "Resume: what the app found, dark",
     "Onboarding, step 3 of 8: your resume, read", "resume", "read", "dark"),
    ("OnbResumeError", "Resume: a scanned PDF with no text",
     "Onboarding, step 3 of 8: your resume, the file had no text", "resume", "error", "light"),
    ("OnbAI", "AI model: Claude found and signed in",
     "Onboarding, step 2 of 8: the AI model", "ai", "detected", "light"),
    ("OnbAIDark", "AI model, dark",
     "Onboarding, step 2 of 8: the AI model", "ai", "detected", "dark"),
    ("OnbAIKeyBad", "AI model: a bad API key",
     "Onboarding, step 2 of 8: the AI model, the key was refused", "ai", "keybad", "light"),
    ("OnbAIKeyChecked", "AI model: the key checked with 1 call",
     "Onboarding, step 2 of 8: the AI model, the key answered", "ai", "keyok", "light"),
    ("OnbPrefs", "What you want: which London",
     "Onboarding, step 4 of 8: what you want", "prefs", "places", "light"),
    ("OnbPrefsDark", "What you want: Enter takes the suggestion, dark",
     "Onboarding, step 4 of 8: what you want", "prefs", "titles", "dark"),
    ("OnbChrome", "Chrome: found",
     "Onboarding, step 5 of 8: Google Chrome", "chrome", "found", "light"),
    ("OnbChromeDark", "Chrome: found, dark",
     "Onboarding, step 5 of 8: Google Chrome", "chrome", "found", "dark"),
    ("OnbChromeMissing", "Chrome: not found",
     "Onboarding, step 5 of 8: Google Chrome, not on this Mac", "chrome", "missing", "light"),
    ("OnbMailbox", "Mailbox: Google, Microsoft or other",
     "Onboarding, step 6 of 8: the job-search mailbox", "mail", "choose", "light"),
    ("OnbMailboxDark", "Mailbox, dark",
     "Onboarding, step 6 of 8: the job-search mailbox", "mail", "choose", "dark"),
    ("OnbMailboxImap", "Mailbox: IMAP and an app password",
     "Onboarding, step 6 of 8: the mailbox, another provider", "mail", "imap", "light"),
    ("OnbLinkedIn", "LinkedIn", "Onboarding, step 7 of 8: LinkedIn", "li", "", "light"),
    ("OnbLinkedInDark", "LinkedIn, dark",
     "Onboarding, step 7 of 8: LinkedIn", "li", "", "dark"),
    ("OnbAutopilot", "Autopilot and schedule",
     "Onboarding, step 8 of 8: autopilot and the schedule", "auto", "", "light"),
    ("OnbAutopilotDark", "Autopilot and schedule, dark",
     "Onboarding, step 8 of 8: autopilot and the schedule", "auto", "", "dark"),
    ("OnbBuildStart", "Profile by hand, page 1: you",
     "Onboarding, no resume: the profile by hand, page 1 of 4, you", "build", "start", "light"),
    ("OnbBuildJob", "Profile by hand, page 2: jobs",
     "Onboarding, no resume: the profile by hand, page 2 of 4, jobs", "build", "job", "light"),
    ("OnbBuildEdu", "Profile by hand, page 3: education and skills",
     "Onboarding, no resume: the profile by hand, page 3 of 4, education and skills", "build", "edu", "light"),
    ("OnbBuildReview", "Profile by hand, page 4: the whole profile",
     "Onboarding, no resume: the profile by hand, page 4 of 4, the whole profile", "build", "review", "light"),
    ("OnbBuildReviewDark", "Profile by hand, page 4: the whole profile, dark",
     "Onboarding, no resume: the profile by hand, page 4 of 4, the whole profile", "build", "review", "dark"),
    ("OnbBuildResume", "Profile by hand, page 4: the master resume",
     "Onboarding, no resume: the master resume written from the profile",
     "build", "master", "light"),
]

DONE = [
    ("OnbDone", "Done: what runs first", "Onboarding, done: what runs first", "done", "", "light"),
    ("OnbDoneDark", "Done, dark", "Onboarding, done: what runs first", "done", "", "dark"),
]

JUMP_APP = (
    ' jump-href="App.dc.html" jump-label="Skip ahead to the app after the first scan"'
)


def write(name, title, where, inner, theme, jump=""):
    open(os.path.join(ROOT, name + ".dc.html"), "w", encoding="utf-8").write(
        PAGE.format(title=title, fonts=FONTS, where=where, inner=inner,
                    theme=theme, jump=jump)
    )


for name, title, where, step, v, theme in STEPS + DONE:
    write(name, title, where, ONB % (step, v), theme)

write("DiscoverEmpty", "Discover, the first scan",
      "The app, before the first scan. Onboarding ends here.",
      SHELL % ("empty", "closed", "false", "discover"), "light", JUMP_APP)
write("DiscoverEmptyDark", "Discover, the first scan, dark",
      "The app, before the first scan. Onboarding ends here.",
      SHELL % ("empty", "closed", "false", "discover"), "dark", JUMP_APP)
write("App", "Finds you jobs: the app",
      "The app, after the first scan. The sidebar, the job rows and Casey all work.",
      SHELL % ("populated", "closed", "true", "discover"), "light")
write("Apps", "Finds you jobs: Applications",
      "Applications. A card opens the application, and its documents and its questions open from there.",
      SHELL % ("populated", "closed", "true", "applications"), "light")
write("Live", "Finds you jobs: the live application view",
      "The live application view. Watching and Take control swap, the queue opens from the"
      " tab strip, and the back link returns to Applications.",
      SHELL % ("populated", "closed", "true", "live"), "light")
write("Queue", "Finds you jobs: applications running now",
      "Every application running now. Watch opens the live view, and Accounts and codes"
      " opens from the header.",
      SHELL % ("populated", "closed", "true", "queue"), "light")
write("Ref", "Finds you jobs: Referrals",
      "Referrals. The People and Asks tabs switch, a read button opens the exact words that"
      " went out, and Apply now opens what the 2-day wait is for.",
      SHELL % ("populated", "closed", "true", "referrals"), "light")
write("Casey", "Finds you jobs: Casey",
      "Casey, open on the chat where it worked. Every face opens a chat, the 2 chips open"
      " their menus, and Expand widens the panel over the same screen.",
      SHELL % ("populated", "open", "true", "discover"), "light")
write("Activity", "Finds you jobs: Activity",
      "Activity: every run, newest first. The runs, Sends and Risk tabs switch, and a run"
      " opens its step log, down to both proofs.",
      SHELL % ("populated", "closed", "true", "activity"), "light")
write("Usage", "Finds you jobs: Usage",
      "Usage: what the app spent. By day, by week and by month switch the chart, the 4 tiles"
      " and both tables.",
      SHELL % ("populated", "closed", "true", "usage"), "light")
write("Set", "Finds you jobs: Settings",
      "Settings. The 11 sections switch, Find a setting lists a setting with the section"
      " it is in, and Accounts and codes, Limits and Risk open their own screen.",
      SHELL % ("populated", "closed", "true", "settings"), "light")
write("Resume", "Finds you jobs: My resume",
      "My resume. Your profile and the master resume switch, Edit opens a job's bullet"
      " points, and the resume check marks the 1 bullet it warns about.",
      SHELL % ("populated", "closed", "true", "resume"), "light")
write("Facts", "Finds you jobs: Applicant details",
      "Applicant details: what each form asked, what the app answered and where the answer"
      " came from. Edit changes an answer, and a corrected guess arrives here from"
      " Questions to answer.",
      SHELL % ("populated", "closed", "true", "facts"), "light")
write("Accounts", "Finds you jobs: accounts and codes",
      "Accounts and codes: the accounts the app made and the mail it read. Reveal shows a"
      " password, and the header goes back to the Applying settings.",
      SHELL % ("populated", "closed", "true", "accounts"), "light")

# The mockup bar: the only chrome that is not the app.
bar = """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Mockup bar</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
%s
<style>body{margin:0}</style>
</helmet>
<div style="box-sizing: border-box; width: 100%%; height: 44px; display: flex; align-items: center; gap: 12px; padding: 0 14px; background: #1B1B1D; font-family: 'Plus Jakarta Sans', system-ui, sans-serif">
<span style="display: inline-flex; align-items: center; height: 22px; padding: 0 9px; border-radius: 999px; background: #3A3A3F; color: #F5F5F7; font-size: 10.5px; font-weight: 700; letter-spacing: .06em; text-transform: uppercase; flex: none">Mockup</span>
<span style="flex: 1; min-width: 0; font-size: 12.5px; color: #D1D1D6; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{{ where }}</span>
<sc-if value="{{ hasJump }}">
<a href="{{ jumpHref }}" style="display: inline-flex; align-items: center; height: 32px; padding: 0 14px; border-radius: 9px; background: #2E93AB; color: #0B0B0C; font-size: 12.5px; font-weight: 700; text-decoration: none; white-space: nowrap; flex: none">{{ jumpLabel }}</a>
</sc-if>
<div role="group" aria-label="Light or dark" style="display: flex; gap: 2px; padding: 2px; border-radius: 9px; background: #2E2E33; flex: none">
<sc-for list="{{ modes }}" as="m" hint-placeholder-count="2"><button onClick="{{ m.pick }}" aria-pressed="{{ m.on }}" style="height: 28px; padding: 0 13px; border: 0; border-radius: 7px; background: {{ m.bg }}; color: {{ m.fg }}; font: inherit; font-size: 12px; font-weight: 700; cursor: pointer">{{ m.l }}</button></sc-for>
</div>
<a href="Main.dc.html" title="Open onboarding, step 1" style="display: inline-flex; align-items: center; height: 32px; padding: 0 12px; border-radius: 9px; background: transparent; box-shadow: inset 0 0 0 1px #48484E; color: #D1D1D6; font-size: 12.5px; font-weight: 600; text-decoration: none; white-space: nowrap; flex: none">Restart</a>
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"where":{"editor":null},"theme":{"editor":null},"flip":{"editor":null},"jumpHref":{"editor":null},"jumpLabel":{"editor":null},"$preview":{"width":1280,"height":44}}'>
class Component extends DCLogic {
  renderVals() {
    const p = this.props;
    const theme = p.theme === 'dark' ? 'dark' : 'light';
    const flip = typeof p.flip === 'function' ? p.flip : () => {};
    const modes = [['light', 'Light'], ['dark', 'Dark']].map(([id, l]) => {
      const on = theme === id;
      return { l, on, bg: on ? '#F5F5F7' : 'transparent', fg: on ? '#1D1D1F' : '#A1A1A6', pick: () => flip(id) };
    });
    return {
      where: p.where || 'Finds you jobs v0.1.0',
      modes, jumpHref: p.jumpHref || '', jumpLabel: p.jumpLabel || '', hasJump: !!p.jumpHref
    };
  }
}
</script>
</body>
</html>
""" % FONTS
open(os.path.join(ROOT, "Bar.dc.html"), "w", encoding="utf-8").write(bar)

# The index. One row per group, 1360 px apart, 964 px between rows.
W, H, PITCH, ROW = 1280, 844, 1360, 964
rows = [
    ("Start here. The window opens on Main: onboarding, step 1.",
     ["Main", "App", "Apps", "Live", "Queue", "Accounts", "Ref", "Activity", "Usage",
      "Set", "Resume", "Facts", "Casey", "DiscoverEmpty", "DiscoverEmptyDark"]),
    ("Onboarding, light: every step and every state",
     ["OnbResumeDrop", "OnbResumeReading", "OnbResume", "OnbResumeError", "OnbAI",
      "OnbAIKeyBad", "OnbAIKeyChecked", "OnbPrefs", "OnbChrome", "OnbChromeMissing",
      "OnbMailbox", "OnbMailboxImap", "OnbLinkedIn", "OnbAutopilot", "OnbDone"]),
    ("Onboarding, no resume: build my profile",
     ["OnbBuildStart", "OnbBuildJob", "OnbBuildReview", "OnbBuildResume"]),
    ("Onboarding, dark: the same walk",
     ["OnbLanguageDark", "OnbResumeDark", "OnbAIDark", "OnbPrefsDark", "OnbChromeDark",
      "OnbMailboxDark", "OnbLinkedInDark", "OnbAutopilotDark", "OnbDoneDark",
      "OnbBuildReviewDark"]),
]
TITLES = {name: title for name, title, *_ in STEPS + DONE}
TITLES.update({
    "Main": "Start here: onboarding, step 1",
    "App": "The app, after the first scan",
    "Apps": "Applications: the board, the application, its documents and its questions",
    "Live": "The live application view: the form being typed, step by step",
    "Queue": "Applications running now: 1 form types at a time",
    "Accounts": "Accounts and codes: what the app made, and the mail it read",
    "Activity": "Activity: every run newest first, the sends nothing can take back, and"
                " the risk each site has shown",
    "Usage": "Usage: what the app spent, by day, by week and by month",
    "Set": "Settings: 11 sections, each saved the moment you change it",
    "Resume": "My resume: your profile, and the master resume written from it",
    "Facts": "Applicant details: what a form asked, what the app answered, and where the"
             " answer came from",
    "Ref": "Referrals: the people found at each company, and every ask that went out",
    "Casey": "Casey: the chat, its work log, its action cards and its 2 chips",
    "DiscoverEmpty": "Discover, the first scan (onboarding ends here)",
    "DiscoverEmptyDark": "Discover, the first scan, dark",
})

boards, order, notes = {}, [], {}
y = 0
for i, (heading, names) in enumerate(rows):
    for k, name in enumerate(names):
        boards[name + ".dc.html"] = {
            "x": k * PITCH, "y": y, "w": W, "h": H,
            "title": TITLES[name], "expand": "fill", "is_interactive": True,
        }
        order.append(name + ".dc.html")
    notes["t%d" % i] = {
        "x": 0, "y": y - 260, "text": heading, "kind": "title1",
        "maxW": max(len(names) * PITCH - 80, 1280),
    }
    y += ROW

parts = [("Shell", 1280, 800, "Shell: the app window (sidebar, Discover, Job detail, Casey)"),
         ("AppsScreen", 1280, 800,
          "AppsScreen: Applications (board, application, documents, questions, both dialogs)"),
         ("ApplyScreen", 1280, 800,
          "ApplyScreen: the live application view, the queue, and Accounts and codes"),
         ("RefScreen", 1280, 800,
          "RefScreen: Referrals (People, Asks, the ask dialog, Casey's chat about a job)"),
         ("CaseyScreen", 1280, 800,
          "CaseyScreen: Casey in depth (the chat, the work log, the cards, both menus)"),
         ("UsageScreen", 1280, 800,
          "UsageScreen: Usage and Activity (the spend, the runs, Sends, Risk, a step log)"),
         ("SetScreen", 1280, 800,
          "SetScreen: Settings, My resume and Applicant details (11 sections, 2 tabs, 2 tables)"),
         ("Onboarding", 1280, 800, "Onboarding: every step, by prop"),
         ("Bar", 1280, 44, "The mockup bar (not the app)"),
         ("Mascot", 220, 180, "Casey"),
         ("CaseyFace", 64, 64, "Casey face (1 chat)"),
         ("Icon", 24, 24, "Icons"),
         ("Brand", 24, 24, "Provider marks")]
x = 0
for name, w, h, title in parts:
    boards[name + ".dc.html"] = {"x": x, "y": y, "w": w, "h": h, "title": title}
    order.append(name + ".dc.html")
    x += w + 80
notes["t_parts"] = {"x": 0, "y": y - 260, "text": "Parts, copied from the screen canvas",
                    "kind": "title1", "maxW": x - 80}

index = {
    "v": 3,
    "createdOnFiles": {"v": 1, "at": "2026-12-15T09:00:00Z"},
    "title": "Finds you jobs v0.1.0 clickable mockup",
    "launch": {"view": "focused", "file": "Main.dc.html"},
    "pages": [],
    "boards": boards,
    "order": order,
    "notes": notes,
    "designSystems": [],
}
open(os.path.join(ROOT, "canvas.json"), "w", encoding="utf-8").write(
    json.dumps(index, indent=1, ensure_ascii=False)
)
print(len(order), "artboards,", len(os.listdir(ROOT)), "files in", ROOT)
