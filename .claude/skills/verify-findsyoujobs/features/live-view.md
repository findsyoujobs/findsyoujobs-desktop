# The live view

The live view shows the employer's form while the app fills it. The picture is the page in the app's own Chrome, drawn again after each change.

## Sub-features

- `live-open` opens the view from an application whose form the app fills now.
- `live-loading` shows 5 grey bars until the first picture of the page.
- `live-watching` shows the form, and each value as the app types it.
- `live-left` stops the pictures when the user opens another screen, and the app goes on with the form.
- `live-around` shows the page's address, the pictures of the last second, a pill with the state, and a strip that counts the answers.
- `live-stop` closes the form and leaves it unsent.
- `live-control` gives the page to the user. Their clicks and keys go to the form, and the app waits.
- `live-back` gives the page back. The app keeps what the user typed and fills the rest.
- `live-captcha` shows that the form has a CAPTCHA, which only the user can solve.
- `live-code` says "Waiting for a code" under the picture. With a connected mailbox the app reads the code there and types it. Without one it asks the user for the code, and "Connect your mailbox" opens Settings.
- `live-ended` shows that no form is open. The strip says how the run ended, with a button back to the application.

## How to get to it (user POV)

- Choose "Applications" in the sidebar, then a card in Queued whose resume is ready. Choose "Review and send", then "Send to" with the company's name. "Open live view" shows beside "Stop" while the app works on the form.

## Driving it with qa.py

Preconditions:

