# A row beside its browser, the live view

A row of the sidebar opens in the main area. Its steps stand on one side, and its browser on the other. The live view is that browser. It shows the employer's form while the app fills it, and the picture is the page in the app's own Chrome, drawn again after each change.

## Sub-features

- `live-open` opens a row of the sidebar beside its browser. "Open live view" in the window of a card opens the same row.
- `live-steps` lists what the app did, does now and does next, and only what it knows. A line under the step that runs names the question the app answers.
- `live-rest` shows the last picture of the form once no page is open, or the tailored resume if there is no picture.
- `live-loading` shows 5 grey bars until the first picture of the page.
- `live-watching` shows the form, and each value as the app types it.
- `live-left` stops the pictures when the user opens another screen, and the app goes on with the form.
- `live-around` shows the page's address, "Live", and a blue ring around the page while the app works on it.
- `live-stop` closes the form and leaves it unsent. Once a press of yours or a last "Continue" may have sent it, the hint of the button says so, and the card then asks "Was it sent?".
- `live-control` gives the page to the user. Their clicks and keys go to the form, and the app waits.
- `live-back` gives the page back. The app keeps what the user typed and fills the rest.
- `live-captcha` shows that the form has a CAPTCHA, which only the user can solve.
- `live-code` shows the step "It wants an email code". With a connected mailbox the app reads the code there and types it. Without one it asks the user for the code, and "Connect your mailbox" opens Settings.
- `live-answers` asks the questions of the form in the step that waits, and "Save and continue" keeps all the answers. After the last one the app fills in and sends the form.
- `live-sent` asks "Did the employer get it?" in the step "Was it sent?".
- `live-resume` opens the tailored resume in place of the page with "Read it", and "Back to the page" brings the page back.
- `live-pause` stops the app before it presses Submit. "Pause here" shows on that step while the pointer is on it or the keyboard focus is in it.
- `live-notes` keeps the candidate's notes under the steps.
- `live-casey` sends a message to the chat about this job from the field under the steps. This screen has no bubble.
- `live-ended` turns the pages into 1 step, such as "Answers in the form: 21", and the next step says how the run ended.

## How to get to it (user POV)

- Choose "Applications" in the sidebar, then a card in Queued whose resume is ready. Choose "Review and send", then "Send to" with the company's name. "Open live view" shows beside "Stop" while the app works on the form.
- At any time, press the row of the application in the sidebar.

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
- **Open the view.** Click "Open live view" and run `qa.py shot --run <run> live-1-loading`. The heading names the job, and the row of the company is the only button of the sidebar with `[current=page]`. The picture shows 5 grey bars until the posting is there. The step that runs is "Open the form" with "Now" at its end.
- **See the form.** Wait until the stand prints `A FORM ASKS`, then run `qa.py shot --run <run> live-2-watching`. The picture shows the employer's own page, with the resume attached and a blue ring around it. The bar holds the page's address and "Live". The list has "Opened the form" with its time, and "Page 1" with "Now". The line under it names the question, such as "Writing the answer to: Why do you want to work here?". A dotted line leads to "Press Submit", or to "Stop before Submit" with the stop on.
- **Leave while it works.** Click "Applications", then the row of the company in the sidebar, and take a shot. The view shows the same page again, although nothing on it changed.
- **See it move.** Write `free` to the stand and take 3 more shots, 1 second apart. Each shows more answers in the picture, and the line under the step names another question.
- **See the end.** Run `qa.py wait --run <run> --line 'button "See them"'` and take a shot. The blue ring is gone. The bar reads "Picture of the page" with the time, and the last picture of the form stands under it. The pages are 1 step with the count of the answers. Click "See them", and the step lists each question with its answer. The last step says what the application needs. With the stop on, it reads "Test run ended", with the line "This is a test run, so the app did not send the application.".
- **Stop a form.** Write `hold` to the stand, start the form of another application, open the view and wait for `A FORM ASKS`. Click "Stop this application". The last step reads "Stopped", and the row moves to its group.
- **Stop before the form.** Hold the model with 1 form open, then start the form of another application and open its row. "Open the form" has the line "Queued for autopilot. Autopilot fills 1 form at a time.". Click "Stop this application". No form of it opened, so nothing says "Stopped": "Open the form" has "Review and send" again. Write `free` to the stand for the first form.
- **Answer in the step.** Let a form end with questions. The step reads "Only you know these: 2", and the form "What forms asked you" stands under it. Fill 1 field and click "Save and continue": nothing is saved, and the focus goes to the empty field. Fill the rest and click it again. The app starts the form once more.
- **Read the resume.** Hold the model with a form open and click "Read it". The resume stands in place of the page, and the app goes on with the form. Click "Back to the page".
- **Pause before Submit.** Only a run after `launch --submits` has this step, so the limits of "Take control" below hold for it. Hold the model, and click "Pause here". The step says "The app stops here and waits for you.". Write `free` to the stand. Once the form is full, the row moves to Needs you with "Ready for Submit", and the step "Press Submit" has a button of that name. Nothing goes out until you press it, also when you open another screen.
- **Write to Casey.** Run `qa.py fill --run <run> --role textbox --name "Message Casey" --value "What is my notice period?"` and click "Send to Casey". Casey's window opens on the chat about this job with your message in it.
- **Take control.** With the stop on, the app gives the page to nobody, because a click of yours could send the form. So only a run after `launch --submits` can take this step and the 4 after it, for the candidate's own application. Never take them for a made-up candidate. `cargo test -p findsyoujobs-core --test apply r9_5` takes the page on recorded forms. Write `hold` to the stand, start the form, open the view and wait for `A FORM ASKS`. Click "Take control". The bar reads "You are typing", a pill over the page "Your keys and clicks go to this page", and the step that runs "Paused while you have control". The blue ring is gone, from the page and from the avatar of the row.
- **Type into the form.** `qa.py` has no verb for a place on the picture. Use `hand.py` from the lab repo, `coding-agent/evidence/2026-12-30-live-3/scripts`. It posts real mouse and key events to the process of your run alone, so nobody's pointer moves and no other app loses the focus. Click an empty field on the picture and type. The picture shows the text in the employer's field.
- **Hand back.** Click "Hand back", then write `free` to the stand. The app keeps your text, asks the model again and fills the rest. In `form_answers`, the source of your answer is `candidate`.
- **See a CAPTCHA.** Use a posting that shows its CAPTCHA beside Submit, such as many on applytojob.com. When the form is full, the step "Stopped at a CAPTCHA" shows with "Take control" and "The app could not pass this one.". The window of the card says "An image CAPTCHA stopped the form.", and a view opened later says the same. Take control, change a field, and hand back.
- **Leave or stop while in control.** Click "Discover" while you have control. The app goes on with the form. In a second run, click "Stop this application" instead. The last step reads "Stopped".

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
