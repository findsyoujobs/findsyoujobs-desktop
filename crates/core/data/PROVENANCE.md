# Where this data comes from

The app answers every place and job title question from these files. It opens no connection for them.

| File | What it holds | Source |
|---|---|---|
| `cities.tsv.gz` | 34,152 cities over 15,000 people: GeoNames id, name, division, country, population, county | [GeoNames](https://download.geonames.org/export/dump/) `cities15000.zip` |
| `aliases.tsv.gz` | 70,433 other names of those cities, in lowercase with no accents | The same file |
| `admin1.tsv.gz` | 3,865 states, provinces and regions | GeoNames `admin1CodesASCII.txt` |
| `countries.tsv` | 249 countries: ISO 3166-1 codes, English name, ISO 4217 currency, continent, GeoNames id | GeoNames `countryInfo.txt`, read on 2026-12-25 |
| `country_names.tsv` | 2174 other names of those countries, in the app's 13 languages, such as `Deutschland` | [CLDR](https://cldr.unicode.org) 48, read through `Intl.DisplayNames` in Node 26.8.2 on 2026-12-25 |
| `titles.txt.gz` | 46,658 job titles, 1 a line. The title that most employers use comes first | The postings of 292 public job boards, read on 2026-12-25, then [O\*NET](https://www.onetcenter.org/database.html) 30.0, `Alternate Titles.txt` |
| `areas.tsv` | 29 metros and groups of countries, each with its parts | Written by hand. The parts are GeoNames codes |
| `names.tsv` | 68 short names that job postings use, such as `uk` and `nsw` | Written by hand |

The old app's `sidecar/modules/geo/build_data.py` and `sidecar/modules/titles/build_data.py` cut the packed files, at the old app's commit `da25ac6`. The 3 GeoNames files are byte for byte the same here.

`titles.txt.gz` is a new cut. [`cut_titles.py`](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-25-title-box/data/cut_titles.py) in the lab repo makes it in 2 parts:

1. It reads 31,207 postings of the 315 Greenhouse, Lever and Ashby boards in the old app's registry, of which 292 answered. It cuts each title down to the job's name, without the team, the place and the number. The 1,421 names that at least 2 employers use come first, ordered by how many employers use them ([`counts.tsv`](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-25-title-box/data/counts.tsv)).
2. It adds the O\*NET titles that part 1 does not have, the shortest first. It cuts the part in brackets, which 3,572 of the 46,087 titles have.

`countries.tsv` differs from GeoNames in 2 ways. It leaves out Antarctica, which has no currency, and 2 countries that no longer exist, Serbia and Montenegro and the Netherlands Antilles. It gives Bulgaria the euro, which it uses since 2026-01-01, where GeoNames still says BGN.

`country_names.tsv` leaves out a name that `countries.tsv` or an earlier line has, and a name that is also a state or another country, such as `Georgia`.

GeoNames and O\*NET publish their data under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Unicode publishes CLDR under the [Unicode License v3](https://www.unicode.org/license.txt). `THIRD_PARTY_NOTICES.md` credits all 3.
