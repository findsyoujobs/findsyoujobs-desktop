# The live view

The live view shows the employer's form while the app fills it. The picture is the page in the app's own Chrome, drawn again after each change.

## Sub-features

- `live-open` opens the view from an application whose form the app fills now.
- `live-loading` shows 5 grey bars until the first picture of the page.
- `live-watching` shows the form, and each value as the app types it.
- `live-left` stops the pictures when the user opens another screen, and the app goes on with the form.
- `live-code` says "Waiting for a code" under the picture. With a connected mailbox the app reads the code there and types it. Without one it asks the user for the code, and "Connect your mailbox" opens Settings.
- `live-ended` says how the run ended, with a button back to the application.

## How to get to it (user POV)

- Choose "Applications" in the sidebar, then a card in Queued whose resume is ready. Choose "Review and send", then "Send to" with the company's name. "Open live view" shows beside "Stop" while the app works on the form.

## Driving it with qa.py

Preconditions:

- **A real posting.** Every run uses the live form of an open job, at another company each time. Look at the posting first: a closed one leads to the company's list of jobs. Make no form of your own and use no saved copy.
- **The proof build.** The app presses Submit by itself once the form is full. To prove the view without an application, build the app with `coding-agent/evidence/2026-12-30-live-view/live-forms/no-send.patch` from the lab repo, in a clone of your own that you never commit. It stops before Submit, refuses every request but GET, HEAD and OPTIONS, and keeps the resume's upload on this computer. Without the patch the run sends a real application, so it needs the candidate's own facts, and each job gets 1.
- **The stand.** It writes applications to these postings into the data folder of a run, then plays the AI model for a made-up candidate, so no call costs money. Build it from the lab repo, `coding-agent/evidence/2026-12-30-live-view/stand`, whose README has the commands. It prints `MODEL <address>` when the data folder is ready.
- A run whose app was launched 1 time, quit, seeded by the stand, and launched again with `qa.py launch --run <run>`.
- OpenRouter is connected to the stand's model with a made-up key, as in [AI models](./ai-models.md).
- `qa.py doctor --run <run>` prints no `FAIL` line.

"Click" means `qa.py click --run <run> --role button --name "<name>"`.

- **Hold the model.** Write `hold` to the stand. The form then stands still at its first question to the model, so there is time to look.
- **Start the form.** Open the application, click "Review and send", then "Send to" with the company's name. Run `qa.py wait --run <run> --line 'button "Open live view"'`.
- **Open the view.** Click "Open live view" and run `qa.py shot --run <run> live-1-loading`. The heading names the job and the company, and no button of the sidebar has `[current=page]`. The picture shows 5 grey bars in a frame with a blue edge until the posting is there.
- **See the form.** Wait until the stand prints `A FORM ASKS`, then run `qa.py shot --run <run> live-2-watching`. The picture shows the employer's own page, with the resume attached.
- **Leave while it works.** Click "Applications". The application is still open. Click "Open live view" and take a shot. The view shows the same page again, although nothing on it changed.
- **See it move.** Write `free` to the stand and take 3 more shots, 1 second apart. Each shows more answers.
- **See the end.** Run `qa.py wait --run <run> --line 'button "Open it"'` and take a shot. The frame shows Casey and how the run ended. In the proof build it says "Not sent. The app could not fill the form.", and the application gives the reason `click_blocked: the proof build covers it`. Click "Open it", and the application is open.

## Gotchas

- A snapshot does not hold the picture. Look at the `.png` file to see the form.
- The page is 756 x 469 pixels in Chrome, so its text is soft in a big window.
- The app fills a form in 5 to 20 seconds, and a form with no question for the model never stands still. Film the window for such a run, and take the pictures from the film.
- A form may ask what only the candidate knows, such as the pay. The run then ends with "Not sent. The form asks something only you know.". Answer in the application, and send again.
- The first form of a new data folder kept the 5 grey bars for 28 seconds in 1 run, while the app made the PDF of the resume.
