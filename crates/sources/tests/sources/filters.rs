use findsyoujobs_sources::filters::{Filter, Floor, Places, Preferences, hidden_by};
use findsyoujobs_sources::posting::{JobType, Posting, Workplace};
use findsyoujobs_sources::salary::Salary;

const DAY: i64 = 86_400_000;
const NOW: i64 = 1_798_000_000_000;

const WORLD: &[(&str, &[&str])] = &[
    ("Pune", &["Maharashtra", "India"]),
    ("Bengaluru", &["Karnataka", "India"]),
    (
        "Charlotte, NC",
        &["NC", "North Carolina", "US", "USA", "United States"],
    ),
    (
        "Raleigh, NC",
        &["NC", "North Carolina", "US", "USA", "United States"],
    ),
    ("Austin, TX", &["TX", "Texas", "US", "USA", "United States"]),
    (
        "San Francisco, CA",
        &["CA", "California", "US", "USA", "United States"],
    ),
    ("NY", &["US", "USA", "United States"]),
    ("Washington, D.C.", &["D.C.", "US", "USA", "United States"]),
    ("Maharashtra", &["India"]),
    ("CA", &["US", "USA", "United States"]),
    ("TX", &["US", "USA", "United States"]),
    ("India", &["India", "APAC"]),
    ("US", &["United States", "USA"]),
    ("USA", &["United States", "US"]),
    ("United States", &["USA", "US"]),
    ("Germany", &[]),
    ("Berlin", &["Germany"]),
];

fn contains(outer: &str, inner: &str) -> Option<bool> {
    let known = |name: &str| {
        WORLD
            .iter()
            .any(|(place, around)| *place == name || around.contains(&name))
    };
    if outer == inner {
        return Some(true);
    }
    let around = WORLD
        .iter()
        .find(|(place, _)| *place == inner)
        .map(|(_, around)| *around)?;
    known(outer).then(|| around.contains(&outer))
}

fn is_region(name: &str) -> bool {
    WORLD.iter().any(|(_, around)| around.contains(&name)) || name == "NY"
}

const INDEX: Places = Places {
    contains: &contains,
    is_region: &is_region,
};

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(ToString::to_string).collect()
}

fn job() -> Posting {
    Posting {
        title: "Senior Forward-Deployed  Engineer".to_string(),
        company: "Metabase".to_string(),
        location_text: "Pune".to_string(),
        workplace: Workplace::Hybrid,
        description: "You build agents in C++ and Python.".to_string(),
        posted_at: Some(NOW - 5 * DAY),
        salary: Some(Salary {
            min: Some(100_000),
            max: Some(150_000),
            currency: Some("USD".to_string()),
        }),
        ..Posting::default()
    }
}

fn verdict(posting: &Posting, preferences: &Preferences) -> Option<Filter> {
    hidden_by(posting, preferences, &INDEX, NOW)
}

#[test]
fn no_preference_hides_nothing() {
    assert_eq!(verdict(&job(), &Preferences::default()), None);
    assert_eq!(verdict(&Posting::default(), &Preferences::default()), None);
}

#[test]
fn a_job_with_nothing_stated_passes_every_filter_but_the_title() {
    let blank = Posting {
        title: "AI Engineer".to_string(),
        ..Posting::default()
    };
    let strict = Preferences {
        titles: strings(&["AI Engineer"]),
        places: strings(&["Pune"]),
        only_remote: true,
        workplaces: vec![Workplace::Remote],
        job_types: vec![JobType::FullTime],
        floor: Some(Floor {
            amount: 1_000_000,
            currency: "USD".to_string(),
        }),
        max_age_days: Some(1),
        excluded_companies: strings(&["Meta"]),
        excluded_keywords: strings(&["clearance"]),
    };
    assert_eq!(verdict(&blank, &strict), None);
}

fn keeps_title(title: &str, wanted: &str) -> bool {
    let posting = Posting {
        title: title.to_string(),
        ..job()
    };
    let preferences = Preferences {
        titles: strings(&["Zookeeper", wanted]),
        ..Preferences::default()
    };
    match verdict(&posting, &preferences) {
        None => true,
        verdict => {
            assert_eq!(verdict, Some(Filter::Title));
            false
        }
    }
}

