# Where these fixtures come from

Every email address in a fixture reads `redacted@example.com`. A line here names every other change.

Each board below was read once, on 2026-12-23 unless its row names another day, with `curl -sS --compressed -A 'findsyoujobs/0.1.0' '<address>'`. A job is here whole or not at all. The JSON was printed again with 1 field on each line.

| File | Address | What was cut |
|---|---|---|
| `greenhouse.json` | `https://boards-api.greenhouse.io/v1/boards/anthropic/jobs?content=true` | 3 of 737 jobs kept, and `meta.total` set to 3 |
| `lever.json` | `https://api.lever.co/v0/postings/palantir?mode=json&skip=0&limit=100` | 3 of 100 jobs kept |
| `lever-pay.json` | `https://api.lever.co/v0/postings/zoox?mode=json&skip=0&limit=100` | 2 of 100 jobs kept |
| `ashby.json` | `https://api.ashbyhq.com/posting-api/job-board/langchain?includeCompensation=true` | 4 of 100 jobs kept |
| `workday.json` | `https://nvidia.wd5.myworkdayjobs.com/wday/cxs/nvidia/NVIDIAExternalCareerSite/jobs`, a POST of `{"limit":20,"offset":0,"searchText":"","appliedFacets":{}}` | 3 of 20 jobs kept, `total` set from 2000 to 3, and `facets` removed |
| `workday-detail.json` | `https://nvidia.wd5.myworkdayjobs.com/wday/cxs/nvidia/NVIDIAExternalCareerSite/job/Israel-Tel-Aviv/Senior-AI-Networking-Software-Engineer_JR2032317` | Nothing |
| `smartrecruiters.json` | `https://api.smartrecruiters.com/v1/companies/Freshworks/postings?limit=100&offset=0`, and the same address with `offset=100` | 2 of 114 jobs kept, and `totalFound` set to 2 |
| `smartrecruiters-detail.json` | `https://api.smartrecruiters.com/v1/companies/Freshworks/postings/744000163333090` | Nothing |
| `workable.json` | `https://apply.workable.com/api/v1/widget/accounts/huggingface?details=true` | Nothing |
| `bamboohr.json` | `https://thelabnyc.bamboohr.com/careers/list` | Nothing |
| `bamboohr-detail.json` | `https://thelabnyc.bamboohr.com/careers/256/detail` | Nothing |
| `bamboohr-empty.json` | `https://budibase.bamboohr.com/careers/list` | Nothing. The board had no job that day |
| `breezy.json` | `https://aimpoint-digital.breezy.hr/json` | Nothing |
| `breezy-detail.html` | `https://aimpoint-digital.breezy.hr/p/2ba45fb440c2-senior-ai-engineer-2027-us-col` | The styles and the scripts, except the `application/ld+json` one |
| `personio.xml` | `https://ommax.jobs.personio.de/xml` | 2 of 56 jobs kept |
| `recruitee.json` | `https://causalens.recruitee.com/api/offers/` | Nothing |
| `teamtailor.rss` | `https://graviteetopcoltd.teamtailor.com/jobs.rss` | 3 of 26 jobs kept |
| `remoteok.json` | `https://remoteok.com/api`, on 2026-12-31 | The notice in the first row and 3 of 100 jobs kept |
| `remotive.json` | `https://remotive.com/api/remote-jobs`, on 2026-12-31 | 3 of 10 jobs kept, and `job-count` set to 3 |
| `arbeitnow.json` | `https://www.arbeitnow.com/api/job-board-api`, on 2026-12-31 | 3 of the 300 jobs on page 1 kept, and `links.next` set to null |
| `hackernews-threads.json` | `https://hn.algolia.com/api/v1/search_by_date?tags=story,author_whoishiring`, on 2026-12-31 | 3 of 20 threads kept, without `_highlightResult` and `children` |
| `hackernews.json` | `https://hn.algolia.com/api/v1/search_by_date?tags=comment,story_50716606&hitsPerPage=1000`, on 2026-12-31 | 6 of 397 comments kept, without `_highlightResult`, `_tags`, `author` and `updated_at` |
| `weworkremotely.xml` | `https://weworkremotely.com/remote-jobs.rss`, on 2026-12-31 | 3 of 100 jobs kept |
| `jobicy.xml` | `https://jobicy.com/?feed=job_feed`, on 2026-12-31 | 2 of 200 jobs kept |
| `landing-jobs.xml` | `https://landing.jobs/feed`, on 2026-12-31 | 2 of 64 jobs kept |
| `fingerprints.json` | None. 8 job descriptions from the old app's scoring bench, `docs/internal/evidence/2026-09-25-scoring-bench/dataset.json`, read on 2026-12-23 | `python_fingerprint` is `to_signed64(simhash64(description))` from the old app's `sidecar/modules/scraper/fingerprint.py`, run after the redaction |

The pages below are in `boards/`. Google Chrome on a Mac in India, signed in to nothing, showed each one on 2026-12-31, and its HTML was saved once the page had drawn. Every script, style, image and button was removed, and so was every attribute except `id`, `href`, `title`, `datetime`, `data-testid`, `data-qa`, `data-xds`, `target`, `hidden`, `lang`, `type` and the class `icon-lane`.

| File | Address | What was cut |
|---|---|---|
| `arbeitsagentur.html` | `https://www.arbeitsagentur.de/jobsuche/suche?angebotsart=1&was=Software+Engineer&wo=M%C3%BCnchen&umkreis=25&sort=veroeffdatum&page=1` | The heading and 3 results kept |
| `arbeitsagentur-detail.html` | `https://www.arbeitsagentur.de/jobsuche/jobdetail/10001-1004204209-S` | The title and the text kept |
| `arbeitsagentur-elsewhere.html` | `https://www.arbeitsagentur.de/jobsuche/jobdetail/12336-a26f1128j0459515-S` | The title and the link to the other site kept |
| `xing.html` | `https://www.xing.com/jobs/search?keywords=Software%20Engineer&location=Berlin&sort=date` | The heading and 3 of 12 results kept, 1 of them an advert of another site. Each result got a `style` that keeps the size the site's own styles gave it, so that a click can reach its link |
| `xing-none.html` | `https://www.xing.com/jobs/search?keywords=Engineer&location=&sort=date` | The headings kept |
| `xing-detail.html` | `https://www.xing.com/jobs/berlin-software-engineer-plattformen-anwendungen-158813256` | The title and the text kept |
| `xing-senior-detail.html` | `https://www.xing.com/jobs/berlin-senior-software-engineer-ki-gestuetzte-entwicklung-159611552` | The title and the text kept |
| `reed.html` | `https://www.reed.co.uk/jobs?keywords=Software+Engineer&location=London&dateCreatedOffSet=lastweek&pageno=1` | The heading and 3 results kept |
| `reed-2.html` | `https://www.reed.co.uk/jobs?sortby=DisplayDate&keywords=software%20engineer&location=London&pageno=2` | The heading and 2 results kept |
| `reed-none.html` | `https://www.reed.co.uk/jobs?sortby=DisplayDate&keywords=zzqqxxjj&location=London` | The heading kept |
| `reed-detail.html` | `https://www.reed.co.uk/jobs/ai-software-engineer-investment-management-c-net-angular/57716391` | The title and the text kept |
