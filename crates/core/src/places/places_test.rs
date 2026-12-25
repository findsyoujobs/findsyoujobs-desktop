use super::*;

#[test]
fn a_posting_is_in_1_country_only_when_its_words_leave_no_doubt() -> Result<(), &'static str> {
    let index = INDEX.as_ref().map_err(String::as_str)?;
    let mut wrong = Vec::new();
    for (text, code) in [
        ("Pune, Maharashtra, India", "IN"),
        ("Bengaluru, India (Hybrid)", "IN"),
        ("Bengaluru / Remote", "IN"),
        ("Pune, IN", "IN"),
        ("Pune; Bengaluru | Mumbai", "IN"),
        ("Remote, US", "US"),
        ("Remote - India", "IN"),
        ("Remote (Germany)", "DE"),
        ("US Remote", "US"),
        ("San Francisco, CA or New York, NY", "US"),
        ("Bay Area", "US"),
        ("Richmond, VA", "US"),
        ("London", "GB"),
        ("Paris, Texas, United States", "US"),
        ("Siegelbach Campus, Germany", "DE"),
        (
            "Phoenix Marketcity Tower, Bengaluru, Karnataka, India",
            "IN",
        ),
        ("Tbilisi, Georgia", "GE"),
        ("Atlanta, Georgia", "US"),
        ("Bengaluru, Pune, Hyderabad", "IN"),
        ("Pune, Mumbai", "IN"),
        ("Anywhere in India", "IN"),
        ("Remote in the United States", "US"),
        ("Remote within Germany", "DE"),
        ("Fully remote, Spain", "ES"),
        ("WFH - Pune", "IN"),
        ("", ""),
        ("Remote", ""),
        ("Hybrid", ""),
        ("Anywhere", ""),
        ("Multiple locations", ""),
        ("EMEA", ""),
        ("Remote - Europe", ""),
        ("Remote - IN", ""),
        ("CA", ""),
        ("Georgia", ""),
        ("Main Campus, Georgia", ""),
        ("Cambridge", ""),
        ("Berlin or London", ""),
        ("Berlin, London", ""),
        ("Bengaluru, London", ""),
        ("Vancouver, Portland", ""),
        ("Hyderabad", ""),
        ("Birmingham, Cambridge", ""),
        ("Remote in", ""),
        ("Pune, Nowhere", ""),
        ("Lebanon, New Hampshire", ""),
        ("Berlin HQ, London", ""),
        ("Berlin HQ, London, India", ""),
        ("Berlin office; India", ""),
        ("Lebanon, NH", ""),
        ("Remote - US or Canada", ""),
        ("India | Singapore", ""),
    ] {
        let country = index.only_country(text);
        let found = country.map_or("", |country| country.code);
        if found != code {
            wrong.push(format!("{text}: {found:?}, not {code:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}