#[test]
fn a_title_matches_as_whole_words_in_order() {
    for (title, wanted, passes) in [
        (
            "Senior Forward-Deployed  Engineer",
            "forward deployed engineer",
            true,
        ),
        ("Software Engineer, AI", "Software Engineer", true),
        ("Software Test Engineer", "Software Engineer", true),
        ("Software Engineering Manager", "Software Engineer", false),
        ("C++ Developer", "C Developer", false),
        ("C# Developer", "c# developer", true),
        ("Développeur IA", "développeur ia", true),
        ("Engineer", "Software Engineer", false),
        ("Engineer", "  ", false),
    ] {
        assert_eq!(keeps_title(title, wanted), passes, "{title} for {wanted}");
    }
}

#[test]
fn a_wanted_title_keeps_a_job_under_another_spelling_of_it() {
    for (wanted, title) in [
        (
            "AI Engineer (Artificial Intelligence Engineer)",
            "AI Engineer",
        ),
        ("Back End Engineer", "Backend Engineer"),
        ("Full Stack Engineer", "Fullstack Engineer"),
        ("Machine Learning Engineer", "ML Engineer"),
        ("Software Engineer", "Software Development Engineer II"),
        ("Forward Deployed Engineer", "Forward Deployed AI Engineer"),
        ("AI Engineer", "Senior AI Engineer, Platform"),
        ("Back End Engineer", "Back-End Engineer"),
        ("SRE", "Site Reliability Engineer II"),
        (
            "Site Reliability Engineer",
            "Site Reliability Platform Engineer",
        ),
        ("Senior Software Engineer", "Sr. Software Engineer"),
        ("Registered Nurse (Registered Nurse)", "Registered Nurse"),
        ("Manager (Product)", "Manager, Product Analytics"),
        ("(Engineer)", "Engineer"),
        ("Developpeur IA", "Développeur IA"),
    ] {
        assert!(keeps_title(title, wanted), "{title} for {wanted}");
    }
}

#[test]
fn every_short_spelling_and_its_words_keep_the_same_jobs() {
    for (short, words) in [
        ("ai", "artificial intelligence"),
        ("backend", "back end"),
        ("bdr", "business development representative"),
        ("cfo", "chief financial officer"),
        ("cna", "certified nursing assistant"),
        ("devops", "dev ops"),
        ("fde", "forward deployed engineer"),
        ("frontend", "front end"),
        ("fullstack", "full stack"),
        ("gtm", "go to market"),
        ("hr", "human resources"),
        ("it", "information technology"),
        ("jr", "junior"),
        ("ml", "machine learning"),
        ("qa", "quality assurance"),
        ("rn", "registered nurse"),
        ("sde", "software development engineer"),
        ("sdr", "sales development representative"),
        ("sr", "senior"),
        ("sre", "site reliability engineer"),
        ("swe", "software engineer"),
        ("tpm", "technical program manager"),
        ("ui", "user interface"),
        ("ux", "user experience"),
        ("vp", "vice president"),
    ] {
        for (wanted, title) in [(short, words), (words, short)] {
            assert!(keeps_title(title, wanted), "{title} for {wanted}");
        }
    }
}

#[test]
fn a_wanted_title_still_hides_another_job() {
    for (wanted, title) in [
        ("Software Engineer", "Sales Manager"),
        ("Software Engineer", "Software Sales Manager"),
        ("ML Engineer", "Machine Operator"),
        ("Back End Engineer", "Frontend Engineer"),
        ("AI Engineer (Artificial Intelligence Engineer)", "Engineer"),
        ("Manager (Product)", "Sales Manager"),
        ("Engineer (Software)", "Mechanical Engineer"),
        ("(Senior) Engineer", "Engineer"),
    ] {
        assert!(!keeps_title(title, wanted), "{title} for {wanted}");
    }
}

#[test]
fn a_plural_keeps_the_jobs_of_its_singular_and_the_other_way_round() {
    for (one, other, passes) in [
        ("Electrician", "Electricians Wanted", true),
        ("Solutions Architect", "Senior Solution Architect", true),
        ("Operations Manager", "Manager, Business Operation", true),
        ("Cook", "Line Cooks", true),
        ("Clas", "Class", false),
        ("IO Engineer", "iOS Engineer", false),
    ] {
        assert_eq!(keeps_title(other, one), passes, "{other} for {one}");
    }
    assert!(keeps_title("Solution Architect", "Solutions Architects"));
}

