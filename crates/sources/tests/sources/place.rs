use findsyoujobs_sources::place::names_a_place;

#[test]
fn a_text_with_no_place_in_it_is_told_from_one_with_a_place() {
    for text in [
        "",
        " ; ",
        "N/A",
        "Remote",
        "remote ",
        "Hybrid; In-Office",
        "Distributed; Hybrid",
        "Multiple Locations",
        "LOCATION",
        "HQ",
        "Remote (100%)",
        "Remote-Friendly (Travel-Required)",
    ] {
        assert!(!names_a_place(text), "{text}");
    }
    for text in [
        "U.S. Remote",
        "Remote - UK",
        "D.C.",
        "Pune",
        "東京",
        "Worldwide",
    ] {
        assert!(names_a_place(text), "{text}");
    }
}
