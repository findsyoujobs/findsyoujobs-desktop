# Where these fixtures come from

Every email address in a fixture reads `redacted@example.com`. A line here names every other change.

Each board below was read once on 2026-12-23 with `curl -sS --compressed -A 'findsyoujobs/0.1.0' '<address>'`. A job is here whole or not at all. The JSON was printed again with 1 field on each line.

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
| `fingerprints.json` | None. 8 job descriptions from the old app's scoring bench, `docs/internal/evidence/2026-09-25-scoring-bench/dataset.json`, read on 2026-12-23 | `python_fingerprint` is `to_signed64(simhash64(description))` from the old app's `sidecar/modules/scraper/fingerprint.py`, run after the redaction |