#[test]
fn a_title_may_name_the_kind_of_job_after_the_job() {
    for (wanted, title, passes) in [
        ("Software Engineer", "Engineer, Software", true),
        (
            "Backend Engineer",
            "Senior Software Engineer, Backend",
            true,
        ),
        ("Backend Engineer", "Software Engineer II - Backend", true),
        (
            "Backend Engineer",
            "Software Engineer \u{2013} Back-End",
            true,
        ),
        ("Backend Engineer", "Software Engineer- Backend", true),
        ("Backend Engineer", "Software Engineer (Backend)", true),
        (
            "Backend Engineer",
            "Engineer [Payments], Backend (Berlin)",
            true,
        ),
        ("Engineering Manager", "Manager, Engineering", true),
        ("Engineering Manager", "Manager, Software Engineering", true),
        ("Senior Data Engineer", "Engineer, Senior Data", true),
        ("AI Engineer", "Product Engineer - AI Finance", false),
        ("Sales Manager", "Manager, Sales Development", false),
        ("Backend Engineer", "Engineer Backend", false),
        ("Backend Engineer", "Backend, Android", false),
        ("Backend Engineer", "Manager, Backend", false),
        ("Sales Engineer", "Engineer, Pre-Sales Support", false),
        ("Engineer", "Manager, Engineering", false),
    ] {
        assert_eq!(keeps_title(title, wanted), passes, "{title} for {wanted}");
    }
}

#[test]
fn a_skipped_company_and_a_skipped_word_hide_a_job() {
    let skip = |companies: &[&str], keywords: &[&str]| Preferences {
        excluded_companies: strings(companies),
        excluded_keywords: strings(keywords),
        ..Preferences::default()
    };
    assert_eq!(verdict(&job(), &skip(&["Meta", ""], &[])), None);
    assert_eq!(
        verdict(&job(), &skip(&["METABASE"], &[])),
        Some(Filter::Company)
    );
    let platforms = Posting {
        company: "Meta Platforms, Inc.".to_string(),
        ..job()
    };
    assert_eq!(
        verdict(&platforms, &skip(&["Meta"], &[])),
        Some(Filter::Company)
    );
    assert_eq!(verdict(&job(), &skip(&[], &["c", "", "rust"])), None);
    assert_eq!(verdict(&job(), &skip(&[], &["c++"])), Some(Filter::Keyword));
    assert_eq!(
        verdict(&job(), &skip(&[], &["BUILD agents"])),
        Some(Filter::Keyword)
    );
    assert_eq!(
        verdict(&job(), &skip(&[], &["forward deployed"])),
        Some(Filter::Keyword)
    );
}

#[test]
fn a_stated_workplace_must_be_wanted() {
    let preferences = Preferences {
        workplaces: vec![Workplace::Remote, Workplace::Hybrid],
        ..Preferences::default()
    };
    for (workplace, expected) in [
        (Workplace::Remote, None),
        (Workplace::Hybrid, None),
        (Workplace::Onsite, Some(Filter::Workplace)),
        (Workplace::Unknown, None),
    ] {
        assert_eq!(
            verdict(&Posting { workplace, ..job() }, &preferences),
            expected,
            "{workplace:?}"
        );
    }
}

#[test]
fn a_stated_job_type_must_be_wanted_and_1_of_several_is_enough() {
    use JobType::{Contract, FullTime, PartTime};
    for (named, wanted, passes) in [
        (vec![FullTime], vec![FullTime, Contract], true),
        (vec![PartTime], vec![FullTime, Contract], false),
        (vec![FullTime, PartTime], vec![PartTime], true),
        (vec![], vec![Contract], true),
        (vec![PartTime], vec![], true),
    ] {
        let posting = Posting {
            job_types: named.clone(),
            ..job()
        };
        let preferences = Preferences {
            job_types: wanted.clone(),
            ..Preferences::default()
        };
        let expected = (!passes).then_some(Filter::JobType);
        assert_eq!(
            verdict(&posting, &preferences),
            expected,
            "{named:?} {wanted:?}"
        );
    }
}

#[test]
fn a_remote_job_in_the_state_around_a_wanted_city_passes() {
    let remote = |place: &str| Posting {
        location_text: format!("Remote, {place}"),
        workplace: Workplace::Remote,
        ..job()
    };
    let preferences = Preferences {
        places: strings(&["Austin, TX"]),
        ..Preferences::default()
    };
    assert_eq!(verdict(&remote("TX"), &preferences), None);
    assert_eq!(verdict(&remote("India"), &preferences), Some(Filter::Place));
}

