mod common;

use std::error::Error;

use common::{Started, start};
use findsyoujobs_core::dispatch::ACTIONS;
use findsyoujobs_core::places::{Index, index};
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

/// The key of the first place the picker offers for `text`.
fn picked(index: &Index, text: &str) -> String {
    let first = index.suggest(text, None).into_iter().next();
    first.map_or_else(|| format!("nothing for {text}"), |place| place.key())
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
    let index = index().await?;
    let bay_area = picked(index, "bay area");
    for (city, is_in) in [
        ("Milpitas", true),
        ("San Francisco", true),
        ("Palo Alto, CA", true),
        ("Tracy, CA", false),
        ("Santa Cruz, CA", false),
        ("Pune", false),
    ] {
        assert_eq!(index.contains(&bay_area, city), Some(is_in), "{city}");
    }
    let ncr = picked(index, "delhi ncr");
    for (city, is_in) in [
        ("Gurgaon", true),
        ("Noida", true),
        ("New Delhi", true),
        ("Ghaziabad", true),
        ("Lucknow", false),
    ] {
        assert_eq!(index.contains(&ncr, city), Some(is_in), "{city}");
    }
    assert_eq!(
        index.contains(&picked(index, "india"), "Delhi NCR"),
        Some(true)
    );
    assert_eq!(
        index.contains(&picked(index, "germany"), "Delhi NCR"),
        Some(false)
    );
    Ok(())
}

#[tokio::test]
async fn r5_10_a_postings_words_name_the_places_they_can_mean() -> Outcome {
    let index = index().await?;
    let (pune, india, us) = (
        picked(index, "pune"),
        picked(index, "india"),
        picked(index, "united states"),
    );
    for (outer, inner, answer) in [
        (&india, "Bangalore, KA", Some(true)),
        (&india, "Bangalore, KA, India", Some(true)),
        (&india, "Bengaluru, IN", Some(true)),
        (&us, "Bengaluru, IN", Some(false)),
        (&us, "Austin, TX", Some(true)),
        (&us, "Washington, D.C.", Some(true)),
        (&us, "NYC", Some(true)),
        (&us, "CA", Some(true)),
        (&us, "Toronto, ON", Some(false)),
        (&pune, "Pune, Maharashtra, India", Some(true)),
        (&pune, "Mumbai", Some(false)),
        (&pune, "Embassy Tech Village", None),
    ] {
        assert_eq!(index.contains(outer, inner), answer, "{inner} in {outer}");
    }
    for (region, holds_india) in [
        ("EMEA", false),
        ("APAC", true),
        ("Worldwide", true),
        ("Europe", false),
        ("United Kingdom", false),
    ] {
        assert_eq!(
            index.contains(region, &india),
            Some(holds_india),
            "{region}"
        );
    }
    for (text, is_region) in [
        ("India", true),
        ("CA", true),
        ("Karnataka", true),
        ("EMEA", true),
        ("Pune", false),
        ("Embassy Tech Village", false),
    ] {
        assert_eq!(index.is_region(text), is_region, "{text}");
    }
    Ok(())
}

#[tokio::test]
async fn r4_12_a_typed_place_is_matched_by_its_words_and_remote_holds_no_place() -> Outcome {
    let index = index().await?;
    assert_eq!(index.contains("=Whitefield", "whitefield road"), Some(true));
    assert_eq!(index.contains("Whitefield", "=Whitefield"), Some(true));
    assert_eq!(index.contains("=Whitefield", "Pune"), Some(false));
    assert_eq!(index.contains("~", "Pune"), Some(false));
    assert_eq!(index.contains("Pune", "~"), Some(false));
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