- **A real posting.** Every run uses the live form of an open job, at another company each time. Look at the posting first: a closed one leads to the company's list of jobs. Make no form of your own and use no saved copy.
- **The stop before Submit.** `qa.py launch` turns the setting `stops_before_submit` on, and the app then sends no form ([R11.46](../../../../coding-agent/specs/11-applier.md#r11-46)). From its first write in the form, Chrome holds back each request with a body, each page and each frame. A form that uploads the resume at once, or asks for a list with a POST, can't get that field. The run then ends with `request_held_back`, and its detail names the field. `held back.json` in the run's folder under `apply_runs` lists what Chrome held back. [Section 5.7](../../../../coding-agent/specs/11-applier.md#57-what-a-test-run-leaves-open) of the spec lists what still goes out, so use a job that fits the candidate. With `launch --submits` the run sends a real application, so it needs the candidate's own facts, and each job gets 1.
- **The stand.** It writes applications to these postings into the data folder of a run, then plays the AI model for a made-up candidate, so no call costs money. Build it from the lab repo, `coding-agent/evidence/2026-12-30-live-view/stand`, whose README has the commands. It prints `MODEL <address>` when the data folder is ready.
- A run whose app was launched 1 time, quit, seeded by the stand, and launched again with `qa.py launch --run <run>`.
- OpenRouter is connected to the stand's model with a made-up key, as in [AI models](./ai-models.md).
- `qa.py doctor --run <run>` prints no `FAIL` line.

"Click" means `qa.py click --run <run> --role button --name "<name>"`.

- **Hold the model.** Write `hold` to the stand. The form then stands still at its first question to the model, so there is time to look.
- **Start the form.** Open the application, click "Review and send", then "Send to" with the company's name. Run `qa.py wait --run <run> --line 'button "Open live view"'`.
- **Open the view.** Click "Open live view" and run `qa.py shot --run <run> live-1-loading`. The heading names the job and the company, and no button of the sidebar has `[current=page]`. The picture shows 5 grey bars in a frame with a blue edge until the posting is there. The pill reads "Opening the page", and the strip "Opening the form.".
- **See the form.** Wait until the stand prints `A FORM ASKS`, then run `qa.py shot --run <run> live-2-watching`. The picture shows the employer's own page, with the resume attached. The pill reads "Watching". The bar holds the page's address, and "Live, 0 frames a second" while the form stands still. The strip counts the answers, such as "1 answer in, 14 to go on this page.".
- **Leave while it works.** Click "Applications". The application is still open. Click "Open live view" and take a shot. The view shows the same page again, although nothing on it changed.
- **See it move.** Write `free` to the stand and take 3 more shots, 1 second apart. Each shows more answers, in the picture and in the strip, and more than 0 frames a second.
- **See the end.** Run `qa.py wait --run <run> --line 'button "Open the application"'` and take a shot. The title is "Live application", and the frame shows Casey over "No form is open.". The strip says how the run ended. With the stop on, it says "The test run ended before Submit.", and the application gives the reason "This is a test run, so the app did not send the application.". Click "Open the application", and it is open.
- **Stop a form.** Write `hold` to the stand, start the form of another application, open the view and wait for `A FORM ASKS`. Click "Stop this application". The strip says "Not sent. You stopped it.".
- **Stop before the form.** Hold the model with 1 form open, then start the form of another application and open its view. It waits, because the app fills 1 form at a time. Click "Stop this application", then write `free` to the stand. When the first form ends, the strip says "Nothing to show.". Click "Open the queue", and the board of applications shows, because the Queue has no screen yet.
- **Take control.** With the stop on, the app gives the page to nobody, because a click of yours could send the form. So only a run after `launch --submits` can take this step and the 4 after it, for the candidate's own application. Never take them for a made-up candidate. `cargo test -p findsyoujobs-core --test apply r9_5` takes the page on recorded forms. Write `hold` to the stand, start the form, open the view and wait for `A FORM ASKS`. Click "Take control". The pill reads "You have control", the bar "You are typing", and a pill over the page "Your keys and clicks go to this page". The frame loses its blue edge.
- **Type into the form.** `qa.py` has no verb for a place on the picture. Use `hand.py` from the lab repo, `coding-agent/evidence/2026-12-30-live-3/scripts`. It posts real mouse and key events to the process of your run alone, so nobody's pointer moves and no other app loses the focus. Click an empty field on the picture and type. The picture shows the text in the employer's field.
- **Hand back.** Click "Hand back", then write `free` to the stand. The strip counts your answer at once. The app keeps your text, asks the model again and fills the rest. In `form_answers`, the source of your answer is `candidate`.
- **See a CAPTCHA.** Use a posting that shows its CAPTCHA beside Submit, such as many on applytojob.com. When the form is full, the pill reads "Casey asked", and the strip "The app could not pass this one." with "Take control". The application says "An image CAPTCHA stopped the form.", and a view opened later says the same. Take control, change a field, and hand back.
- **Leave or stop while in control.** Click "Discover" while you have control. The app goes on with the form. In a second run, click "Stop this application" instead. The strip says "Not sent. You stopped it.".

## Gotchas

- While a film of the window runs, `qa.py shot` saves a blank picture. Take the pictures from the film.
- A snapshot does not hold the picture. Look at the `.png` file to see the form.
- The page is 756 x 469 pixels in Chrome, so its text is soft in a big window.
- After a press of Submit or Return in a field during "Take control", the app presses Submit in that run only after "It was not sent". If the form comes back with an error, the pill reads "Casey asked" and the strip "The form may have gone out."
- A CAPTCHA is for a person to solve. An agent never clicks it. With the stop on, a CAPTCHA before Submit ends the run, because nobody can take the page.
- A hand back tells the app that the CAPTCHA is solved. The app does not check, and presses Submit next.
- macOS spends the first click after the focus on the window itself. `hand.py` makes that click on an empty part of the sidebar.
- The app fills a form in 5 to 20 seconds, and a form with no question for the model never stands still. Film the window for such a run, and take the pictures from the film.
- A form may ask what only the candidate knows, such as the pay. The run then ends with "Not sent. The form asks something only you know.". Answer in the application, and send again.
- The first form of a new data folder kept the 5 grey bars for 28 seconds in 1 run, while the app made the PDF of the resume.