#[test]
fn only_a_stated_maximum_under_the_floor_in_the_same_currency_hides_a_job() {
    let floor = Preferences {
        floor: Some(Floor {
            amount: 150_000,
            currency: "USD".to_string(),
        }),
        ..Preferences::default()
    };
    let usd = Some("USD".to_string());
    let rows = [
        (
            Some(Salary {
                min: Some(100_000),
                max: Some(150_000),
                currency: usd.clone(),
            }),
            None,
        ),
        (
            Some(Salary {
                min: Some(100_000),
                max: Some(149_999),
                currency: usd.clone(),
            }),
            Some(Filter::Salary),
        ),
        (
            Some(Salary {
                min: None,
                max: Some(149_999),
                currency: usd.clone(),
            }),
            Some(Filter::Salary),
        ),
        (
            Some(Salary {
                min: Some(100_000),
                max: None,
                currency: usd,
            }),
            None,
        ),
        (
            Some(Salary {
                min: Some(100_000),
                max: Some(149_999),
                currency: Some("usd".to_string()),
            }),
            Some(Filter::Salary),
        ),
        (
            Some(Salary {
                min: Some(1),
                max: Some(2),
                currency: Some("INR".to_string()),
            }),
            None,
        ),
        (
            Some(Salary {
                min: Some(1),
                max: Some(2),
                currency: None,
            }),
            None,
        ),
        (None, None),
    ];
    for (row, (salary, expected)) in rows.into_iter().enumerate() {
        let posting = Posting { salary, ..job() };
        assert_eq!(verdict(&posting, &floor), expected, "row {row}");
    }
}

#[test]
fn a_job_older_than_the_limit_is_hidden() {
    let week = Preferences {
        max_age_days: Some(7),
        ..Preferences::default()
    };
    for (posted_at, expected) in [
        (Some(NOW), None),
        (Some(NOW + DAY), None),
        (Some(NOW - 7 * DAY), None),
        (Some(NOW - 7 * DAY - 1), Some(Filter::Age)),
        (Some(i64::MIN), Some(Filter::Age)),
        (None, None),
    ] {
        assert_eq!(
            verdict(&Posting { posted_at, ..job() }, &week),
            expected,
            "{posted_at:?}"
        );
    }
}

#[test]
fn a_job_passes_when_1_of_its_places_may_be_a_wanted_one() {
    let wanted = Preferences {
        places: strings(&["Maharashtra", "Germany"]),
        ..Preferences::default()
    };
    for (location, expected) in [
        ("Pune", None),
        ("Maharashtra", None),
        ("Bengaluru", Some(Filter::Place)),
        ("India", None),
        ("San Francisco, CA", Some(Filter::Place)),
        ("San Francisco, CA; Berlin", None),
        ("San Francisco, CA | Bengaluru", Some(Filter::Place)),
        ("Bengaluru or Pune", None),
        ("Bengaluru / Pune", None),
        ("Hybrid - Bengaluru", Some(Filter::Place)),
        ("Hybrid, Pune", None),
        ("Bengaluru, Pune", None),
        ("Atlantis", None),
        ("", None),
        (" ; ", None),
    ] {
        let posting = Posting {
            location_text: location.to_string(),
            ..job()
        };
        assert_eq!(verdict(&posting, &wanted), expected, "{location}");
    }
}

#[test]
fn a_city_decides_before_the_region_written_after_it() {
    const HIDDEN: Option<Filter> = Some(Filter::Place);
    for (location, wanted, expected) in [
        ("Pune, India", "Germany", HIDDEN),
        ("Pune, India", "Maharashtra", None),
        ("Pune, India", "India", None),
        ("Pune, Maharashtra, India", "Germany", HIDDEN),
        ("Pune, Maharashtra, India", "Pune", None),
        ("Berlin, Germany", "Pune", HIDDEN),
        ("Bengaluru, India", "Pune", HIDDEN),
        ("Bengaluru, Pune", "Germany", HIDDEN),
        ("Bengaluru, Berlin", "Pune", HIDDEN),
        ("Bengaluru, Berlin", "Germany", None),
        ("India, Berlin", "Pune", None),
        ("Bengaluru; India", "Pune", None),
        ("Bengaluru; Germany", "Pune", HIDDEN),
        ("Atlantis, India", "Germany", HIDDEN),
        ("Atlantis, India", "Pune", None),
        ("Atlantis, Narnia", "Pune", None),
        ("Whitefield, Bengaluru, India", "Pune", HIDDEN),
        ("Whitefield; Bengaluru", "Pune", None),
        ("Pune, Germany", "Pune", None),
        ("Pune - India", "Germany", HIDDEN),
        ("Pune \u{2013} India", "Germany", HIDDEN),
        ("Pune \u{2014} India", "Germany", HIDDEN),
        ("Bengaluru - India", "Pune", HIDDEN),
        ("Bengaluru - Karnataka - India", "Pune", HIDDEN),
        ("Pune-India", "Germany", None),
        ("Pune (India)", "Germany", HIDDEN),
        ("Pune (India)", "Pune", None),
        ("Pune [India]", "Germany", HIDDEN),
        ("Pune: India", "Germany", HIDDEN),
        ("Berlin (Germany)", "Pune", HIDDEN),
        ("Berlin, Germany.", "Pune", HIDDEN),
        ("Pune, India.", "Germany", HIDDEN),
        ("San Francisco, CA.", "Pune", HIDDEN),
        ("Washington, D.C.", "Pune", HIDDEN),
        ("Washington, D.C.", "United States", None),
        ("United States", "Pune", HIDDEN),
        ("San Francisco, CA", "Pune", HIDDEN),
        ("San Francisco, CA", "California", None),
    ] {
        let posting = Posting {
            location_text: location.to_string(),
            ..job()
        };
        let preferences = Preferences {
            places: strings(&[wanted]),
            ..Preferences::default()
        };
        assert_eq!(
            verdict(&posting, &preferences),
            expected,
            "{location} for {wanted}"
        );
    }
}

