//! The job boards that the app reads in Chrome: their rows, their addresses, and what a card says.

use dom_query::{Document, Selection};
use findsyoujobs_sources::board::{Listing, lists_newest};
use findsyoujobs_sources::job_boards::{ApplyAt, Card, JobBoard, JobBoards, serves, shipped};
use findsyoujobs_sources::posting::{JobType, Posting, Workplace};
use url::Url;

use crate::Checked;
use crate::boards::fixture;

/// 2026-12-31 at 09:00 UTC.
const NOW: i64 = 1_798_707_600_000;
const HOUR: i64 = 3_600_000;
/// Midnight of that day.
const TODAY: i64 = NOW - 9 * HOUR;

/// Each country that Indeed lists, and its site there.
fn sites_of_indeed() -> Result<Vec<(String, String)>, Box<dyn std::error::Error>> {
    let page = Document::from(fixture("boards/indeed-worldwide.html")?);
    let mut sites = Vec::new();
    for link in page.select("li a").iter() {
        let country = match &*link.attr("data-country-code").ok_or("no country")? {
            "uk" => "GB".to_owned(),
            code => code.to_uppercase(),
        };
        let site = link.attr("href").ok_or("no address")?;
        sites.push((country, site.to_string()));
    }
    sites.sort();
    Ok(sites)
}

fn row(name: &str) -> Result<&'static JobBoard, Box<dyn std::error::Error>> {
    let rows: &'static [JobBoard] = shipped()?.rows.leak();
    let sites: Vec<_> = rows.iter().filter(|row| row.name == name).collect();
    let of_india = sites.iter().find(|row| row.serves("IN"));
    let row = of_india.or(sites.first()).copied();
    Ok(row.ok_or(format!("no row {name}"))?)
}

fn card(place: &str, facts: &[&str], posted: &str) -> Card {
    Card {
        id: String::new(),
        link: "https://www.reed.co.uk/jobs/pilot/7".into(),
        title: "Pilot".into(),
        company: "Acme".into(),
        place: place.into(),
        facts: facts.iter().map(ToString::to_string).collect(),
        posted: posted.into(),
    }
}

/// The only job of a card on this board, as a scan in this country's only board reads it.
fn job(board: &str, card: Card, country: &str) -> Result<Posting, Box<dyn std::error::Error>> {
    let mut listing = Listing::default();
    row(board)?.add(&mut listing, vec![card], Some(country), NOW);
    let job = listing.postings.pop();
    Ok(job.ok_or(format!("{listing:?}"))?)
}

fn posted_at(posted: &str) -> Result<Option<i64>, Box<dyn std::error::Error>> {
    let mut listing = Listing::default();
    row("reed")?.add(&mut listing, vec![card("", &[], posted)], None, NOW);
    Ok(listing
        .postings
        .first()
        .ok_or(format!("{posted}: no job"))?
        .posted_at)
}

#[test]
fn every_row_says_where_a_job_board_works_and_where_its_apply_button_leads() -> Checked {
    let rows = shipped()?.rows;
    let sites = sites_of_indeed()?;
    let of_indeed = sites.iter().map(|(country, _)| &**country).collect();
    let mut read: Vec<(&str, Vec<&str>, bool, ApplyAt)> = Vec::new();
    for row in &rows {
        let countries = row.countries.iter().map(String::as_str);
        match read.last_mut().filter(|(name, ..)| *name == row.name) {
            Some((_, sites, ..)) => sites.extend(countries),
            None => read.push((&row.name, countries.collect(), row.needs_sign_in, row.apply)),
        }
    }
    assert_eq!(
        read,
        [
            ("arbeitsagentur", vec!["DE"], false, ApplyAt::ContactDetails),
            ("xing", vec!["AT", "CH", "DE"], false, ApplyAt::Employer),
            ("reed", vec!["GB"], false, ApplyAt::BoardSignIn),
            ("foundit", vec!["IN"], false, ApplyAt::BoardSignIn),
            ("glassdoor", vec!["IN", "US"], false, ApplyAt::Employer),
            ("indeed", of_indeed, false, ApplyAt::BoardSignIn),
            ("instahyre", vec!["IN"], false, ApplyAt::BoardSignIn),
            ("naukri", vec!["IN"], false, ApplyAt::BoardSignIn),
        ]
    );
    for row in &rows {
        assert!(lists_newest(&row.name), "{}", row.name);
    }
    assert!(!lists_newest("greenhouse"));
    Ok(())
}

