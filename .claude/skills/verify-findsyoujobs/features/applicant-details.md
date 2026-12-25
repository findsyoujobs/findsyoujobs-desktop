# Settings: Applicant details

Applicant details holds the facts that employers' forms ask and that the resume may not say: the contact details, the address, the links, the countries where the user may work, and the job they have now. The app saves each change at once, and says beside a field when it did not.

## Sub-features

- `applicant-refused` keeps an email, a phone or a link that no form can use as the user typed it, says "Not saved." and the reason beside it, and hides the note "Saved as you change it".
- `applicant-country` adds a country with no answer, and says so until the user picks one.
- `applicant-notice` keeps "After a notice period" and "I gave notice already" at once, and asks for the days or the last day.
- `applicant-left` shows all of this again after the user opened another section.
- `applicant-kept` shows the saved answers again after a quit and a new start. A refused text is gone then, because the app never saved it.

## How to get to it (user POV)

- Choose "Settings" in the sidebar, then "Applicant details" in the list of sections, under "Your job search".

## Driving it with qa.py

Preconditions:

- [The short way through](./onboarding.md#the-short-way-through) onboarding is done.
- `qa.py doctor --run <run>` prints no `FAIL` line.
- Applicant details is open: `qa.py click --run <run> --role button --name "Settings"`, then `qa.py click --run <run> --role button --name "Applicant details"`.

- **Type a bad phone.** Run `qa.py fill --run <run> --role textbox --name "Phone, with its country code" --value "12"`, then `qa.py press --run <run> --key Enter`. The snapshot has the textbox with `[value="12"] [invalid]`, and an alert that starts with "Not saved. This is not a full phone number."
- **Type a bad email.** Do the same in "Email" with `not an email`. The alert starts with "Not saved. This is not a full email address." No line says "Saved as you change it".
- **Type a bad link.** Do the same in "LinkedIn" with `my linkedin`. The alert starts with "Not saved. This is not a link to a web page."
- **Add a country.** Run `qa.py select --run <run> --role combobox --name "Add a country" --option "India"`. The snapshot has `- combobox "India" [value="Pick an answer"]` and the text "No answer yet. Pick one, or the app asks you when a form needs it."
- **Pick a notice period.** Run `qa.py select --run <run> --role combobox --name "When you can start" --option "After a notice period"`. The text "How many days? Type the number, or the app asks you when a form needs it." shows under the empty field.
- **Leave and come back.** Click "General", then "Applicant details". Every value and every message above is still there.
- **Put them right.** Fill the email with `asha@example.com`, the phone with `+91 98765 43210`, the link with `linkedin.com/in/asha`, and the days with `60`. Press Enter after each of the first 3, and click another field after the days. No alert is left, "Saved as you change it" shows, and the link reads `https://linkedin.com/in/asha`.
- **Confirm it is kept.** Quit, launch on the same run and open the section. The same answers show.

## Gotchas

- Never `click` a combobox. It opens the native list of macOS over the user's screen, and the app then does not end on a quit. Use `select`.
- `fill` leaves the focus in the field, and the app saves when the focus leaves it. The days have no Enter, so click a textbox after them.
- A grey text in a field comes from the resume and is no value. The snapshot shows no `value` for it.
