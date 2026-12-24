use findsyoujobs_sources::posting::Workplace::{self, Hybrid, Onsite, Remote, Unknown};

#[test]
fn a_location_text_names_the_workplace() {
    for (location, workplace) in [
        ("Remote", Remote),
        ("Remote (US)", Remote),
        ("REMOTE - India", Remote),
        ("Remote-Friendly, United States", Remote),
        ("Hybrid, Pune", Hybrid),
        ("Pune (hybrid)", Hybrid),
        ("On-site, Bengaluru", Onsite),
        ("Onsite - Mumbai", Onsite),
        ("On site, Berlin", Onsite),
        ("In-office, Austin", Onsite),
        ("In person, Austin", Onsite),
        ("Pune, India", Unknown),
        ("", Unknown),
        ("Remote or hybrid, Berlin", Unknown),
        ("On-site, no remote", Onsite),
        ("Not remote", Unknown),
        ("Not a remote role", Unknown),
        ("This is not a remote role", Unknown),
        ("Hybrid, not an on-site role", Hybrid),
        ("Hybrid, not the remote team", Hybrid),
        ("Non-remote, Leeds", Unknown),
        ("Remoteville", Unknown),
        ("Monsite, France", Unknown),
    ] {
        assert_eq!(
            Workplace::from_text(location, "Engineer"),
            workplace,
            "{location}"
        );
    }
}

#[test]
fn a_title_names_the_workplace_only_in_a_part_of_its_own() {
    for (title, workplace) in [
        ("AI Engineer (Remote)", Remote),
        ("AI Engineer [Fully Remote]", Remote),
        ("Remote - AI Engineer", Remote),
        ("AI Engineer | 100% Remote | Python", Remote),
        ("AI Engineer, Hybrid", Hybrid),
        ("AI Engineer \u{2014} Remote", Remote),
        ("AI Engineer \u{2013} Hybrid", Hybrid),
        ("AI Engineer (Remote only)", Remote),
        ("AI Engineer (On-site)", Onsite),
        ("Remote Sensing Engineer", Unknown),
        ("Research Scientist (Remote Sensing)", Unknown),
        ("Hybrid Cloud Architect", Unknown),
        ("Architect, Hybrid Cloud", Unknown),
        ("On-site Support Engineer", Unknown),
        ("AI Engineer (Remote / Hybrid)", Unknown),
    ] {
        assert_eq!(Workplace::from_text("", title), workplace, "{title}");
        assert_eq!(
            Workplace::from_text("Pune, India", title),
            workplace,
            "{title}"
        );
    }
}

#[test]
fn a_location_decides_before_a_title() {
    assert_eq!(
        Workplace::from_text("Hybrid, Pune", "AI Engineer (Remote)"),
        Hybrid
    );
}