/// What each result of a recorded page says, by the selectors of the board's row.
fn cards(row: &JobBoard, page: &Document) -> Vec<Card> {
    let text = |node: Selection| {
        let text = node.text();
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let read = |card: Selection| {
        let link = card.select_single(&row.link);
        let first = |selector: &str| text(card.select_single(selector));
        let id = row.by_id.as_ref().and_then(|by_id| {
            let id = [&card, &link].map(|node| node.attr(&by_id.attribute));
            let id = id.into_iter().flatten().next()?;
            Some(by_id.address.replace("{id}", &id))
        });
        let href = link.attr("href").and_then(|href| {
            let site = Url::parse(&row.url).ok()?;
            let mut link = site.join(&href).ok()?;
            link.set_query(None);
            Some(link.to_string())
        });
        let posted = row.posted.iter().map(|posted| card.select_single(posted));
        let posted = posted.map(|node| {
            let said = ["datetime", "title"].map(|name| node.attr(name));
            let said = said.into_iter().flatten().next();
            said.map_or_else(|| text(node), |said| said.to_string())
        });
        Card {
            id: String::new(),
            link: id.or(href).unwrap_or_default(),
            title: first(&row.title),
            company: first(&row.company),
            place: first(&row.place),
            facts: card.select(&row.facts).iter().map(text).collect(),
            posted: posted.collect(),
        }
    };
    page.select(&row.card).iter().map(read).collect()
}

/// The jobs that a page gives and those the app can't read, then the title, company, place, pay, age in days and link of
/// the first one. Indeed hides 1 of its 4 results, which only a browser can see.
#[test]
fn every_row_reads_the_results_of_its_recorded_page() -> Checked {
    let mut names: Vec<_> = shipped()?.rows.into_iter().map(|row| row.name).collect();
    for (name, country, jobs, first) in [
        (
            "arbeitsagentur",
            "Germany",
            (3, 0),
            [
                "Embedded Linux Entwickler - Robotik & DevOps (w/m/d)",
                "Brunel GmbH NL Mannheim",
                "Puchheim, Oberbayern, Germany",
                "",
                "3",
                "https://www.arbeitsagentur.de/jobsuche/jobdetail/12362-TR312871_10741CS-S",
            ],
        ),
        (
            "xing",
            "Germany",
            (2, 1),
            [
                "Software Engineer Plattformen Anwendungen (m/w/d)",
                "Korsch AG",
                "Berlin, Germany",
                "€56,500 – €70,500",
                "",
                "https://www.xing.com/jobs/berlin-software-engineer-plattformen-anwendungen-158813256",
            ],
        ),
        (
            "reed",
            "United Kingdom",
            (3, 0),
            [
                "Trainee Software Developer",
                "ITOL Recruit",
                "London, United Kingdom",
                "",
                "36",
                "https://www.reed.co.uk/jobs/trainee-software-developer/57610261",
            ],
        ),
        (
            "foundit",
            "India",
            (3, 0),
            [
                "Custom Software Engineer",
                "Accenture",
                "Bengaluru, India",
                "",
                "0",
                "https://www.foundit.in/job/70503022",
            ],
        ),
        (
            "glassdoor",
            "India",
            (3, 0),
            [
                "Software Engineer",
                "Cisco",
                "Bengaluru, India",
                "₹1L - ₹10L (Glassdoor Est.)",
                "6",
                "https://www.glassdoor.co.in/job-listing/-JV.htm?jl=1010362731432",
            ],
        ),
        (
            "indeed",
            "India",
            (4, 0),
            [
                "Associate Software Engineer",
                "Lowe's",
                "Bengaluru, Karnataka, India",
                "",
                "",
                "https://in.indeed.com/viewjob?jk=ece9a6a24cf32bc1",
            ],
        ),
        (
            "instahyre",
            "India",
            (3, 0),
            [
                "Principal / Staff Software Engineer",
                "Nykaa",
                "Bangalore, Noida, India",
                "",
                "",
                "https://www.instahyre.com/job-444818-principal-staff-software-engineer-at-nykaa-bangalore-noida",
            ],
        ),
        (
            "naukri",
            "India",
            (3, 0),
            [
                "Custom Software Engineer",
                "Accenture",
                "Bengaluru, India",
                "",
                "1",
                "https://www.naukri.com/job-listings-custom-software-engineer-accenture-solutions-pvt-ltd-bengaluru-2-to-7-years-301226920232",
            ],
        ),
    ] {
        let row = row(name)?;
        let page = Document::from(fixture(&format!("boards/{name}.html"))?);
        let total = row.total.iter().any(|total| page.select(total).exists());
        let none = row.none.iter().any(|none| page.select(none).exists());
        assert_ne!(total, row.none.is_some(), "{name} says no total");
        assert!(!none, "{name} says that it has no job");
        let mut listing = Listing::default();
        row.add(&mut listing, cards(row, &page), Some(country), NOW);
        let read = (listing.postings.len(), listing.rejected.len());
        assert_eq!(read, jobs, "{name}");
        let job = listing.postings.first().ok_or(name)?;
        let days = job
            .posted_at
            .map(|at| ((NOW - at) / (24 * HOUR)).to_string());
        let read = [
            &*job.title,
            &job.company,
            &job.location_text,
            &job.salary_text,
            &days.unwrap_or_default(),
            job.url.as_deref().unwrap_or_default(),
        ];
        assert_eq!(read, first, "{name}");
        names.retain(|other| other != name);
    }
    assert_eq!(names, [""; 0], "a row with no recorded page");
    Ok(())
}

#[test]
fn r5_39_no_country_that_a_row_serves_is_named_as_one_where_the_app_cant_read_the_board() -> Checked
{
    let JobBoards { planned, rows } = shipped()?;
    for row in &rows {
        let countries = planned.get(&row.name).into_iter();
        let is_named = |country: &String| countries.clone().any(|named| serves(named, country));
        let named: Vec<_> = row
            .countries
            .iter()
            .filter(|country| is_named(country))
            .collect();
        assert_eq!(named, [""; 0], "{}", row.name);
    }
    Ok(())
}

#[test]
fn a_board_without_a_country_serves_every_country() -> Checked {
    let xing = row("xing")?;
    assert!(xing.serves("CH"));
    assert!(!xing.serves("GB"));
    let mut everywhere = xing.clone();
    everywhere.countries.clear();
    assert!(everywhere.serves("GB"));
    Ok(())
}

#[test]
fn r12_4_a_board_by_the_hour_walls_the_app_off_with_every_page_but_its_results_and_its_jobs()
-> Checked {
    let mut indeed = row("indeed")?.clone();
    let site = Url::parse(&indeed.url)?;
    let is_wall = |board: &JobBoard, path: &str| {
        let shown = site.join(path)?;
        Ok::<_, url::ParseError>(board.is_wall(shown.as_str()))
    };
    let walls = ["/", "/login?next=/jobs", "/jobs/login", "/job", "/Jobs"];
    for path in walls {
        assert!(!is_wall(&indeed, path)?, "{path} on a board with no pace");
    }
    indeed.pages_an_hour = Some(2);
    for path in walls {
        assert!(is_wall(&indeed, path)?, "{path}");
    }
    for path in ["/jobs?q=Pilot", "/jobs/", "/jobs#login", "/viewjob?jk=7"] {
        assert!(!is_wall(&indeed, path)?, "{path}");
    }
    assert!(!indeed.is_wall("about:blank"));
    Ok(())
}

#[test]
fn r12_4_the_candidate_applies_by_hand_on_every_site_of_the_board_that_says_so() -> Checked {
    let mut reed = row("reed")?.clone();
    let own = "https://www.reed.co.uk/jobs/pilot/7";
    assert!(!reed.applies_by_hand(own), "its form is open to all");
    reed.apply = ApplyAt::ByHand;
    for link in [
        own,
        "https://reed.co.uk/jobs/7",
        "http://de.reed.co.uk/7?a=b",
    ] {
        assert!(reed.applies_by_hand(link), "{link}");
    }
    for link in [
        "https://notreed.co.uk/jobs/7",
        "https://www.reed.co.uk.example/jobs/7",
        "https://jobs.example/?from=www.reed.co.uk",
        "https://reed.co/jobs/7",
        "mailto:jobs@reed.co.uk",
        "no link",
        "",
    ] {
        assert!(!reed.applies_by_hand(link), "{link}");
    }
    Ok(())
}

#[test]
fn a_search_goes_to_the_address_of_its_page_by_the_boards_own_place_names() -> Checked {
    let agency = row("arbeitsagentur")?;
    assert_eq!(agency.place("Bavaria"), "Bayern (Bundesland)");
    assert_eq!(agency.place("Leipzig"), "Leipzig");
    assert_eq!(row("reed")?.place("Scotland"), "");
    assert_eq!(row("indeed")?.place("State of Berlin"), "Berlin");
    assert_eq!(row("indeed")?.place("Mazovia"), "mazowieckie");
    assert_eq!(row("indeed")?.place("İzmir Province"), "İzmir");
    assert_eq!(row("indeed")?.place("Munich"), "Munich");
    let third = agency.results("C++ & Rust", &agency.place("Munich"), 3);
    let asked =
        "?angebotsart=1&was=C%2B%2B+%26+Rust&wo=M%C3%BCnchen&umkreis=25&sort=veroeffdatum&page=3";
    assert_eq!(third, format!("{}/suche{asked}", agency.url));
    let everywhere = "?angebotsart=1&was=Pilot&wo=Deutschland&umkreis=25&sort=veroeffdatum&page=1";
    let search = format!("{}/suche{everywhere}", agency.url);
    assert_eq!(agency.results("Pilot", "", 1), search);
    let glassdoor = row("glassdoor")?;
    let second = glassdoor.results("Bürokraft Pune", &glassdoor.place("Pune"), 2);
    let asked = "B%C3%BCrokraft%20Pune-jobs-SRCH_IC2856202_KO0,14_IP2.htm?fromAge=7";
    assert_eq!(second, format!("https://www.glassdoor.co.in/Job/{asked}"));
    Ok(())
}

#[test]
fn a_board_with_a_site_for_each_country_searches_the_one_of_the_wanted_country() -> Checked {
    let rows = shipped()?.rows;
    for (country, site) in sites_of_indeed()? {
        let mut sites = rows.iter().filter(|row| row.name == "indeed");
        let row = sites.find(|row| row.serves(&country)).ok_or(&*country)?;
        assert_eq!(row.url, format!("{site}/jobs"));
        assert_eq!(row.countries, [&*country]);
        let search = format!("{site}/jobs?q=Pilot&l=&fromage=7");
        assert_eq!(row.results("Pilot", "", 1), search);
        let job = row.by_id.as_ref().ok_or(&*country)?;
        assert_eq!(job.address, format!("{site}/viewjob?jk={{id}}"));
    }
    Ok(())
}

#[test]
fn glassdoor_gets_the_number_of_each_place_and_of_a_whole_country() -> Checked {
    let rows = shipped()?.rows;
    let sites = [("IN", "co.in", "_IN115"), ("US", "com", "_IN1")];
    for (country, site, whole) in sites {
        let mut sites = rows.iter().filter(|row| row.name == "glassdoor");
        let row = sites.find(|row| row.serves(country)).ok_or(country)?;
        let site = format!("https://www.glassdoor.{site}");
        assert_eq!(row.url, format!("{site}/Job"));
        let job = row.by_id.as_ref().ok_or(country)?;
        assert_eq!(job.address, format!("{site}/job-listing/-JV.htm?jl={{id}}"));
        let search = |number| format!("{site}/Job/Pilot-jobs-SRCH{number}_KO0,5_IP1.htm?fromAge=7");
        assert_eq!(row.results("Pilot", "", 1), search(whole));
        let boston = row.place("Boston, Massachusetts");
        assert_eq!(row.results("Pilot", &boston, 1), search("_IC1154532"));
    }
    let glassdoor = row("glassdoor")?;
    assert_eq!(glassdoor.seconds_a_job, Some(7), "or it refuses the app");
    assert_eq!(glassdoor.place("New York, New York"), "_IC1132348");
    assert_eq!(glassdoor.place("New York"), "_IS428");
    assert_eq!(glassdoor.place("Cupertino, California"), "_IS2280");
    assert_eq!(glassdoor.place("Ponce, Puerto Rico"), "");
    assert_eq!(
        row("indeed")?.place("Ponce, Puerto Rico"),
        "Ponce, Puerto Rico"
    );
    Ok(())
}

/// Glassdoor ends its mark with the job's id, or writes `:` and a second number behind it.
#[test]
fn a_text_of_glassdoor_belongs_to_the_job_with_the_whole_id_in_its_mark() -> Checked {
    let text = &row("glassdoor")?.text;
    for (page, id, start) in [
        ("glassdoor", "1010362731432", "101036273143"),
        ("glassdoor-structure", "1010366068122", "101036606812"),
    ] {
        let page = Document::from(fixture(&format!("boards/{page}.html"))?);
        let texts = |id: &str| page.select(&text.replace("{id}", id)).length();
        assert_eq!((texts(id), texts(start)), (1, 0), "{id}");
    }
    Ok(())
}

#[test]
fn a_board_finds_an_indian_city_without_the_long_sign_on_its_vowels() -> Checked {
    for name in ["naukri", "foundit", "instahyre", "indeed"] {
        assert_eq!(row(name)?.place("Ghāziābād"), "Ghaziabad", "{name}");
    }
    assert_eq!(row("instahyre")?.place("Mangalūru"), "Mangalore");
    assert_eq!(row("xing")?.place("Zürich"), "Zürich");
    let glassdoor = row("glassdoor")?;
    assert_eq!(glassdoor.place("Thāne"), "_IC2933225");
    assert_eq!(glassdoor.place("Mysuru"), "", "all of India");
    Ok(())
}

#[test]
fn only_a_board_with_the_page_in_its_address_has_a_second_page() -> Checked {
    let mut paged = Vec::new();
    for row in &shipped()?.rows {
        paged.push((row.name.clone(), row.is_paged()));
    }
    let single: Vec<_> = paged.iter().filter(|(_, is_paged)| !is_paged).collect();
    let names: Vec<_> = single.iter().map(|(name, _)| &**name).collect();
    let indeed = vec!["indeed"; sites_of_indeed()?.len()];
    assert_eq!(names, [&["foundit"], &indeed[..], &["instahyre"]].concat());
    Ok(())
}

#[test]
fn a_card_gives_its_job_as_every_other_source_does() -> Checked {
    let mut listing = Listing::default();
    let facts = [
        "£700 - £750 per day",
        "London",
        "Contract, full-time",
        "Hybrid",
    ];
    let cards = vec![card("London (8 km)", &facts, "Yesterday by Acme")];
    row("reed")?.add(&mut listing, cards, Some("United Kingdom"), NOW);
    let [job] = &listing.postings[..] else {
        return Err(format!("{listing:?}").into());
    };
    assert_eq!(job.title, "Pilot");
    assert_eq!(job.company, "Acme");
    assert_eq!(job.location_text, "London, United Kingdom");
    assert_eq!(job.workplace, Workplace::Hybrid);
    assert_eq!(job.job_types, [JobType::Contract]);
    assert_eq!(job.salary_text, "£700 - £750 per day");
    let pay = job.salary.as_ref().ok_or("no pay")?;
    assert_eq!(pay.currency.as_deref(), Some("GBP"));
    assert_eq!(job.source, "reed");
    assert_eq!(
        job.board_url.as_deref(),
        Some("https://www.reed.co.uk/jobs")
    );
    assert_eq!(job.posted_text, "Yesterday by Acme");
    Ok(())
}

#[test]
fn a_heading_that_holds_the_company_and_the_title_gives_both() -> Checked {
    let headed = |heading: &str| Card {
        title: heading.into(),
        company: heading.into(),
        ..card("Bangalore, Noida", &[], "")
    };
    let both = job(
        "instahyre",
        headed("Nykaa - Staff Engineer - Search"),
        "India",
    )?;
    assert_eq!(
        (&*both.company, &*both.title),
        ("Nykaa", "Staff Engineer - Search")
    );
    let one = job("instahyre", headed("Pilot"), "India")?;
    assert_eq!(one.title, "Pilot");
    let dash = Card {
        title: "Pilot - Boeing 737".into(),
        ..card("Pune", &[], "")
    };
    let whole = job("naukri", dash, "India")?;
    assert_eq!(
        (&*whole.company, &*whole.title),
        ("Acme", "Pilot - Boeing 737")
    );
    Ok(())
}

#[test]
fn a_card_that_names_the_country_does_not_get_it_twice() -> Checked {
    for (place, text) in [
        ("Bengaluru, India", "Bengaluru, India"),
        ("India", "India"),
        ("Pune", "Pune, India"),
        ("Indianapolis", "Indianapolis, India"),
    ] {
        let read = job("foundit", card(place, &[], ""), "India")?;
        assert_eq!(read.location_text, text);
    }
    Ok(())
}

#[test]
fn a_card_says_its_pay_in_rupees() -> Checked {
    for (pay, min, max) in [
        ("INR 2.5 - 5.5 LPA", 250_000, 550_000),
        ("3.5-3.75 Lacs PA", 350_000, 375_000),
        ("₹14L - ₹17L (Employer provided)", 1_400_000, 1_700_000),
        ("₹8,09,900 - ₹9,83,450 a year", 809_900, 983_450),
        ("₹20,000 - ₹25,000 a month", 240_000, 300_000),
    ] {
        let read = job("foundit", card("Pune", &["3-5 Yrs", pay], ""), "India")?;
        let salary = read.salary.as_ref().ok_or(pay)?;
        assert_eq!((salary.min, salary.max), (Some(min), Some(max)), "{pay}");
        assert_eq!(salary.currency.as_deref(), Some("INR"));
        assert_eq!(read.salary_text, pay);
    }
    Ok(())
}

#[test]
fn a_card_says_hours_and_places_in_german_too() -> Checked {
    let mut listing = Listing::default();
    let cards = vec![
        card(
            "Berlin\u{a0}+ 2 weitere",
            &["Vollzeit", "Befristet für 24 Monate"],
            "",
        ),
        Card {
            link: "https://www.reed.co.uk/jobs/pilot/8".into(),
            ..card("", &["Teilzeit"], "")
        },
    ];
    row("xing")?.add(&mut listing, cards, None, NOW);
    let read: Vec<_> = listing
        .postings
        .iter()
        .map(|job| (&*job.location_text, &job.job_types[..]))
        .collect();
    assert_eq!(
        read,
        [
            ("Berlin", &[JobType::FullTime][..]),
            ("", &[JobType::PartTime])
        ]
    );
    assert_eq!(listing.postings[0].salary_text, "", "24 months are no pay");
    Ok(())
}

#[test]
fn a_card_with_no_place_gets_no_country_and_a_job_is_listed_once() -> Checked {
    let mut listing = Listing::default();
    let cards = vec![card("", &[], ""), card("London", &[], "")];
    row("reed")?.add(&mut listing, cards, Some("United Kingdom"), NOW);
    let places: Vec<_> = listing
        .postings
        .iter()
        .map(|job| &*job.location_text)
        .collect();
    assert_eq!(places, [""]);
    Ok(())
}

#[test]
fn an_advert_with_no_link_into_the_board_is_a_job_that_the_app_cant_read() -> Checked {
    let mut listing = Listing::default();
    let advert = Card {
        link: String::new(),
        ..card("London", &[], "")
    };
    row("reed")?.add(&mut listing, vec![advert], None, NOW);
    assert_eq!(listing.postings, []);
    let named: Vec<_> = listing.rejected.iter().map(|job| &*job.job).collect();
    assert_eq!(named, ["Pilot"]);
    assert!(
        listing
            .none_readable("https://www.reed.co.uk/jobs")
            .is_some()
    );
    Ok(())
}

#[test]
fn the_age_on_a_card_becomes_its_date() -> Checked {
    let day = 24 * HOUR;
    for (posted, at) in [
        ("2026-12-30T21:17:43Z", Some(1_798_665_463_000)),
        ("Veröffentlichungsdatum: 28.12.2026", Some(TODAY - 3 * day)),
        ("Just now", Some(TODAY)),
        ("Today by Acme", Some(TODAY)),
        ("Yesterday by Acme", Some(TODAY - day)),
        ("45 minutes ago by Acme", Some(NOW - 45 * 60_000)),
        ("1 hour ago", Some(NOW - HOUR)),
        ("6 days ago", Some(NOW - 6 * day)),
        ("1 week ago by Acme", Some(NOW - 7 * day)),
        ("2 months ago", Some(NOW - 60 * day)),
        ("Posted 10 hours ago", Some(NOW - 10 * HOUR)),
        ("a day ago", Some(NOW - day)),
        ("Posted a month ago", Some(NOW - 30 * day)),
        ("an hour ago", Some(NOW - HOUR)),
        ("3+ weeks ago", Some(NOW - 21 * day)),
        ("24h", Some(NOW - day)),
        ("9d", Some(NOW - 9 * day)),
        ("30d+", Some(NOW - 30 * day)),
        ("23 December by Acme", Some(TODAY - 8 * day)),
        ("1 March by Acme", Some(TODAY - 305 * day)),
        ("31 December by Acme", Some(TODAY)),
        ("", None),
        ("Promoted by Acme", None),
        ("31.02.2026", None),
        ("3 moons ago", None),
        ("3rd", None),
        ("d", None),
    ] {
        assert_eq!(posted_at(posted)?, at, "{posted}");
    }
    Ok(())
}

#[test]
fn a_day_later_in_the_year_was_last_year() -> Checked {
    let mut listing = Listing::default();
    let new_year = NOW + 48 * HOUR;
    let cards = vec![card("", &[], "23 December by Acme")];
    row("reed")?.add(&mut listing, cards, None, new_year);
    let job = listing.postings.first().ok_or("no job")?;
    assert_eq!(job.posted_at, Some(TODAY - 8 * 24 * HOUR));
    Ok(())
}
