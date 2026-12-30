# Where the captured forms come from

A file whose name starts with `captured-` is a real employer's form. Chrome loaded the posting, and the file keeps the form as the page held it. The scripts, the iframes and the styles are out, and so is the text of the posting around the form.

| File | Posting | Taken | SHA-256 |
|---|---|---|---|
| `captured-prodigal.html` | [Forward Deployed Engineer, AI Agents, at Prodigal](https://job-boards.greenhouse.io/prodigal/jobs/5260510007) | 2026-12-30 | `5f5bc1478dbdea0479d01026868cf38ae3bd5eb60882c9503517735a560d11d1` |

`code-step.json` is what the app's own reader, `crates/core/src/apply/form.js`, gave for the fields of [Senior AI Engineer at Emergence AI](https://job-boards.greenhouse.io/emergenceai/jobs/4514510009) on 2026-12-30, once the page wanted a mailed code. Nobody clicked Submit for it. The app was on the real page in its own Chrome, and a script gave Greenhouse's own form component the state that the server's answer gives it. The page then drew its code step by itself. `code` holds all its fields, and `refused` the 8 boxes after an error. The address and the words "This code is not right." are ours, because the server sends those.

An agent wrote the other forms in this folder by hand.
