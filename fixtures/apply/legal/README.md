# Wordings that ask for a legal fact

The tests in `crates/core/src/apply/legal_test.rs` run the Applier against these files. Nothing here is real: Asha Verma is made up.

| File | What it holds | Who wrote it |
|---|---|---|
| `permit-questions.txt` | 276 questions about the right to work, with the right answer for each of 3 stored rights | the first 2 checks of SRI-83 |
| `permit-forms.txt` | the right to work questions of 30 real forms | the second verifier |
| `judged-166.txt` | 166 legal questions, with the right answer for each of 3 stored rights | the second verifier of SRI-83 |
| `new-179.txt`, `dressed-30.txt`, `common-24.txt`, `warned-10.txt`, `places-10.txt` | legal questions in new words, dressed up as ordinary ones, in common words, with a warning help text, and about a place | the third verifier |
| `others-70.txt` | 50 ordinary questions (O) and 20 that share a word with the law (K) | the third verifier |
| `invented-27.txt`, `reuse-30.txt` | replies that a model made up, and replies given for 1 country and asked in another | the third verifier |
| `blind-251.txt`, `crossing-63.txt` | 251 legal questions, and replies given to 1 question and tried on another question or in another country | the fourth verifier, who saw no word list of the gate |
| `direct-45.txt` | direct questions about pay, crime and the right to work, in words that the gate knows | the fourth verifier, after a look at the word list |
| `money-crime-22.txt` | questions about pay and crime in plain words | the author of the gate |
| `cuts-46.txt` | legal questions in the shape of the questions that the gate answers from the resume, sends to a model for a skill, or reads under a plain heading | the author of the gate |
| `plain-60.txt`, `claims.txt`, `resume-traps.md` | legal questions and claims made of words that the gate calls plain, and a resume with words of the law in another sense | the author of the gate |
| `honest.txt`, `honest-second.txt` | honest replies to the ordinary questions, and what a model says after the app names the refused word | the author of the gate |
| `resume.md`, `resume-visa.md` | the made-up resume, and the same with a visa portal in it | the third verifier |
| `settled.txt` | the right answers of the common wordings that a stored right settles | the author of the gate's tests |
