use findsyoujobs_sources::place::{names_a_place, place_words};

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

#[test]
fn the_words_that_name_no_place_come_off() {
    for (text, place) in [
        ("Pune, India Office", "Pune, India"),
        ("Hybrid in Santa Clara", "Santa Clara"),
        ("VA 22191", "VA"),
        ("U.S. Remote", "U.S."),
        ("Remote", ""),
    ] {
        assert_eq!(place_words(text), place);
    }
}
