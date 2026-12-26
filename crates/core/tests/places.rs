mod common;

use std::error::Error;

use common::{Started, start};
use findsyoujobs_core::dispatch::ACTIONS;
use findsyoujobs_core::places::{Index, PlaceKind, WantedPlace, index};
use findsyoujobs_sources::posting::{Posting, Workplace};
use serde_json::{Value, json};

type Outcome = Result<(), Box<dyn Error>>;

async fn suggested(app: &Started, text: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let found = app
        .dispatch("places.suggest", json!({ "text": text }))
        .await?;
    let labels = found["places"].as_array().into_iter().flatten();
    Ok(labels
        .filter_map(|place| place["label"].as_str())
        .map(str::to_owned)
        .collect())
}

/// The first place the picker offers for `text`, or `text` as the user typed it.
fn wanted(index: &Index, text: &str) -> WantedPlace {
    let first = index.suggest(text, None).into_iter().next();
    first.unwrap_or_else(|| WantedPlace {
        geonames_id: None,
        label: text.to_owned(),
        kind: PlaceKind::Typed,
    })
}

/// Whether a candidate who wants work in `asked`, names with "; " between them, sees a job in `place`.
fn shows(index: &Index, asked: &str, place: &str, workplace: Workplace) -> bool {
    let asked: Vec<WantedPlace> = asked.split("; ").map(|text| wanted(index, text)).collect();
    let posting = Posting {
        location_text: place.to_owned(),
        workplace,
        ..Posting::default()
    };
    !index.is_elsewhere(&asked, &posting)
}

/// The rows of a table whose answer is wrong.
fn wrong(index: &Index, rows: &[(&str, &str, bool)], workplace: Workplace) -> Vec<String> {
    let answers = rows
        .iter()
        .filter(|(asked, place, is_shown)| shows(index, asked, place, workplace) != *is_shown);
    answers
        .map(|(asked, place, is_shown)| format!("{place:?} for {asked}: shown is {}", !is_shown))
        .collect()
}

