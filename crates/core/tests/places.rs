mod common;

use std::error::Error;

use common::{Started, start};
use findsyoujobs_core::dispatch::ACTIONS;
use findsyoujobs_core::places::{Index, PlaceKind, PlaceMatch, WantedPlace, index};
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

/// How a job in `place` fits a candidate who wants work in `asked`, names with "; " between them.
fn read(index: &Index, asked: &str, place: &str, workplace: Workplace) -> PlaceMatch {
    let asked: Vec<WantedPlace> = asked.split("; ").map(|text| wanted(index, text)).collect();
    let posting = Posting {
        location_text: place.to_owned(),
        workplace,
        ..Posting::default()
    };
    index.place_match(&asked, &posting)
}

/// Whether that candidate sees the job in their list.
fn shows(index: &Index, asked: &str, place: &str, workplace: Workplace) -> bool {
    read(index, asked, place, workplace) != PlaceMatch::Miss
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

/// GeoNames gives each of these names to a second city of the same state too, where more people live. But the city whose
/// own name is Calcutta is in South Africa.
#[tokio::test]
async fn r4_12_a_city_comes_before_a_larger_one_that_goes_by_its_name_too() -> Outcome {
    let app = start(ACTIONS)?;
    let visakhapatnam = "Visakhapatnam, Andhra Pradesh, India";
    for (typed, first) in [
        ("visakh", visakhapatnam),
        ("visakhapatnam", visakhapatnam),
        ("visakhapatnam, india", visakhapatnam),
        ("secunderabad", "Secunderabad, Telangana, India"),
        ("new delhi", "New Delhi, Delhi, India"),
        ("manhattan", "Manhattan, New York, United States"),
        ("calcutta", "Kolkata, West Bengal, India"),
    ] {
        let labels = suggested(&app, typed).await?;
        let first_label = labels.first().map(String::as_str);
        assert_eq!(first_label, Some(first), "{labels:?}");
    }
    let labels = suggested(&app, "new delhi").await?;
    assert!(
        labels.contains(&"Delhi, India".to_owned()),
        "the larger one comes after it: {labels:?}"
    );
    Ok(())
}

#[tokio::test]
async fn r5_37_a_job_in_visakhapatnam_or_in_the_second_city_of_hyderabad_has_a_sure_place()
-> Outcome {
    let index = index().await?;
    for (asked, place) in [
        ("visakhapatnam", "Visakhapatnam, Andhra Pradesh, India"),
        ("visakhapatnam", "Visakhapatnam"),
        ("hyderabad", "Secunderabad, Telangana, India"),
        ("hyderabad", "Secunderabad"),
    ] {
        let read = read(index, asked, place, Workplace::Unknown);
        assert_eq!(read, PlaceMatch::Sure, "{place} for {asked}");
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
async fn r5_10_a_job_shows_when_the_app_is_not_sure_where_it_is() -> Outcome {
    let rows = [
        ("bengaluru", "AirTrunk HQ - North Sydney", true),
        ("bengaluru", "United Kingdom Offsite (ZUK99)", true),
        ("bengaluru", "Greater Chicago Area, More...", true),
        ("bengaluru", "PL-Warsaw-Lixa C", true),
        (
            "bengaluru",
            "Tel Aviv-Yafo, Tel Aviv District, Israel",
            false,
        ),
        ("belarus", "München, BY, Germany", false),
        (
            "germany",
            "Paris; Seine-et-Marne; Val-de-Marne; Loir-et-Cher",
            true,
        ),
        ("bengaluru", "Newburgh, IN", true),
        ("belarus", "Bischofswiesen, BY, Germany", true),
        (
            "denmark",
            "3627 Denmark Dr Ste 200, Council Bluffs, Iowa",
            true,
        ),
        ("missouri", "Yongin, Korea, republic of", false),
        ("cameroon", "South Jakarta, DKI Jakarta, Indonesia", true),
        ("buffalo", "New York", true),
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
        ("bengaluru", "San Francisco-HQ", false),
        ("bengaluru", "US-CA-Menlo Park; US-WA-Bellevue", false),
        ("bengaluru", "GB-London", false),
        ("bengaluru", "JP-Tokyo", false),
        ("bengaluru", "Tokyo Japan", false),
        ("bengaluru", "UAE Abu Dhabi", false),
        ("bengaluru", "Remote - EMEA", false),
        ("bengaluru", "AMER - Remote", false),
        ("bengaluru", "Remote - Islamabad & Lahore", false),
        ("bengaluru", "-REMOTE, USA-", false),
        ("bengaluru", "Office Location or Remote - USA", false),
        ("bengaluru", "Pennsylvania- Remote", false),
        ("bengaluru", "DE-Germany-Remote", false),
        ("bengaluru", "Bangkok based", false),
        ("bengaluru", "Remote US East", false),
        ("bengaluru", "India - Pune", false),
        ("bengaluru", "India, Hyderabad", false),
        ("bengaluru", "India | Pune", false),
        ("bengaluru", "Hyderabad, //TS, India", false),
        ("bengaluru", "Chennai, TN, India", false),
        ("bengaluru", "IN-HR-Gurugram-418-419", false),
        ("bengaluru", "US | Illinois | Chicago", false),
        ("united states", "Warsaw", false),
        ("united states", "Melbourne", false),
        ("united states", "Warsaw, Poland", false),
        ("united states", "Melbourne, Victoria, Australia", false),
        ("united states", "Bengaluru, IN", false),
        ("united states", "Chennai, TN, India", false),
        ("united states", "Toronto, ON", false),
        ("tennessee", "Chennai, TN, India", false),
        ("croatia", "Gurgaon, HR, India", false),
        ("california", "Toronto, ON, CA", false),
        ("canada", "San Francisco, CA", false),
        ("germany", "Wilmington, DE", false),
        ("pune", "Delhi, DELHI, India", false),
        ("buffalo", "New York, NY, US", false),
        ("andorra", "PUNE AND DELHI", false),
        ("ottawa", "TORONTO ON CANADA", false),
        ("bengaluru", "U.S. Remote", false),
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
            &["germany", "vienna", "delaware"],
            &["france"],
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
            &["austin", "berlin", "munich"],
            &["london"],
        ),
        (
            "Pune, India / US",
            &["pune", "austin"],
            &["mumbai", "london"],
        ),
        (
            "New York, NY, US, Canada",
            &["new york city", "toronto", "austin"],
            &["london"],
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
            &["austin", "toronto", "london"],
            &[],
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
            &["new york city", "san francisco", "austin"],
            &["london"],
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
            &["paris", "berlin", "madrid", "delaware"],
            &["london"],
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
            &["pune", "singapore", "mumbai"],
            &["london"],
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
        ("Georgia, US", &["atlanta", "austin"], &["london"]),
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
            &["toronto", "denmark", "london"],
            &[],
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
            &["san francisco", "austin", "cameroon"],
            &[],
        ),
        (
            "US-SF-HQ, US-NYC, US-CHI, US-SEA",
            &["new york city", "seattle", "singapore"],
            &[],
        ),
        (
            "SF, NY, SEA, Remote-US",
            &["new york city", "seattle", "austin"],
            &["singapore"],
        ),
        ("CA, US", &["san francisco", "austin"], &["london"]),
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
async fn r5_37_a_text_that_can_be_read_2_ways_shows_for_each_of_them() -> Outcome {
    let unclear: &[(&str, &[&str])] = &[
        (
            "Toronto/North America (Remote)",
            &["united states", "toronto", "chicago", "mexico"],
        ),
        (
            "Bangalore, US, Canada",
            &["bengaluru", "united states", "toronto"],
        ),
        ("Paris, UK, Spain", &["paris", "london", "madrid"]),
        ("Europe, US East Coast", &["london", "new york city"]),
        ("Canary Wharf, London E14", &["london"]),
        ("Engineering, UK, Ireland", &["london", "dublin"]),
        ("New York / US (Remote)", &["chicago", "san francisco"]),
        ("London / EMEA (Remote)", &["paris", "germany"]),
        ("Toronto / Canada (Remote)", &["vancouver"]),
        (
            "Berlin / Munich / Remote (Germany)",
            &["berlin", "munich", "hamburg"],
        ),
        ("Dubai, UK, Germany", &["dubai", "london", "berlin"]),
        (
            "New York, UK, Canada",
            &["new york city", "london", "toronto"],
        ),
        ("Field, US, Canada", &["chicago", "toronto"]),
        ("Sales, UK, France", &["london", "paris"]),
        ("Soho, London W1", &["london"]),
        ("Remote US + CA", &["chicago", "toronto", "san francisco"]),
        ("US, IN", &["pune", "austin", "indiana"]),
        ("Remote - DE", &["germany", "delaware"]),
        ("Paris, US", &["paris", "austin"]),
        ("REMOTE IN US", &["austin", "indiana"]),
        ("Boston, MA or Remote", &["oregon"]),
        ("Toronto (Remote)", &["vancouver"]),
        ("London", &["london ontario"]),
        ("Paris (Texas)", &["paris"]),
        ("Pune (India)", &["bengaluru"]),
        ("Pune and India", &["bengaluru"]),
        ("PUNE AND INDIA", &["bengaluru"]),
        ("Vancouver, Europe, WA", &["vancouver"]),
        ("LA / NYC", &["los angeles, ca", "new york city"]),
        ("BLR", &["bengaluru"]),
        ("PHL, Boston", &["philadelphia", "boston"]),
        ("KL", &["kuala lumpur", "kerala"]),
        ("Remote - NA", &["united states", "canada"]),
        ("Remote (ET)", &["united states"]),
        ("100% Remote", &["bengaluru"]),
        ("Remote; New York; London", &["bengaluru"]),
        ("and more", &["bengaluru"]),
    ];
    let index = index().await?;
    let rows = unclear.iter().flat_map(|(place, asked)| {
        let place = *place;
        asked.iter().map(move |asked| (*asked, place, true))
    });
    let rows: Vec<_> = rows.collect();
    assert_eq!(wrong(index, &rows, Workplace::Unknown), [""; 0]);
    Ok(())
}

#[tokio::test]
async fn r5_37_a_place_is_sure_or_unclear_or_missed() -> Outcome {
    let rows = [
        ("pune", "Pune, India", PlaceMatch::Sure),
        ("pune", "India, Pune", PlaceMatch::Sure),
        ("bengaluru", "IN-KA-Bangalore", PlaceMatch::Sure),
        ("bengaluru", "Bengaluru, IN", PlaceMatch::Sure),
        ("india", "Pune", PlaceMatch::Sure),
        ("india", "Hyderabad", PlaceMatch::Sure),
        ("pune", "Berlin / Pune", PlaceMatch::Sure),
        ("pune", "Amsterdam; Pune; Tokyo", PlaceMatch::Sure),
        ("united states", "Bangalore, US, Canada", PlaceMatch::Sure),
        ("london", "Canary Wharf, London E14", PlaceMatch::Sure),
        ("pune", "Embassy Tech Village; Pune", PlaceMatch::Sure),
        ("pune", "Remote - India", PlaceMatch::Sure),
        ("pune", "Remote, Mumbai", PlaceMatch::Sure),
        ("germany", "Remote, EMEA", PlaceMatch::Sure),
        ("emea", "Berlin", PlaceMatch::Sure),
        ("new york city", "New York", PlaceMatch::Sure),
        ("berlin", "Berlin", PlaceMatch::Sure),
        ("singapore", "Singapore", PlaceMatch::Sure),
        ("remote; pune", "Remote - India", PlaceMatch::Sure),
        (
            "Embassy Tech Village",
            "embassy tech village, Block 4",
            PlaceMatch::Sure,
        ),
        ("pune", "", PlaceMatch::Unclear),
        ("pune", "Remote", PlaceMatch::Unclear),
        ("pune", "Hybrid", PlaceMatch::Unclear),
        ("pune", "Remote; London", PlaceMatch::Unclear),
        ("pune", "Embassy Tech Village", PlaceMatch::Unclear),
        ("pune", "Berlin, Embassy Tech Village", PlaceMatch::Unclear),
        ("pune", "India", PlaceMatch::Unclear),
        ("germany", "EMEA", PlaceMatch::Unclear),
        ("india", "US, IN", PlaceMatch::Unclear),
        ("india", "Newburgh, IN", PlaceMatch::Unclear),
        ("germany", "Remote - DE", PlaceMatch::Unclear),
        ("united kingdom", "Cambridge", PlaceMatch::Unclear),
        ("united states", "Georgia", PlaceMatch::Unclear),
        ("london ontario", "London", PlaceMatch::Unclear),
        ("denmark", "3627 Denmark Dr Ste 200", PlaceMatch::Unclear),
        ("india", "India Street, Boston", PlaceMatch::Unclear),
        ("united states", "Dublin, CO, Ireland", PlaceMatch::Unclear),
        ("spain", "Barcelona, CT, Spain", PlaceMatch::Sure),
        ("india", "Taguig, NCR, Philippines", PlaceMatch::Miss),
        ("india", "Noida, NCR", PlaceMatch::Sure),
        (
            "united states",
            "Remote - Toronto, Vancouver",
            PlaceMatch::Unclear,
        ),
        ("united states", "Remote in TX, CA, NY", PlaceMatch::Sure),
        ("united states", "DC, Tokyo, Singapore", PlaceMatch::Sure),
        ("pune", "Berlin, Germany", PlaceMatch::Miss),
        ("pune", "Paris; London", PlaceMatch::Miss),
        ("pune", "Remote - USA", PlaceMatch::Miss),
        ("remote; pune", "London", PlaceMatch::Miss),
        ("canada", "Victoria", PlaceMatch::Unclear),
        ("canada", "Victoria, Australia", PlaceMatch::Miss),
        (
            "london",
            "London, Ontario or Manchester",
            PlaceMatch::Unclear,
        ),
        ("london", "London, Ontario", PlaceMatch::Miss),
        ("pune", "Berlin, Germany; 2 Locations", PlaceMatch::Unclear),
        ("pune", "N/A (Canada Locations)", PlaceMatch::Miss),
        (
            "united kingdom",
            "Cambridge, MA or New York",
            PlaceMatch::Miss,
        ),
        ("london", "ロンドン", PlaceMatch::Sure),
        ("bengaluru", "ಬೆಂಗಳೂರು", PlaceMatch::Sure),
        ("bengaluru", "班加罗尔", PlaceMatch::Sure),
        ("bengaluru", "Bengaluru East, India", PlaceMatch::Sure),
    ];
    let index = index().await?;
    let answers = rows.map(|(asked, place, _)| {
        let is = read(index, asked, place, Workplace::Unknown);
        (asked, place, is)
    });
    assert_eq!(answers, rows);
    let remote = [
        ("remote", "Remote", PlaceMatch::Sure),
        ("remote", "Remote - USA only", PlaceMatch::Sure),
        ("remote; pune", "", PlaceMatch::Sure),
        ("pune", "Remote", PlaceMatch::Unclear),
    ];
    let answers = remote.map(|(asked, place, _)| {
        let is = read(index, asked, place, Workplace::Remote);
        (asked, place, is)
    });
    assert_eq!(answers, remote);
    Ok(())
}

/// The texts of a table that read as sure, or that do not, when `is_sure` is false.
fn that_are(index: &Index, rows: &[(&str, &[&str])], is_sure: bool) -> Vec<String> {
    let texts = rows
        .iter()
        .flat_map(|(asked, texts)| texts.iter().map(move |text| (asked, text)));
    texts
        .filter(|(asked, text)| {
            (read(index, asked, text, Workplace::Unknown) == PlaceMatch::Sure) == is_sure
        })
        .map(|(asked, text)| format!("{text:?} for {asked}"))
        .collect()
}

#[tokio::test]
async fn r5_37_a_text_that_denies_or_only_mentions_a_wanted_place_is_never_sure() -> Outcome {
    let rows: [(&str, &[&str]); 11] = [
        (
            "india",
            &[
                "Delhi, LA",
                "Mumbai, PA",
                "Mumbai, Jamaica",
                "Delhi, New York, US",
                "India, Texas",
                "Dubai, UAE & India Region Sales",
                "Pune-Nashik Road, Dhaka",
                "Colombo, Sri Lanka (India HQ)",
                "Not in India",
                "Remote - not India",
                "Remote (excluding India)",
                "Anywhere except India",
                "Remote, no India candidates",
                "APAC ex-India",
                "APAC (ex. India)",
                "Bank of India",
                "Bank of India, London",
                "State Bank of India, New York",
                "High Commission of India, London",
                "Embassy of India, Berlin",
                "1 India St, Boston, MA",
                "Hub: London (reports to India)",
                "Travel to India, based in Paris",
                "Paris (travel to India)",
                "Berlin with travel to India",
                "Gandhinagar St, Kathmandu",
                "Little India, Singapore",
                "Delhi, NY",
                "New Delhi, NY",
                "Delhi, Ontario",
                "Madras, OR",
                "Madras, Oregon",
                "Calcutta, OH",
                "Bombay, NY",
                "Lucknow, Ontario",
                "Agra, KS",
                "Kota, Japan",
            ],
        ),
        (
            "united states",
            &[
                "MI, Milano, Berlin",
                "Remote (non-US)",
                "Remote - outside US",
                "Remote outside of the US",
                "Remote outside the United States",
                "US hours, Warsaw",
                "Warsaw (US hours)",
                "Manila - US time zone",
                "Buenos Aires, Argentina (US EST hours)",
                "Bank of America, London",
                "Bank of America, Hyderabad",
                "Republic of Ireland",
                "Dublin, Republic of Ireland",
                "Republic of Singapore",
                "Seoul, Seoul, Korea, republic of",
                "Palestine, State of",
                "Alameda Rio Negro",
                "San Francisco, Heredia, Costa Rica",
                "Boston (GB)",
                "Dorchester (GB)",
                "Milano, MI",
                "Houston, Jamaica",
            ],
        ),
        (
            "london",
            &[
                "Croydon, PA",
                "Berlin, Croydon, PA",
                "Shanghai London",
                "Greenwich, LA",
                "Harrow, Jamaica",
                "London, WA",
                "Berlin (London)",
                "London, KY",
                "London, OH, US",
                "London, Canada",
                "UK (outside of London)",
                "Edinburgh or anywhere but London",
                "University of London, Singapore",
                "Lloyd's of London, Dubai",
                "Manchester, 2 hours from London",
            ],
        ),
        (
            "paris",
            &[
                "Paris, Ontario",
                "Paris, Kentucky, USA",
                "Paris, US",
                "US-Paris",
                "Paris Las Vegas",
            ],
        ),
        ("pune", &["Remote - India except Pune"]),
        ("mumbai", &["Powai, PA", "Navi Mumbai, WA"]),
        ("bengaluru", &["Yelahanka, WA"]),
        ("dublin", &["Swords, SD", "Tallaght, Jamaica"]),
        ("toronto", &["Etobicoke, PA"]),
        ("sydney", &["Parramatta, LA"]),
        ("hyderabad", &["Hyderabad, Pakistan"]),
    ];
    assert_eq!(that_are(index().await?, &rows, true), [""; 0]);
    Ok(())
}

#[tokio::test]
async fn r5_37_a_list_of_places_and_a_few_plain_words_leave_a_wanted_place_sure() -> Outcome {
    let rows: [(&str, &[&str]); 9] = [
        (
            "india",
            &[
                "Bengaluru, India",
                "Bengaluru / London",
                "Mumbai, Delhi",
                "Mumbai, Delhi, Pune, Berlin",
                "Chennai, TN",
                "India, Singapore",
                "Colombo, Sri Lanka; India HQ",
                "Remote (India)",
                "Remote - US or India",
                "IN-KA-Bangalore",
                "Pune Maharashtra India",
                "India Bengaluru Helios Business Park",
                "India Chennai Ascendas Tech park",
                "Bengaluru, KA 560001",
                "Koregaon Park, Pune, India",
                "Pune, Maharastra, India",
                "IN-Bangalore-MSO",
            ],
        ),
        (
            "united states",
            &[
                "San Francisco, CA; London, UK",
                "New York, NY 10001",
                "Toronto, Canada, US",
                "United States of America",
                "Mountain View CA USA",
                "SEA, SF, NY, Toronto",
                "San Francisco, New York",
                "Springfield, MI",
                "Milan, MI",
                "London, OH",
                "United States (New York)",
                "US time zones",
                "Remote US East",
                "5070 W Rosecrans AVE Hawthorne California",
                "Boston",
            ],
        ),
        (
            "london",
            &[
                "City of London",
                "London, Paris, Berlin",
                "London, Amsterdam, Netherlands",
                "London, New York, Singapore",
                "London (Paris office)",
                "UK - London",
                "London, London, United Kingdom",
            ],
        ),
        ("paris", &["Paris, France", "Paris, London"]),
        ("bengaluru", &["Hosur Road, Bengaluru", "Bangalore Office"]),
        ("california", &["SEA, SF, NY, Toronto"]),
        (
            "singapore",
            &["Hong Kong, Singapore", "Singapore, Hong Kong"],
        ),
        ("mumbai", &["Powai, IN"]),
        ("toronto", &["Etobicoke, CA"]),
    ];
    assert_eq!(that_are(index().await?, &rows, false), [""; 0]);
    Ok(())
}

/// 2 cities are a list, whatever comes first. A name that is only a state or a country can end an address, so the other
/// place may be a town in it that the app does not know.
#[tokio::test]
async fn r5_37_the_order_of_2_places_changes_no_answer() -> Outcome {
    let rows = [
        ("london", "London", "New York", PlaceMatch::Sure),
        ("london", "London", "Singapore", PlaceMatch::Sure),
        ("london", "London", "Berlin", PlaceMatch::Sure),
        ("london", "London", "Luxembourg", PlaceMatch::Sure),
        ("london", "London", "Washington", PlaceMatch::Sure),
        ("london", "London", "Zug", PlaceMatch::Sure),
        ("mumbai", "Mumbai", "Hong Kong", PlaceMatch::Sure),
        ("mumbai", "Mumbai", "Dubai", PlaceMatch::Sure),
        ("berlin", "Berlin", "New York", PlaceMatch::Sure),
        ("singapore", "Singapore", "London", PlaceMatch::Sure),
        ("united states", "New York", "Singapore", PlaceMatch::Sure),
        ("india", "India", "London", PlaceMatch::Sure),
        ("india", "India", "Москва", PlaceMatch::Sure),
        ("india", "India", "Germany", PlaceMatch::Sure),
        ("india", "Karnataka", "Berlin", PlaceMatch::Sure),
        ("india", "Karnataka", "London", PlaceMatch::Sure),
        (
            "united states",
            "United States",
            "Central",
            PlaceMatch::Sure,
        ),
        ("united states", "United States", "East", PlaceMatch::Sure),
        ("india", "India", "North", PlaceMatch::Sure),
        ("india", "Mumbai", "West", PlaceMatch::Sure),
        ("london", "London", "India", PlaceMatch::Unclear),
        ("london", "London", "Jamaica", PlaceMatch::Unclear),
        ("mumbai", "Mumbai", "Mexico", PlaceMatch::Unclear),
        ("mumbai", "Mumbai", "Panama", PlaceMatch::Unclear),
        ("london", "Croydon", "PA", PlaceMatch::Unclear),
        ("india", "Delhi", "LA", PlaceMatch::Unclear),
        ("india", "Delhi", "Montana", PlaceMatch::Unclear),
        ("united states", "Towson", "MA", PlaceMatch::Unclear),
        ("india", "Delhi", "Texas", PlaceMatch::Unclear),
        ("india", "India", "Texas", PlaceMatch::Unclear),
        ("india", "Karnataka", "Texas", PlaceMatch::Unclear),
        ("india", "Karnataka", "Germany", PlaceMatch::Unclear),
        ("united states", "Milano", "MI", PlaceMatch::Unclear),
        ("united states", "Houston", "Jamaica", PlaceMatch::Unclear),
    ];
    let index = index().await?;
    let of = |asked, text: String| read(index, asked, &text, Workplace::Unknown);
    let lists = [
        ["London", "Luxembourg", "Sydney"],
        ["London", "India", "Berlin"],
        ["London", "Texas", "Berlin"],
    ];
    for [london, second, third] in lists {
        for list in [
            [london, second, third],
            [second, london, third],
            [third, london, second],
        ] {
            let list = list.join(", ");
            assert_eq!(of("london", list.clone()), PlaceMatch::Sure, "{list}");
        }
    }
    let answers = rows.map(|(asked, one, other, _)| {
        let both = [
            of(asked, format!("{one}, {other}")),
            of(asked, format!("{other}, {one}")),
        ];
        (asked, one, other, both)
    });
    assert_eq!(
        answers,
        rows.map(|(asked, one, other, is)| (asked, one, other, [is; 2]))
    );
    Ok(())
}

/// A region after a place says where that place is. A region beside places that it does not hold is 1 of a list.
#[tokio::test]
async fn r5_37_a_region_beside_a_place_in_it_opens_a_remote_job_to_no_other_country() -> Outcome {
    let rows = [
        ("london", "Remote, Germany, EMEA", PlaceMatch::Unclear),
        ("london", "Remote, Ireland, EMEA", PlaceMatch::Unclear),
        ("london", "Paris, France, EMEA", PlaceMatch::Unclear),
        ("london", "Germany (EMEA)", PlaceMatch::Unclear),
        (
            "london",
            "Global - Remote North America",
            PlaceMatch::Unclear,
        ),
        (
            "india",
            "Global - Remote North America",
            PlaceMatch::Unclear,
        ),
        ("india", "Remote - Japan - APAC", PlaceMatch::Unclear),
        ("united states", "Remote, Canada, AMER", PlaceMatch::Unclear),
        ("brazil", "Americas (USA or Canada)", PlaceMatch::Unclear),
        ("germany", "Remote, Germany, EMEA", PlaceMatch::Sure),
        ("emea", "Remote, Germany, EMEA", PlaceMatch::Sure),
        (
            "united states",
            "Global - Remote North America",
            PlaceMatch::Sure,
        ),
        ("germany", "Remote - Europe, Americas", PlaceMatch::Sure),
        ("germany", "Remote - Spain; Remote - EMEA", PlaceMatch::Sure),
        ("france", "EMEA, EMEA", PlaceMatch::Sure),
        (
            "london",
            "EMEA - Remote, UNITED STATES - Remote",
            PlaceMatch::Sure,
        ),
        (
            "united states",
            "Remote - Americas, Remote EU",
            PlaceMatch::Sure,
        ),
    ];
    let index = index().await?;
    let answers = rows.map(|(asked, place, _)| {
        let is = read(index, asked, place, Workplace::Remote);
        (asked, place, is)
    });
    assert_eq!(answers, rows);
    Ok(())
}

/// A board can mark a job as remote and name only a country, or name 1 city of it. Some employers then hire in the
/// whole country, and some near that city alone.
#[tokio::test]
async fn r5_37_a_job_that_its_board_marks_as_remote_is_open_to_the_country_it_names() -> Outcome {
    let rows = [
        ("bengaluru", "India", PlaceMatch::Sure),
        ("london", "United Kingdom", PlaceMatch::Sure),
        ("new york city", "United States", PlaceMatch::Sure),
        ("new york city", "Canada; United States", PlaceMatch::Sure),
        ("london", "EMEA", PlaceMatch::Sure),
        ("bengaluru", "Pune, India", PlaceMatch::Unclear),
        (
            "new york city",
            "Massachusetts - Boston",
            PlaceMatch::Unclear,
        ),
        ("new york city", "Florida", PlaceMatch::Unclear),
        ("bengaluru", "Bengaluru", PlaceMatch::Sure),
        ("bengaluru", "Berlin", PlaceMatch::Miss),
        ("bengaluru", "United States", PlaceMatch::Miss),
    ];
    let index = index().await?;
    let answers = rows.map(|(asked, place, _)| {
        let is = read(index, asked, place, Workplace::Remote);
        (asked, place, is)
    });
    assert_eq!(answers, rows);
    let hybrid = read(index, "bengaluru", "India", Workplace::Hybrid);
    assert_eq!(hybrid, PlaceMatch::Unclear);
    Ok(())
}

#[tokio::test]
async fn r5_37_the_names_that_postings_use_are_read() -> Outcome {
    let rows = [
        ("new york city", "Brooklyn, NY", PlaceMatch::Sure),
        ("new york city", "Queens, NY / Boston, MA", PlaceMatch::Sure),
        ("new york city", "Manhattan, New York", PlaceMatch::Sure),
        ("new york city", "Albany, NY", PlaceMatch::Miss),
        ("brooklyn", "New York City", PlaceMatch::Unclear),
        ("london", "Croydon, UK", PlaceMatch::Sure),
        ("london", "Westminster, United Kingdom", PlaceMatch::Sure),
        ("london", "Greater London", PlaceMatch::Sure),
        ("london", "Greater London, UK", PlaceMatch::Sure),
        (
            "mumbai",
            "Navi Mumbai, Maharashtra, India",
            PlaceMatch::Sure,
        ),
        ("mumbai", "Thane, Maharashtra", PlaceMatch::Sure),
        ("pune", "Navi Mumbai, Maharashtra, India", PlaceMatch::Miss),
        ("tokyo", "Shibuya, Tokyo, Japan", PlaceMatch::Sure),
        ("apac", "Remote - Asia", PlaceMatch::Sure),
        ("asia", "Remote, APAC", PlaceMatch::Sure),
        ("asia", "EMEA", PlaceMatch::Unclear),
        ("european union", "Nordics", PlaceMatch::Unclear),
        ("nordics", "APAC", PlaceMatch::Miss),
        (
            "new york metro area",
            "New Jersey, United States",
            PlaceMatch::Unclear,
        ),
        ("delhi ncr", "NCR, India", PlaceMatch::Sure),
        ("manila", "NCR, India", PlaceMatch::Miss),
        ("india", "NCR, Philippines", PlaceMatch::Miss),
        ("philippines", "NCR, Philippines", PlaceMatch::Sure),
        ("france", "Courbevoie, IDF, France", PlaceMatch::Sure),
        ("pune", "Courbevoie, IDF, France", PlaceMatch::Miss),
        ("botswana", "Ulm, BW, Germany", PlaceMatch::Miss),
        ("brazil", "Campinas, SP, Brazil", PlaceMatch::Sure),
        ("pune", "Campinas, SP, Brazil", PlaceMatch::Miss),
        ("united states", "Barcelona, CT, Spain", PlaceMatch::Miss),
        (
            "south korea",
            "Yongin, Korea, republic of",
            PlaceMatch::Sure,
        ),
        ("maryland", "Lanham, MD, United States", PlaceMatch::Sure),
        ("pune", "Banglore", PlaceMatch::Miss),
        ("thailand", "Chon Buri Province, Thailand", PlaceMatch::Sure),
        ("pune", "Tel Aviv District, Israel", PlaceMatch::Miss),
        ("pune", "bundesweit", PlaceMatch::Unclear),
        ("chicago", "Remote, Central Time", PlaceMatch::Sure),
        ("pune", "Remote, Central Time", PlaceMatch::Miss),
        ("berlin", "Remote (CET +/- 2h)", PlaceMatch::Sure),
        ("new york city", "Work from home (ET)", PlaceMatch::Unclear),
        ("los angeles, ca", "Anywhere, PT", PlaceMatch::Unclear),
        ("portugal", "PT - Portugal", PlaceMatch::Sure),
        (
            "united states",
            "Nieuwegein, UT, Netherlands",
            PlaceMatch::Miss,
        ),
        ("united states", "US, Canada", PlaceMatch::Sure),
        ("united states", "US-CA-Remote", PlaceMatch::Sure),
        ("los angeles, ca", "Lisbon, PT", PlaceMatch::Miss),
        ("united states", "Dorchester (GB)", PlaceMatch::Miss),
        (
            "united states",
            "Assago, Lombardia(MI), Italy",
            PlaceMatch::Unclear,
        ),
        ("united states", "Munich (DE)", PlaceMatch::Miss),
        ("united states", "Twickenham (GB)", PlaceMatch::Unclear),
        (
            "united states",
            "Shaw IT Cntr, Philippines",
            PlaceMatch::Unclear,
        ),
        (
            "united states",
            "Palo Alto (CA) or Morrisville (NC)",
            PlaceMatch::Sure,
        ),
        ("pune", "Berlin (DE) / Pune (IN)", PlaceMatch::Sure),
        ("pune", "Berlin (DE), Pune (IN)", PlaceMatch::Sure),
        ("india", "Berlin (US, IN)", PlaceMatch::Unclear),
        ("pune", "Berlin / Remote", PlaceMatch::Unclear),
        ("pune", "London / Anywhere", PlaceMatch::Unclear),
        ("pune", "London, multiple locations", PlaceMatch::Unclear),
        ("pune", "Berlin (Remote)", PlaceMatch::Miss),
        ("mumbai", "Pune 411001 / 400076", PlaceMatch::Unclear),
        (
            "united kingdom",
            "\u{1f1eb}\u{1f1f7} Paris / \u{1f1ec}\u{1f1e7}",
            PlaceMatch::Unclear,
        ),
        ("virginia", "Alexandria", PlaceMatch::Unclear),
        ("virginia", "Alexandria, Egypt", PlaceMatch::Miss),
        ("london", "Richmond", PlaceMatch::Unclear),
        ("london", "Richmond, VA", PlaceMatch::Miss),
        ("london", "Paris", PlaceMatch::Miss),
        ("paris", "Richmond", PlaceMatch::Miss),
        ("california", "Santa Cruz", PlaceMatch::Unclear),
        ("new york city", "New York, Albany", PlaceMatch::Unclear),
        ("germany", "East Hanover, NJ", PlaceMatch::Unclear),
    ];
    let index = index().await?;
    let answers = rows.map(|(asked, place, _)| {
        let is = read(index, asked, place, Workplace::Unknown);
        (asked, place, is)
    });
    assert_eq!(answers, rows);
    let offered = index.suggest("banglore", None);
    assert_eq!(offered, [], "a misspelt name is read, and is not offered");
    Ok(())
}

/// The only texts that hold a wanted name and are sure to mean another place: the name stands beside a state or a
/// province that holds another place of that name, as in "London, Ontario, Canada".
const NAMESAKES: [(&str, &[&str]); 9] = [
    (
        "London",
        &["ON", "Ontario", "CA", "Canada", "Remote - Canada"],
    ),
    ("Paris", &["TX", "Texas", "US", "Remote US"]),
    ("Melbourne", &["FL", "US", "Remote US"]),
    ("Vancouver", &["WA", "US", "Remote US"]),
    ("Dublin", &["CA", "GA", "US", "Remote US"]),
    ("Hyderabad", &["Sindh"]),
    ("Washington", &["IL", "US", "Remote US"]),
    ("Portland", &["TX", "Texas", "US", "Remote US"]),
    ("Ontario", &["CA", "US", "Remote US"]),
];
const NO_PLACES: [&str; 8] = [
    "Remote",
    "Hybrid",
    "On-site",
    "In-Office",
    "Office",
    "Anywhere",
    "HQ",
    "560001",
];

#[tokio::test]
async fn r5_37_a_wanted_place_joined_to_any_other_piece_keeps_the_job() -> Outcome {
    let places = [
        "London",
        "Paris",
        "Melbourne",
        "Vancouver",
        "Dublin",
        "Hyderabad",
        "Bangalore",
        "Pune",
        "Toronto",
        "New York",
        "San Francisco",
        "SF",
        "Austin",
        "Berlin",
        "Munich",
        "São Paulo",
        "Tel Aviv-Yafo",
        "Winston-Salem",
        "Washington",
        "Singapore",
        "Dubai",
        "Mexico City",
        "Seattle",
        "Delhi",
        "Portland",
        "India",
        "United States",
        "US",
        "USA",
        "U.S.",
        "UK",
        "United Kingdom",
        "Canada",
        "Germany",
        "Ireland",
        "Bosnia and Herzegovina",
        "Trinidad and Tobago",
        "Georgia",
        "Mexico",
        "California",
        "Ontario",
        "Texas",
        "Karnataka",
        "New South Wales",
        "North America",
        "Europe",
        "EMEA",
        "APAC",
        "LATAM",
        "Bay Area",
    ];
    let named = [
        "Engineering",
        "Canary Wharf",
        "E14",
        "US",
        "UK",
        "CA",
        "IN",
        "DE",
        "IL",
        "GA",
        "TX",
        "FL",
        "WA",
        "ON",
        "OR",
        "EU",
        "SEA",
        "Canada",
        "India",
        "Spain",
        "Germany",
        "Israel",
        "London",
        "Paris",
        "Pune",
        "Boston",
        "Tokyo",
        "Ontario",
        "Sindh",
        "Texas",
        "North America",
        "Europe",
        "EMEA",
        "Worldwide",
        "Bay Area",
        "US East Coast",
        "Remote US",
        "Hybrid UK",
        "Remote - Canada",
        "Berlin, Germany",
        "New York, NY",
    ];
    let others: Vec<&str> = NO_PLACES.into_iter().chain(named).collect();
    let lasts = ["Remote", "Canada", "IN"];
    let between = [
        ", ",
        ",",
        " / ",
        "/",
        "; ",
        " | ",
        "|",
        " - ",
        "-",
        " \u{2013} ",
        " or ",
        " and ",
        " & ",
        " + ",
        ": ",
        " ",
    ];
    let index = index().await?;
    let mut missed = Vec::new();
    let mut texts = 0;
    for place in places {
        let asked = [wanted(index, place)];
        let states = NAMESAKES.iter().find(|(name, _)| *name == place);
        let states = states.map_or(&[][..], |(_, states)| *states);
        let mut check = |text: String, others: &[&str]| {
            let may_be_a_namesake = |other: &&str| {
                *other == place || states.contains(other) || NO_PLACES.contains(other)
            };
            let posting = Posting {
                location_text: text,
                ..Posting::default()
            };
            texts += 1;
            let is_missed = index.place_match(&asked, &posting) == PlaceMatch::Miss;
            if is_missed && !others.iter().all(may_be_a_namesake) {
                missed.push(format!(
                    "{:?} for {}",
                    posting.location_text, asked[0].label
                ));
            }
        };
        for other in &others {
            check(format!("{place} ({other})"), &[other]);
            check(format!("{other} ({place})"), &[other]);
            check(format!("[{place}] {other}"), &[other]);
            for mark in between {
                check(format!("{place}{mark}{other}"), &[other]);
                check(format!("{other}{mark}{place}"), &[other]);
                check(format!("{place}{mark}{other} (Remote)"), &[other]);
                for last in lasts {
                    check(format!("{other}{mark}{place}{mark}{last}"), &[other, last]);
                    check(format!("{place}{mark}{other}, {last}"), &[other, last]);
                }
            }
        }
    }
    assert!(texts > 200_000, "{texts} texts");
    let first: Vec<_> = missed.iter().take(40).collect();
    assert!(missed.is_empty(), "{} of {texts}: {first:#?}", missed.len());
    Ok(())
}

#[tokio::test]
async fn r5_37_remote_is_a_choice_of_its_own() -> Outcome {
    let index = index().await?;
    let remote = [
        ("bengaluru", "Remote, Pune", true),
        ("bengaluru", "Remote, London", false),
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
    assert_eq!(index.place_match(&[], &any_place), PlaceMatch::Sure);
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
