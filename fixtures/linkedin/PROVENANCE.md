# Where this page comes from

The 4 HTML files are 1 page of LinkedIn as Chrome held it: the profile of a direct connection, seen from a signed-in account. The app's own Chrome opened it once, on 2027-01-01 at 01:40 IST, with the permission of the agent that runs the build. The run clicked nothing, typed nothing, scrolled nothing and sent nothing.

| File | What it is | SHA-256 |
|---|---|---|
| `profile.html` | The page itself, at 1440 by 813 | `25bca3e758ea6bdd0f767154c63007d87a65678b3ab1fa536ac9c5ac87c79360` |
| `profile-frame-0.html` | A frame of 300 by 250 with an advertisement. It has a `header` with a picture, and the picture's name is a company's | `61b670d7d28e8a1acd91ed71ecc44404f60dea6f95fcc81663bc52017f931f2d` |
| `profile-frame-1.html` | A frame of 300 by 250 with a picture alone | `cd4b967d5f8cfabedef0ccc889cd0216a6b410f2077963587a032f236207e3c9` |
| `profile-frame-2.html` | A second page of LinkedIn, as large as the window and with an opacity of 0. Its top bar has the "Me" button, with the name of the signed-in account | `5a3f57df76b03150f643b5a07c372e3dffbdd1f789b61272a3557d21331220e9` |

All 4 have the same origin. The name in `profile-frame-2.html` was `{:memberName}` at 1,570 ms into the load, and the account's name at 1,733 ms. A test puts the first text back.

## What was taken out

No file holds anybody's data.

- Every word is a mask, such as `w82`, unless it is on a list of 233 common words of LinkedIn's own buttons and labels. The same word has the same mask in all 4 files.
- Every part of an address is a mask, such as `s356`, unless it is on a list of LinkedIn's own paths. So are the ids and the class names that could name somebody.
- The pictures, the scripts, the comments, and the `meta` and `link` tags are gone. The page keeps 1 style rule for each look, with the place and the size that Chrome drew.
- Each number of followers is 1,000.
- The frames inside `profile-frame-2.html` are empty. They were 0 by 0 and of other sites, and the run did not record them.

## What was put back by hand

- The title. It was recorded beside the page: `(24) w368 w82 | LinkedIn`.
- The place of the second page under the page. The recorder writes a negative `z-index` as 1, so in the recording the second page covered everything. On the real page it did not: in the same run, the app's own read found the person's "Message" on top.
