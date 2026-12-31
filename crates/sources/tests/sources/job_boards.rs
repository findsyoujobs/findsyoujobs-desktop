//! The job boards that the app reads in Chrome: their rows, their addresses, and what a card says.

use findsyoujobs_sources::board::{Listing, lists_newest};
use findsyoujobs_sources::job_boards::{ApplyAt, Card, JobBoard, shipped};
use findsyoujobs_sources::posting::{JobType, Workplace};

use crate::Checked;

/// 2026-12-31 at 09:00 UTC.
const NOW: i64 = 1_798_707_600_000;
const HOUR: i64 = 3_600_000;
/// Midnight of that day.
const TODAY: i64 = NOW - 9 * HOUR;

fn row(name: &str) -> Result<&'static JobBoard, Box<dyn std::error::Error>> {
    let rows: &'static [JobBoard] = shipped()?.leak();
    let row = rows.iter().find(|row| row.name == name);
    Ok(row.ok_or(format!("no row {name}"))?)
}

fn card(place: &str, facts: &[&str], posted: &str) -> Card {
    Card {
        link: "https://www.reed.co.uk/jobs/pilot/7".into(),
        title: "Pilot".into(),
        company: "Acme".into(),
        place: place.into(),
        facts: facts.iter().map(ToString::to_string).collect(),
        posted: posted.into(),
    }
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
    let rows = shipped()?;
    let read: Vec<_> = rows
        .iter()
        .map(|row| {
            let countries: Vec<&str> = row.countries.iter().map(String::as_str).collect();
            (&*row.name, countries, row.needs_sign_in, row.apply)
        })
        .collect();
    assert_eq!(
        read,
        [
            ("arbeitsagentur", vec!["DE"], false, ApplyAt::ContactDetails),
            ("xing", vec!["AT", "CH", "DE"], false, ApplyAt::Employer),
            ("reed", vec!["GB"], false, ApplyAt::BoardSignIn),
        ]
    );
    for row in &rows {
        assert!(lists_newest(&row.name), "{}", row.name);
    }
    assert!(!lists_newest("greenhouse"));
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
fn a_search_goes_to_the_address_of_its_page_by_the_boards_own_place_names() -> Checked {
    let agency = row("arbeitsagentur")?;
    assert_eq!(agency.place("Bavaria"), "Bayern (Bundesland)");
    assert_eq!(agency.place("Leipzig"), "Leipzig");
    assert_eq!(row("reed")?.place("Scotland"), "");
    let third = agency.results("C++ & Rust", agency.place("Munich"), 3);
    let asked =
        "?angebotsart=1&was=C%2B%2B+%26+Rust&wo=M%C3%BCnchen&umkreis=25&sort=veroeffdatum&page=3";
    assert_eq!(third, format!("{}/suche{asked}", agency.url));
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
        ("23 December by Acme", Some(TODAY - 8 * day)),
        ("1 March by Acme", Some(TODAY - 305 * day)),
        ("31 December by Acme", Some(TODAY)),
        ("", None),
        ("Promoted by Acme", None),
        ("31.02.2026", None),
        ("3 moons ago", None),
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