#[tokio::test]
async fn r4_12_a_place_is_found_by_its_name_its_other_name_and_what_is_around_it() -> Outcome {
    let app = start(ACTIONS)?;
    for (typed, first) in [
        ("bangalore", "Bengaluru, Karnataka, India"),
        ("bengaluru", "Bengaluru, Karnataka, India"),
        ("BENGAL", "Bengaluru, Karnataka, India"),
        ("gurgaon", "Gurugram, Haryana, India"),
        ("sao paulo", "São Paulo, Brazil"),
        ("london", "London, England, United Kingdom"),
        ("london ontario", "London, Ontario, Canada"),
        ("London, Ontario, Canada", "London, Ontario, Canada"),
        ("san jose, ca", "San Jose, California, United States"),
        ("nyc", "New York City, New York, United States"),
        ("bay area", "Bay Area"),
        ("delhi ncr", "Delhi NCR"),
        ("emea", "EMEA"),
        ("uk", "United Kingdom"),
        ("germ", "Germany"),
        ("rem", "Remote"),
        ("Deutschland", "Germany"),
        ("nederland", "The Netherlands"),
        ("netherl", "The Netherlands"),
        ("भारत", "India"),
        ("Герм", "Germany"),
        ("日本", "Japan"),
        ("ألمانيا", "Germany"),
    ] {
        let labels = suggested(&app, typed).await?;
        assert_eq!(
            labels.first().map(String::as_str),
            Some(first),
            "{labels:?}"
        );
        assert!(labels.len() <= 8, "{labels:?}");
    }
    for typed in ["", " ", "b", "Narnia", "🦄🦄", "<script>"] {
        assert_eq!(
            suggested(&app, typed).await?,
            Vec::<String>::new(),
            "{typed}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r4_20_san_jose_lists_both_and_the_users_country_comes_first() -> Outcome {
    let app = start(ACTIONS)?;
    let california = "San Jose, California, United States".to_owned();
    let costa_rica = "San José, Costa Rica".to_owned();
    let labels = suggested(&app, "san jose").await?;
    assert!(
        labels.contains(&california) && labels.contains(&costa_rica),
        "{labels:?}"
    );
    for (country, first) in [("CR", costa_rica), ("US", california)] {
        app.dispatch("settings.update", json!({ "country": country }))
            .await?;
        assert_eq!(suggested(&app, "san jose").await?.first(), Some(&first));
    }
    Ok(())
}

#[tokio::test]
async fn r4_13_a_metro_holds_the_cities_of_its_counties_and_no_other() -> Outcome {
    let rows = [
        ("bay area", "Milpitas", true),
        ("bay area", "San Francisco", true),
        ("bay area", "Palo Alto, CA", true),
        ("bay area", "Tracy, CA", false),
        ("bay area", "Santa Cruz, CA", false),
        ("bay area", "Pune", false),
        ("delhi ncr", "Gurgaon", true),
        ("delhi ncr", "Noida", true),
        ("delhi ncr", "New Delhi", true),
        ("delhi ncr", "Ghaziabad", true),
        ("delhi ncr", "Lucknow", false),
        ("delhi ncr", "Bengaluru, Karnataka, India", false),
        ("india", "Delhi NCR", true),
        ("germany", "Delhi NCR", false),
        ("san francisco", "SF Bay Area", true),
    ];
    let index = index().await?;
    assert_eq!(wrong(index, &rows, Workplace::Unknown), [""; 0]);
    Ok(())
}

#[tokio::test]
async fn r5_10_a_job_in_a_wanted_place_shows() -> Outcome {
    let rows = [
        ("bengaluru", "Bengaluru, Karnataka, India", true),
        ("bangalore", "Bengaluru", true),
        ("bengaluru", "Bangalore", true),
        ("bengaluru", "Bangalore, KA, India", true),
        ("bengaluru", "Bangalore, IND", true),
        ("bengaluru", "Bangalore, In", true),
        ("bengaluru", "IN-KA-Bangalore", true),
        ("bengaluru", "IN-Karnataka-Bangalore", true),
        ("bengaluru", "IN - Bangalore, India", true),
        ("bengaluru", "IN-Bangalore-MSO", true),
        ("bengaluru", "India - Bengaluru", true),
        ("bengaluru", "India, Bengaluru (Hybrid)", true),
        ("bengaluru", "India (Bengaluru)", true),
        ("bengaluru", "Bengaluru, KA, India, //KA, India", true),
        ("bengaluru", "Hosur Road Bangalore", true),
        ("bengaluru", "Bangalore Office", true),
        ("bengaluru", "Chennai/Bangalore", true),
        ("bengaluru", "Pune or Bangalore, India", true),
        ("bengaluru", "London, Montreal & Bangalore", true),
        ("bengaluru", "Hyderabad; Bangalore", true),
        ("bengaluru", "Karnataka", true),
        ("bengaluru", "India", true),
        ("bengaluru", "India (Remote)", true),
        ("bengaluru", "Bangalore; India; Chennai, India", true),
        ("bengaluru", "Remote (US, Canada, EU, India)", true),
        ("bengaluru", "Remote - APAC", true),
        ("bengaluru", "Home based - Worldwide", true),
        ("karnataka", "Bangalore, IND", true),
        ("india", "IN-Pune", true),
        ("india", "Gurgaon, HR, India", true),
        ("bengaluru", "USCA", false),
        ("united states", "USCA", true),
        ("united states", "US-CA-Menlo Park", true),
        ("united states", "Washington D.C.", true),
        ("united states", "IL Chicago", true),
        ("united states", "Melbourne, FL", true),
        ("united states", "US-Remote", true),
        (
            "california",
            "Mountain View CA USA; San Francisco CA USA",
            true,
        ),
        ("california", "US-CA-Remote", true),
        ("germany", "DE-Berlin-Trion Building", true),
        ("germany", "München, BY, Germany", true),
        ("indiana", "Columbus, IN", true),
        ("indiana", "Fort Wayne, IN, United States", true),
        ("ontario", "Toronto, ON Hub", true),
        ("oregon", "Portland, OR", true),
        (
            "austin",
            "Austin, TX | Remote-Friendly, United States; Boston, MA",
            true,
        ),
        (
            "austin",
            "US-Remote, US-Chicago, US-New York, US-San Francisco",
            true,
        ),
        (
            "austin",
            "San Francisco, CA \u{2022} New York, NY \u{2022} United States",
            true,
        ),
        ("austin", "Austin OR Chicago OR Miami", true),
        ("united kingdom", "GB-London", true),
        (
            "bosnia and herzegovina",
            "Bosnia and Herzegovina (Remote)",
            true,
        ),
        ("netherlands", "Houten The Netherlands", true),
        ("new hampshire", "Lebanon, NH", true),
        ("virginia", "Woodbridge, VA 22191", true),
        ("indiana", "Newburgh, IN", true),
        ("guadalajara", "Mexico", true),
        ("buffalo", "Remote, New York", true),
        ("new york state", "New York", true),
    ];
    let index = index().await?;
    assert_eq!(wrong(index, &rows, Workplace::Unknown), [""; 0]);
    Ok(())
}

#[tokio::test]
async fn r5_10_a_job_that_names_no_place_the_app_knows_shows() -> Outcome {
    let rows = [
        ("bengaluru", "", true),
        ("bengaluru", " ; ", true),
        ("bengaluru", "Remote", true),
        ("bengaluru", "Hybrid", true),
        ("bengaluru", "In-Office", true),
        ("bengaluru", "Hybrid; In-Office", true),
        ("bengaluru", "Distributed", true),
        ("bengaluru", "Multiple Locations", true),
        ("bengaluru", "Anywhere (subject to approval)", true),
        ("bengaluru", "N/A", true),
        ("bengaluru", "Embassy Tech Village", true),
        ("bengaluru", "Bulim Square", true),
    ];
    let index = index().await?;
    assert_eq!(wrong(index, &rows, Workplace::Unknown), [""; 0]);
    Ok(())
}

#[tokio::test]
async fn r5_10_a_job_in_another_place_is_hidden() -> Outcome {
    let rows = [
        ("bengaluru", "Amsterdam", false),
        ("bengaluru", "Hybrid, Sydney NSW", false),
        ("bengaluru", "AU-Sydney", false),
        ("bengaluru", "Sydney Or Melbourne", false),
        ("bengaluru", "AirTrunk HQ - North Sydney", false),
        ("bengaluru", "San Francisco-HQ", false),
        ("bengaluru", "US-CA-Menlo Park; US-WA-Bellevue", false),
        ("bengaluru", "GB-London", false),
        ("bengaluru", "JP-Tokyo", false),
        ("bengaluru", "Tokyo Japan", false),
        ("bengaluru", "UAE Abu Dhabi", false),
        ("bengaluru", "Remote - EMEA", false),
        ("bengaluru", "AMER - Remote", false),
        ("bengaluru", "Remote - Islamabad & Lahore", false),
        ("bengaluru", "United Kingdom Offsite (ZUK99)", false),
        ("bengaluru", "-REMOTE, USA-", false),
        ("bengaluru", "Office Location or Remote - USA", false),
        ("bengaluru", "Pennsylvania- Remote", false),
        ("bengaluru", "DE-Germany-Remote", false),
        ("bengaluru", "Greater Chicago Area, More...", false),
        ("bengaluru", "PL-Warsaw-Lixa C", false),
        ("bengaluru", "Bangkok based", false),
        ("bengaluru", "Remote US East", false),
        ("bengaluru", "India - Pune", false),
        ("bengaluru", "India, Hyderabad", false),
        ("bengaluru", "India | Pune", false),
        ("bengaluru", "Hyderabad, //TS, India", false),
        ("bengaluru", "Chennai, TN, India", false),
        ("bengaluru", "IN-HR-Gurugram-418-419", false),
        ("bengaluru", "US | Illinois | Chicago", false),
        (
            "bengaluru",
            "Tel Aviv-Yafo, Tel Aviv District, Israel",
            false,
        ),
        ("united states", "Warsaw", false),
        ("united states", "Melbourne", false),
        ("united states", "Warsaw, Poland", false),
        ("united states", "Melbourne, Victoria, Australia", false),
        ("united states", "Bengaluru, IN", false),
        ("united states", "Chennai, TN, India", false),
        ("united states", "Toronto, ON", false),
        ("tennessee", "Chennai, TN, India", false),
        ("oregon", "Boston, MA or Remote", false),
        ("croatia", "Gurgaon, HR, India", false),
        ("belarus", "München, BY, Germany", false),
        ("california", "Toronto, ON, CA", false),
        ("canada", "San Francisco, CA", false),
        (
            "germany",
            "Paris; Seine-et-Marne; Val-de-Marne; Loir-et-Cher",
            false,
        ),
        ("germany", "Wilmington, DE", false),
        ("pune", "Delhi, DELHI, India", false),
        ("bengaluru", "U.S. Remote", false),
        ("bengaluru", "Newburgh, IN", false),
        ("belarus", "Bischofswiesen, BY, Germany", false),
        (
            "denmark",
            "3627 Denmark Dr Ste 200, Council Bluffs, Iowa",
            false,
        ),
        ("missouri", "Yongin, Korea, republic of", false),
        ("cameroon", "South Jakarta, DKI Jakarta, Indonesia", false),
        ("buffalo", "New York", false),
    ];
    let index = index().await?;
    assert_eq!(wrong(index, &rows, Workplace::Unknown), [""; 0]);
    Ok(())
}

#[tokio::test]
async fn r5_37_a_text_that_names_several_places_shows_for_each_of_them_and_for_no_other() -> Outcome
{
    let several: &[(&str, &[&str], &[&str])] = &[
        (
            "US / Canada",
            &["united states", "austin", "toronto"],
            &["london", "mexico"],
        ),
        ("US, Canada", &["united states", "toronto"], &["pune"]),
        ("US/Canada", &["san francisco", "canada"], &["germany"]),
        ("US & Canada", &["san francisco", "canada"], &["germany"]),
        ("USA, Canada", &["new york state", "toronto"], &["london"]),
        (
            "Remote (US, Canada)",
            &["san francisco", "toronto"],
            &["london"],
        ),
        (
            "Remote - US, UK, Germany",
            &["austin", "london", "berlin"],
            &["canada", "pune"],
        ),
        (
            "US, Canada, Mexico",
            &["austin", "toronto", "guadalajara"],
            &["london"],
        ),
        (
            "UK, Ireland",
            &["london", "dublin"],
            &["paris", "united states"],
        ),
        ("UK / Germany", &["london", "berlin"], &["paris"]),
        ("UK & Ireland", &["london", "dublin"], &["paris"]),
        (
            "Remote - UK, Spain, Ireland",
            &["london", "madrid", "dublin"],
            &["germany"],
        ),
        (
            "UAE, Saudi Arabia",
            &["dubai", "riyadh"],
            &["pune", "united states"],
        ),
        ("UAE, India", &["dubai", "pune"], &["london"]),
        ("IN, Germany", &["pune", "berlin"], &["london"]),
        (
            "US, IN, Singapore",
            &["austin", "pune", "singapore"],
            &["london", "berlin"],
        ),
        (
            "DE, Austria",
            &["germany", "vienna"],
            &["delaware", "france"],
        ),
        ("FR, Germany", &["france", "berlin"], &["london"]),
        (
            "Remote (EMEA, NAMER, EU)",
            &["united states", "london", "paris"],
            &["pune", "tokyo"],
        ),
        (
            "SEA, San Francisco",
            &["san francisco", "seattle"],
            &["london", "austin"],
        ),
        ("Toronto, Canada, US", &["toronto", "austin"], &["london"]),
        ("US, Toronto, Canada", &["toronto", "austin"], &["london"]),
        (
            "London, UK / Dublin, Ireland",
            &["london", "dublin"],
            &["paris"],
        ),
        (
            "Berlin, DE / Vienna, Austria",
            &["berlin", "vienna"],
            &["munich", "delaware"],
        ),
        (
            "New York Metro, London",
            &["new york city", "london"],
            &["austin"],
        ),
        (
            "US East, Canada",
            &["new york city", "toronto"],
            &["london"],
        ),
        ("Remote-US, Canada", &["austin", "toronto"], &["london"]),
        (
            "US, Germany, Berlin",
            &["austin", "berlin"],
            &["munich", "london"],
        ),
        (
            "Pune, India / US",
            &["pune", "austin"],
            &["mumbai", "london"],
        ),
        (
            "New York, NY, US, Canada",
            &["new york city", "toronto"],
            &["austin", "london"],
        ),
        ("PUNE OR DELHI", &["pune", "delhi"], &["bengaluru"]),
        ("PUNE OR DELHI, India", &["pune", "delhi"], &["bengaluru"]),
        ("US | Canada", &["austin", "toronto"], &["london"]),
        ("US and Canada", &["austin", "toronto"], &["london"]),
        ("US AND CANADA", &["austin", "toronto"], &["london"]),
        ("US-Canada", &["austin", "toronto"], &["london"]),
        (
            "US-Canada, Mexico",
            &["austin", "toronto", "guadalajara"],
            &["london"],
        ),
        (
            "US-Remote, Toronto, Canada",
            &["austin", "toronto"],
            &["london"],
        ),
        ("Remote in US, Canada", &["austin", "toronto"], &["london"]),
        (
            "Remote - US; Remote - Canada",
            &["austin", "toronto"],
            &["london"],
        ),
        (
            "Remote; Hybrid: US, Canada",
            &["austin", "toronto"],
            &["london"],
        ),
        ("U.S., Canada", &["austin", "toronto"], &["london"]),
        (
            "Canada, UK, US",
            &["austin", "toronto", "london"],
            &["paris"],
        ),
        ("EMEA, US", &["austin", "london"], &["pune"]),
        ("APAC, UK, US", &["austin", "london", "tokyo"], &["paris"]),
        (
            "NYC, SF, US",
            &["new york city", "san francisco"],
            &["austin", "london"],
        ),
        (
            "SF, NYC, Toronto",
            &["new york city", "san francisco", "toronto"],
            &["london"],
        ),
        (
            "NYC, London, UK",
            &["new york city", "london"],
            &["austin", "paris"],
        ),
        (
            "SF, CA, Toronto, ON",
            &["san francisco", "toronto"],
            &["austin", "london"],
        ),
        (
            "Paris, FR; Berlin, DE; Madrid, ES",
            &["paris", "berlin", "madrid"],
            &["london", "delaware"],
        ),
        (
            "Paris, FR, Berlin, DE, Madrid, ES",
            &["paris", "berlin", "madrid"],
            &["london", "delaware"],
        ),
        (
            "London, UK, Toronto, Canada",
            &["london", "toronto"],
            &["paris", "austin"],
        ),
        ("London, UK, US", &["london", "austin"], &["paris"]),
        (
            "London, UK, US, Canada",
            &["london", "austin", "toronto"],
            &["paris"],
        ),
        (
            "TX, CA, NY",
            &["austin", "san francisco", "buffalo"],
            &["chicago", "london"],
        ),
        (
            "CA, TX, Canada",
            &["austin", "san francisco", "toronto"],
            &["chicago", "london"],
        ),
        (
            "Pune, IN, Singapore, SG",
            &["pune", "singapore"],
            &["mumbai", "london"],
        ),
        (
            "Pune, Mumbai, Bangalore",
            &["pune", "mumbai", "bengaluru"],
            &["delhi", "london"],
        ),
        ("India, US", &["austin", "pune"], &["london"]),
        ("India / US / UK", &["austin", "pune", "london"], &["paris"]),
        (
            "SG, MY, ID",
            &["singapore", "kuala lumpur", "jakarta"],
            &["london", "austin"],
        ),
        (
            "DE, AT, CH",
            &["berlin", "vienna", "zurich"],
            &["london", "austin"],
        ),
        ("London / US", &["london", "austin"], &["paris"]),
        ("Toronto / US", &["toronto", "austin"], &["london"]),
        ("Georgia, US", &["atlanta"], &["austin", "london"]),
        (
            "Remote Eligible, US, Canada",
            &["austin", "toronto"],
            &["london"],
        ),
        (
            "INDIA OR TORONTO, CANADA",
            &["pune", "toronto"],
            &["london"],
        ),
        (
            "San Francisco, SEA",
            &["san francisco", "seattle"],
            &["london", "austin"],
        ),
        (
            "Denmark Drive, Canada",
            &["toronto"],
            &["denmark", "london"],
        ),
        ("CA - Canada", &["toronto"], &["san francisco", "austin"]),
        ("IL - Israel", &["tel aviv"], &["chicago"]),
        (
            "In-Office (Lisbon, Portugal; Austin, TX)",
            &["lisbon", "austin"],
            &["pune", "indiana"],
        ),
        (
            "In-Office (Singapore)",
            &["singapore"],
            &["pune", "indiana"],
        ),
        (
            "US-SF, US-Seattle, US-West-Remote",
            &["san francisco", "austin"],
            &["cameroon"],
        ),
        (
            "US-SF-HQ, US-NYC, US-CHI, US-SEA",
            &["new york city", "seattle"],
            &["singapore"],
        ),
        (
            "SF, NY, SEA, Remote-US",
            &["new york city", "seattle", "austin"],
            &["singapore"],
        ),
        ("CA, US", &["san francisco"], &["austin", "london"]),
    ];
    let index = index().await?;
    let mut missed = Vec::new();
    for (place, shown, hidden) in several {
        let shown = shown.iter().map(|asked| (*asked, *place, true));
        let hidden = hidden.iter().map(|asked| (*asked, *place, false));
        let rows: Vec<_> = shown.chain(hidden).collect();
        missed.extend(wrong(index, &rows, Workplace::Unknown));
    }
    assert_eq!(missed, [""; 0]);
    Ok(())
}

#[tokio::test]
async fn r5_37_remote_is_a_choice_of_its_own() -> Outcome {
    let index = index().await?;
    let remote = [
        ("bengaluru", "Remote, Pune", false),
        ("bengaluru", "Remote - India", true),
        ("bengaluru", "Remote", true),
        ("remote", "Remote", true),
        ("remote", "Remote - USA only", true),
        ("remote", "Pune, India", true),
        ("remote; bengaluru", "Remote, Pune", true),
        ("remote; bengaluru", "Remote - USA only", false),
        ("germany; remote", "Remote, EMEA", true),
        ("austin; remote", "Remote - US", true),
        ("austin; remote", "Remote, New York", true),
        ("austin; remote", "Remote, Toronto", false),
    ];
    assert_eq!(wrong(index, &remote, Workplace::Remote), [""; 0]);
    let at_an_office = [
        ("remote", "Pune, India", false),
        ("remote", "Hybrid", true),
        ("remote", "", true),
        ("remote; bengaluru", "Pune, India", false),
        ("remote; bengaluru", "Bangalore", true),
    ];
    for workplace in [Workplace::Hybrid, Workplace::Onsite, Workplace::Unknown] {
        assert_eq!(wrong(index, &at_an_office, workplace), [""; 0]);
    }
    Ok(())
}

#[tokio::test]
async fn r4_12_a_typed_place_is_matched_by_its_words() -> Outcome {
    let rows = [
        (
            "Embassy Tech Village",
            "embassy tech village, Block 4",
            true,
        ),
        ("Embassy Tech Village", "Embassy Tech Village; London", true),
        ("Embassy Tech Village", "Pune", false),
        ("Embassy Tech Village", "Embassy of Narnia", true),
        ("Embassy Tech Village; pune", "Pune, India", true),
    ];
    let index = index().await?;
    assert_eq!(wrong(index, &rows, Workplace::Unknown), [""; 0]);
    let any_place = Posting {
        location_text: "London".to_owned(),
        ..Posting::default()
    };
    assert!(!index.is_elsewhere(&[], &any_place));
    Ok(())
}

#[tokio::test]
async fn r4_20_every_country_is_listed_1_time_with_its_currency() -> Outcome {
    let app = start(ACTIONS)?;
    let listed = app.dispatch("countries.list", json!({})).await?;
    let rows = include_str!("../data/countries.tsv").lines().count();
    let countries = listed["countries"].as_array().ok_or("no countries")?;
    assert_eq!((countries.len(), rows), (249, 249));
    assert!(
        countries
            .windows(2)
            .all(|pair| pair[0]["code"].as_str() < pair[1]["code"].as_str())
    );
    let currency = |code: &str| {
        let country = countries.iter().find(|country| country["code"] == code);
        country.map_or(Value::Null, |country| country["currency"].clone())
    };
    for (code, paid_in) in [("IN", "INR"), ("US", "USD"), ("BG", "EUR"), ("BR", "BRL")] {
        assert_eq!(currency(code), paid_in);
    }
    Ok(())
}
