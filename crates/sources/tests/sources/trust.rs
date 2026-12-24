use findsyoujobs_sources::posting::Posting;
use findsyoujobs_sources::trust::trust_flags;

const DAY: i64 = 86_400_000;
const NOW: i64 = 1_798_000_000_000;

fn sound() -> Posting {
    Posting {
        url: Some("https://careers.example/1".to_string()),
        title: "Forward Deployed Engineer".to_string(),
        location_text: "Pune, India".to_string(),
        description: "You build agents with customers. Pay is $150,000 a year.".to_string(),
        posted_at: Some(NOW - DAY),
        ..Posting::default()
    }
}

#[test]
fn a_sound_posting_has_no_flag() {
    assert_eq!(trust_flags(&sound(), NOW), Vec::<String>::new());
    let pasted = Posting {
        url: None,
        ..sound()
    };
    assert_eq!(trust_flags(&pasted, NOW), Vec::<String>::new());
}

#[test]
fn each_warning_sign_gets_its_flag_and_all_of_them_show() {
    let long = "Engineer ".repeat(14);
    let fits = "é".repeat(120);
    for (posting, flags) in [
        (
            Posting {
                url: Some("http://careers.example/1".to_string()),
                ..sound()
            },
            vec!["insecure-url"],
        ),
        (
            Posting {
                url: Some("https://careers.example/1?from=http://old.example".to_string()),
                ..sound()
            },
            vec![],
        ),
        (
            Posting {
                title: "URGENT HIRING".to_string(),
                ..sound()
            },
            vec!["shouty-title"],
        ),
        (
            Posting {
                title: "SRE AI/ML".to_string(),
                ..sound()
            },
            vec!["shouty-title"],
        ),
        (
            Posting {
                title: "AI ML QA".to_string(),
                ..sound()
            },
            vec![],
        ),
        (
            Posting {
                title: "机器学习工程师岗位".to_string(),
                ..sound()
            },
            vec![],
        ),
        (
            Posting {
                title: long,
                ..sound()
            },
            vec!["overlong-title"],
        ),
        (
            Posting {
                title: fits,
                ..sound()
            },
            vec![],
        ),
        (
            Posting {
                location_text: " ".to_string(),
                ..sound()
            },
            vec!["no-location"],
        ),
        (
            Posting {
                posted_at: None,
                ..sound()
            },
            vec!["no-posted-date"],
        ),
        (
            Posting {
                posted_at: Some(NOW - 60 * DAY),
                ..sound()
            },
            vec![],
        ),
        (
            Posting {
                posted_at: Some(NOW - 60 * DAY - 1),
                ..sound()
            },
            vec!["stale-posting"],
        ),
        (
            Posting {
                posted_at: Some(i64::MIN),
                ..sound()
            },
            vec!["stale-posting"],
        ),
        (
            Posting {
                url: Some("http://careers.example/1".to_string()),
                title: "UNPAID INTERNSHIP".to_string(),
                location_text: String::new(),
                posted_at: None,
                ..sound()
            },
            vec![
                "insecure-url",
                "red-flag-term:unpaid",
                "shouty-title",
                "no-location",
                "no-posted-date",
            ],
        ),
    ] {
        assert_eq!(trust_flags(&posting, NOW), flags, "{}", posting.title);
    }
}

#[test]
fn a_red_flag_term_is_found_as_whole_words_in_the_title_or_the_text() {
    for (description, term) in [
        ("This is an unpaid role.", Some("unpaid")),
        (
            "Compensation: equity-only until we raise",
            Some("equity only"),
        ),
        ("Pay is COMMISSION\nONLY.", Some("commission only")),
        ("You work for exposure", Some("for exposure")),
        ("There is no salary", Some("no salary")),
        ("You pay to apply", Some("pay to apply")),
        ("A registration fee of ₹500", Some("registration fee")),
        ("A training fee applies", Some("training fee")),
        ("Work for exposure, unpaid", Some("unpaid")),
        ("We offer unpaid leave and unpaid time off", None),
        ("Paid and unpaid parental leave, unpaid sick days", None),
        (
            "Unpaid leave is offered, but the internship is unpaid",
            Some("unpaid"),
        ),
        ("Build unpaidinvoices.com", None),
        ("We offer 10 unpaid holidays", None),
        ("The role is unpaid, leave your current job", Some("unpaid")),
        ("This is not unpaid", None),
        ("This is not an unpaid role", None),
        ("This is not a registration fee", None),
        ("There is no registration fee", None),
        ("No pay, to apply send a mail", None),
        ("Salary and equity. Only the best apply", None),
    ] {
        let flags = trust_flags(
            &Posting {
                description: description.to_string(),
                ..sound()
            },
            NOW,
        );
        let expected: Vec<String> = term
            .iter()
            .map(|term| format!("red-flag-term:{term}"))
            .collect();
        assert_eq!(flags, expected, "{description}");
    }
    let titled = Posting {
        title: "Sales (commission only)".to_string(),
        description: "This is an unpaid role.".to_string(),
        ..sound()
    };
    assert_eq!(trust_flags(&titled, NOW), ["red-flag-term:commission only"]);
}
