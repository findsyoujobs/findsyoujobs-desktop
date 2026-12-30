# Where these forms come from

`captured.json` holds questions of real application forms, word for word, with the address of each posting. The tests in `crates/core/src/apply/rules/captured_test.rs` read it. Nothing was sent to any of these employers for this file.

- **Read by the app.** A form with `"by": "form.js"` was open in the app's own headless Chrome on the day in `read`. The app's own reader, `crates/core/src/apply/form.js`, gave each field, and the app opened each list for its answers. The app keeps the first 600 characters around a field in `about`.
- **Read by the lab.** A form with `"by": "lab"` comes from the lab's run on that posting. The lab kept the label, the kind of field, the list and whether the form requires it. The other parts of the field are empty here. It kept no answers of the lists of HPE, Motorola Solutions and OneTrust, so `options` is empty there. The form may be closed now.

A form here has only the questions that a test names. The others were cut. `crates/core/tests/apply/thresholds.rs` puts 3 of the questions on the page `greenhouse.html`, in their own words.

The `.html` pages in this folder and `widgets.js` are not captures. An agent wrote them by hand.
