use super::*;

fn index() -> Result<&'static Index, &'static str> {
    INDEX.as_ref().map_err(String::as_str)
}

#[test]
fn a_posting_is_in_a_country_only_when_its_words_leave_no_doubt() -> Result<(), &'static str> {
    let index = index()?;
    let mut wrong = Vec::new();
    for (text, codes) in [
        ("Pune, Maharashtra, India", "IN"),
        ("Bengaluru, India (Hybrid)", "IN"),
        ("Bengaluru / Remote", "IN"),
        ("Pune, IN", "IN"),
        ("Pune; Bengaluru | Mumbai", "IN IN IN"),
        ("Remote, US", "US"),
        ("Remote - India", "IN"),
        ("Remote (Germany)", "DE"),
        ("US Remote", "US"),
        ("San Francisco, CA or New York, NY", "US US"),
        ("Richmond, VA", "US"),
        ("London", "GB"),
        ("Paris, Texas, United States", "US"),
        ("Siegelbach Campus, Germany", "DE"),
        ("Marketcity Tower, Bengaluru, Karnataka, India", "IN"),
        ("Tbilisi, Georgia", "GE"),
        ("Atlanta, Georgia", "US"),
        ("Anywhere in India", "IN"),
        ("Remote in the United States", "US"),
        ("Remote within Germany", "DE"),
        ("Fully remote, Spain", "ES"),
        ("WFH - Pune", "IN"),
        ("Berlin or London", "DE GB"),
        ("Remote - US or Canada", "US CA"),
        ("India | Singapore", "IN SG"),
        ("Berlin office; India", "? IN"),
        ("", ""),
        ("Remote", ""),
        ("Hybrid", ""),
        ("Anywhere", ""),
        ("Remote in", ""),
        ("Multiple locations", "?"),
        ("EMEA", "?"),
        ("Bay Area", "?"),
        ("Remote - Europe", "?"),
        ("Remote - IN", "?"),
        ("CA", "?"),
        ("Georgia", "?"),
        ("Main Campus, Georgia", "?"),
        ("Cambridge", "?"),
        ("Hyderabad", "?"),
        ("Berlin, London", "?"),
        ("Bengaluru, Pune, Hyderabad", "?"),
        ("Pune, Nowhere", "?"),
        ("Lebanon, New Hampshire", "?"),
        ("Lebanon, NH", "?"),
        ("Berlin HQ, London", "?"),
        ("Berlin HQ, London, India", "?"),
    ] {
        let countries = index.countries_of(text).into_iter();
        let found = countries.map(|country| country.map_or("?", |country| country.code));
        let found = found.collect::<Vec<_>>().join(" ");
        if found != codes {
            wrong.push(format!("{text}: {found:?}, not {codes:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

#[test]
fn a_city_that_is_a_state_too_is_found_as_the_city() -> Result<(), &'static str> {
    let index = index()?;
    for (text, city, region) in [
        ("Berlin, Germany", "Berlin", "State of Berlin"),
        ("New York, NY", "", "New York"),
        ("Pune, Maharashtra, India", "Pune", "Maharashtra"),
        ("Karnataka, India", "", "Karnataka"),
    ] {
        let found = index.locate(text).ok_or(text)?;
        let found = [found.city, found.region].map(Option::unwrap_or_default);
        assert_eq!(found, [city, region], "{text}");
    }
    Ok(())
}