#[test]
fn each_mark_between_2_places_parts_them() {
    let pune = Preferences {
        places: strings(&["Pune"]),
        ..Preferences::default()
    };
    for location in [
        "Bengaluru | Berlin",
        "Bengaluru; Berlin",
        "Bengaluru / Berlin",
        "Bengaluru\nBerlin",
        "Bengaluru or Berlin",
        "Bengaluru OR Berlin",
        "Remote-Friendly Bengaluru",
        "Bengaluru (Travel Required)",
    ] {
        let posting = Posting {
            location_text: location.to_string(),
            ..job()
        };
        assert_eq!(verdict(&posting, &pune), Some(Filter::Place), "{location}");
    }
}

#[test]
fn a_remote_job_passes_when_its_place_is_a_wanted_one() {
    for (location, wanted, expected) in [
        ("Remote", "Pune", None),
        ("Remote, Worldwide", "Pune", None),
        ("Remote, Worldwide or India", "Germany", None),
        ("Anywhere (100% remote)", "Pune", None),
        ("Remote (Travel Required)", "Pune", None),
        ("", "Pune", None),
        ("Remote - USA only", "Pune", Some(Filter::Place)),
        ("Remote - USA only", "United States", None),
        ("Remote (US)", "Austin, TX", None),
        ("Remote within India", "Bengaluru", None),
        ("Remote in TX, CA, NY", "Austin, TX", None),
        ("Remote in CA, NY", "Austin, TX", Some(Filter::Place)),
        ("Remote in CA, NY", "United States", None),
        ("Remote - CA; Remote - TX", "Austin, TX", None),
        ("Remote - APAC", "India", None),
        ("Remote - EMEA", "Pune", None),
        ("Charlotte, NC", "North Carolina", None),
        ("Charlotte, NC", "Pune", Some(Filter::Place)),
        ("Remote anywhere in India", "Germany", Some(Filter::Place)),
        ("Pune, India", "Germany", Some(Filter::Place)),
        ("Atlantis, India", "Pune", None),
        ("Atlantis, India", "Germany", Some(Filter::Place)),
    ] {
        let posting = Posting {
            location_text: location.to_string(),
            workplace: Workplace::Remote,
            ..job()
        };
        let preferences = Preferences {
            places: strings(&[wanted]),
            ..Preferences::default()
        };
        assert_eq!(
            verdict(&posting, &preferences),
            expected,
            "{location} for {wanted}"
        );
    }
}

#[test]
fn remote_work_with_no_place_keeps_every_remote_job_and_no_job_elsewhere() {
    let preferences = Preferences {
        only_remote: true,
        ..Preferences::default()
    };
    for (location, workplace, expected) in [
        ("Remote - USA only", Workplace::Remote, None),
        ("Pune, India", Workplace::Remote, None),
        ("Pune, India", Workplace::Hybrid, Some(Filter::Place)),
        ("Pune, India", Workplace::Unknown, Some(Filter::Place)),
        ("", Workplace::Unknown, None),
    ] {
        let posting = Posting {
            location_text: location.to_string(),
            workplace,
            ..job()
        };
        assert_eq!(
            verdict(&posting, &preferences),
            expected,
            "{location} {workplace:?}"
        );
    }
}
