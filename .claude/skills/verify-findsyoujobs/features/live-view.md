# The live view

The live view shows the employer's form while the app fills it. The picture is the page in the app's own Chrome, drawn again after each change.

## Sub-features

- `live-open` opens the view from an application whose form the app fills now.
- `live-loading` shows 5 grey bars until the first picture of the page.
- `live-watching` shows the form, and each value as the app types it.
- `live-new-tab` follows the app into the tab that a posting's "Apply" link opens.
- `live-left` stops the pictures when the user opens another screen, and the app goes on with the form.
- `live-ended` says how the run ended, with a button back to the application.

## How to get to it (user POV)

- Choose "Applications" in the sidebar, then a card in Queued whose resume is ready. Choose "Review and send", then "Send to" with the company's name. "Open live view" shows beside "Stop" while the app works on the form.

## Driving it with qa.py

Preconditions:

- **The stand.** It writes applications to fixture forms into the data folder of a run, then serves those forms and a model. No screen adds a job by the address of a fixture form. Build it from the lab repo, `coding-agent/evidence/2026-12-30-live-view/stand`, whose README has the commands. It prints `MODEL <address>` when the data folder is ready.
- A run whose app was launched 1 time, quit, seeded by the stand, and launched again with `qa.py launch --run <run>`.
- The address of each form starts with `http://127.0.0.1:`. Send to no other address.
- OpenRouter is connected to the stand's model with a made-up key, as in [AI models](./ai-models.md).
- `qa.py doctor --run <run>` prints no `FAIL` line.

"Click" means `qa.py click --run <run> --role button --name "<name>"`.

- **Hold the model.** Write `hold` to the stand. The form then stands still at its first question to the model, so there is time to look.
- **Start the form.** Open the application, click "Review and send", then "Send to Kelpie Pay". Run `qa.py wait --run <run> --line 'button "Open live view"'`.
- **Open the view.** Click "Open live view" and run `qa.py shot --run <run> live-1-loading`. The heading names the job and the company, and no button of the sidebar has `[current=page]`. The picture shows 5 grey bars in a frame with a blue edge, or the form if Chrome was faster.
- **See the form.** Run `qa.py shot --run <run> live-2-watching`. The picture shows the form's own page.
- **See it move.** Write `free` to the stand and take 3 more shots. Each shows more answers.
- **See the end.** Run `qa.py wait --run <run> --line 'button "Open it"'` and take a shot. The frame shows Casey and "Sent. The employer has it.". The stand prints 1 line that starts with `A FORM CAME`. Click "Open it", and the application is open.
- **Leave while it works.** Start another application and open its view. Click "Discover", then "Applications". The application is still open. "Open live view" shows the page as it is now.

## Gotchas

- A snapshot does not hold the picture. Look at the `.png` file to see the form.
- The page is 756 x 469 pixels in Chrome, so its text is soft in a big window.
- The app fills a fixture form in about 20 seconds. Hold the model before a step that needs the form to stand still.
