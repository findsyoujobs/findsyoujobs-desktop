# Where this data comes from

The app answers every place and job title question from these files. It opens no connection for them.

| File | What it holds | Source |
|---|---|---|
| `cities.tsv.gz` | 34,152 cities over 15,000 people: GeoNames id, name, division, country, population, county | [GeoNames](https://download.geonames.org/export/dump/) `cities15000.zip` |
| `aliases.tsv.gz` | 70,433 other names of those cities, in lowercase with no accents | The same file |
| `admin1.tsv.gz` | 3,865 states, provinces and regions | GeoNames `admin1CodesASCII.txt` |
| `countries.tsv` | 249 countries: ISO 3166-1 codes, English name, ISO 4217 currency, continent, GeoNames id | GeoNames `countryInfo.txt`, read on 2026-12-25 |
| `country_names.tsv` | 2174 other names of those countries, in the app's 13 languages, such as `Deutschland` | [CLDR](https://cldr.unicode.org) 48, read through `Intl.DisplayNames` in Node 26.8.2 on 2026-12-25 |
| `titles.tsv.gz` | 46,658 job titles, each after the number of employers that use it. The title that most employers use comes first | The postings of 292 public job boards, read on 2026-12-25, then [O\*NET](https://www.onetcenter.org/database.html) 30.0, `Alternate Titles.txt` |
| `areas.tsv` | 30 metros and groups of countries, each with its parts | Written by hand. The parts are GeoNames codes |
| `names.tsv` | 75 short names that job postings use, such as `uk` and `nsw` | Written by hand |
| `posted.tsv` | 182 more names that postings and lists of cities use, each with its place, such as `banglore` and `korea, republic of`. The place picker offers none of them | Written by hand, from the place texts of the public job boards that the app read on 2026-12-26, and 6 from the reader's test texts of 2026-12-27 |
| `codes.tsv` | 137 codes of the states of 12 countries, such as `BY` for Bavaria in Germany | Written by hand. The divisions are GeoNames codes |
| `form_names.tsv` | 4 cities, each by the name that Greenhouse's list "Location (City)" knows. The list offers nothing for "New York City" and "Frankfurt am Main", and only "Kreisfreie Stadt Köln" in Germany for "Köln". For "Århus" it offers "Aarhus" | Written by hand, from what that list offered on 2026-12-31. New York and Aarhus are 2 of the 217 cities that 1,055 real postings name first. Frankfurt and Cologne are not, and the list was asked for them by hand |
| `suburbs.tsv` | 38 cities, each with its boroughs and suburbs, such as Brooklyn in New York City | Written by hand. The parts are GeoNames codes |

The old app's `sidecar/modules/geo/build_data.py` cut the 3 GeoNames files, at the old app's commit `da25ac6`. They are byte for byte the same here.

## The job titles

`titles.tsv.gz` has 2 kinds of titles:

- **1,421 titles from postings.** On 2026-12-25 the app's own board reader read the public Greenhouse, Lever and Ashby boards of 315 employers, and 292 answered, with 31,207 postings. We took only the title of each posting. The cut keeps the job's name, without the team, the place and the number, and counts the employers that use it. A name that only 1 employer uses is left out.
- **45,237 titles from O\*NET.** These are the alternate titles that no 2 of those employers use, without the parts in brackets. Their number of employers is 0.

**License of the titles from postings.** We hold no license for them and rely on none. A job title such as "Software Engineer" is a fact about an employer's job and a short phrase, and US copyright covers no [names, titles and short phrases](https://www.ecfr.gov/current/title-37/section-202.1). The file holds no posting text and no link to a posting, and it does not say which employers use a title. This is our own reading, and no lawyer has checked it.

To build the file again:

1. Read the boards with `Board::list` in `crates/sources/src/board.rs`. Write the board's link, a tab and the title of each posting, 1 posting a line, and pack the file with gzip as `postings.tsv.gz`. We keep the postings of 2026-12-25 outside this repo. The SHA-256 of that file starts with `c049c0bffbdb31c0`.
2. Download [`Alternate Titles.txt`](https://www.onetcenter.org/dl_files/database/db_30_0_text/Alternate%20Titles.txt) of O\*NET 30.0.
3. Run `python3 crates/core/data/cut_titles.py postings.tsv.gz "Alternate Titles.txt" crates/core/data/titles.tsv.gz`. The same 2 files give the same titles.

A new read of the boards gives other postings, so the numbers of employers change with it.

## The countries

`countries.tsv` differs from GeoNames in 2 ways. It leaves out Antarctica, which has no currency, and 2 countries that no longer exist, Serbia and Montenegro and the Netherlands Antilles. It gives Bulgaria the euro, which it uses since 2026-01-01, where GeoNames still says BGN.

`country_names.tsv` leaves out a name that `countries.tsv` or an earlier line has, and a name that is also a state or another country, such as `Georgia`.

## Licenses of the sources

GeoNames and O\*NET publish their data under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Unicode publishes CLDR under the [Unicode License v3](https://www.unicode.org/license.txt). `THIRD_PARTY_NOTICES.md` credits all 3.
