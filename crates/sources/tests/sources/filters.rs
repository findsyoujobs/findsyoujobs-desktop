use findsyoujobs_sources::filters::{
    Filter, Floor, Preferences, WantedTitle, added_words, hidden_by, named,
};
use findsyoujobs_sources::posting::{JobType, Posting, Workplace};
use findsyoujobs_sources::salary::Salary;

const DAY: i64 = 86_400_000;
const NOW: i64 = 1_798_000_000_000;

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(ToString::to_string).collect()
}

fn titles(items: &[&str]) -> Vec<WantedTitle> {
    strings(items).into_iter().map(WantedTitle::new).collect()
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
    hidden_by(posting, preferences, |_| false, NOW)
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
        titles: titles(&["AI Engineer"]),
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
        titles: titles(&["Zookeeper", wanted]),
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
fn every_short_form_and_its_words_keep_the_same_jobs() {
    for (short, words) in [
        ("ae", "account executive"),
        ("ai", "artificial intelligence"),
        ("asst", "assistant"),
        ("ba", "business analyst"),
        ("backend", "back end"),
        ("bdr", "business development representative"),
        ("bi", "business intelligence"),
        ("cfo", "chief financial officer"),
        ("cna", "certified nursing assistant"),
        ("csm", "customer success manager"),
        ("cto", "chief technology officer"),
        ("dba", "database administrator"),
        ("dev", "developer"),
        ("dev", "development"),
        ("devops", "dev ops"),
        ("eng", "engineer"),
        ("eng", "engineering"),
        ("engr", "engineer"),
        ("fde", "forward deployed engineer"),
        ("forklift", "fork lift"),
        ("forward deployment", "forward deployed"),
        ("frontend", "front end"),
        ("fullstack", "full stack"),
        ("genai", "generative ai"),
        ("gtm", "go to market"),
        ("hr", "human resources"),
        ("it", "information technology"),
        ("i.t.", "information technology"),
        ("jr", "junior"),
        ("jr.", "junior"),
        ("math", "mathematics"),
        ("mfg", "manufacturing"),
        ("mgr", "manager"),
        ("ml", "machine learning"),
        ("mle", "machine learning engineer"),
        ("nodejs", "node.js"),
        ("np", "nurse practitioner"),
        ("ops", "operations"),
        ("pm", "product manager"),
        ("pm", "program manager"),
        ("pm", "project manager"),
        ("programme", "program"),
        ("qa", "quality assurance"),
        ("q.a.", "quality assurance"),
        ("rep", "representative"),
        ("rn", "registered nurse"),
        ("sde", "software development engineer"),
        ("sde", "software engineer"),
        ("sdet", "software development engineer in test"),
        ("sdr", "sales development representative"),
        ("sr", "senior"),
        ("sr.", "senior"),
        ("sre", "site reliability engineer"),
        ("svp", "senior vice president"),
        ("swe", "software engineer"),
        ("tpm", "technical product manager"),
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
fn a_short_form_inside_a_title_reads_as_its_words() {
    for (wanted, title, passes) in [
        ("PM", "Senior Product Manager, Payments", true),
        ("PM", "Group PM", true),
        ("Product Manager", "Group PM", true),
        ("Technical PM", "Technical Program Manager", true),
        ("PM", "Night Shift Nurse (7 PM - 7 AM)", false),
        ("Product Manager", "Nurse, 7PM to 7AM", false),
        ("PM", "Laboratory Scientist, Oncology (PM Shift)", false),
        ("PM", "Property Accountant", false),
        ("Program Manager", "PM, Payments", true),
        ("Project Manager", "Payments - PM", true),
        ("SDE", "Software Engineer II", true),
        ("SWE", "Sr. Software Engineer", true),
        ("Senior SWE", "Sr. SDE", true),
        ("Jr. Dev", "Junior Web Developer", true),
        ("Web Dev", "Web Developer", true),
        (
            "Business Dev Rep",
            "Business Development Representative",
            true,
        ),
        ("Backend Dev", "Dev Ops Lead, Back-End", false),
        ("DevOps Engineer", "DevSecOps Engineer", true),
        ("Developer", "DevOps Engineer", false),
        ("Developer", "Dev Ops Engineer", false),
        ("ML Engineer", "MLE, Search", true),
        ("QA Tester", "Q.A. Tester", true),
        ("IT Support", "I.T. Support Technician", true),
        ("FDE", "Forward-Deployed AI Engineer", true),
        ("Account Exec", "AE, Mid-Market", false),
        ("AE", "Account Executive, Mid-Market", true),
        ("Ops Manager", "Operations Manager", true),
        ("Manager", "Retail Store Mgr", true),
    ] {
        assert_eq!(keeps_title(title, wanted), passes, "{title} for {wanted}");
    }
}

#[test]
fn a_title_of_nothing_but_short_forms_is_read_at_once() {
    let wanted = ["PM"; 25].join(" SDE ");
    assert!(keeps_title("PM", "PM"));
    assert!(!keeps_title("Product Manager", &wanted));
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

/// A save of the search compares each wanted title with every job.
#[test]
fn a_wanted_title_is_read_1_time_and_not_again_for_each_job() {
    let mut wanted = WantedTitle::new("Pilots, Sr".to_string());
    assert_eq!(wanted.readings, [["pilot", "senior"]]);
    wanted.readings = vec![vec!["baker".to_string()]];
    let wanted = [wanted];
    assert_eq!(named("Baker", &wanted), [true]);
    assert_eq!(named("Senior Pilot", &wanted), [false]);
}

#[test]
fn a_job_elsewhere_is_hidden_and_only_a_job_that_passes_the_rest_is_asked_about() {
    let nothing = Preferences::default();
    assert_eq!(
        hidden_by(&job(), &nothing, |_| true, NOW),
        Some(Filter::Place)
    );
    let another = Preferences {
        titles: titles(&["Zookeeper"]),
        ..Preferences::default()
    };
    let mut is_asked = false;
    let is_elsewhere = |_: &Posting| {
        is_asked = true;
        true
    };
    assert_eq!(
        hidden_by(&job(), &another, is_elsewhere, NOW),
        Some(Filter::Title)
    );
    assert!(!is_asked);
}

#[test]
fn r6_27_a_title_is_as_close_as_the_words_it_adds_to_the_wanted_title_that_it_names_best() {
    let wanted = titles(&[
        "Backend Engineer",
        "Data Engineer",
        "Senior Payments Engineer",
    ]);
    for (title, added) in [
        ("Backend Engineer", Some(0)),
        ("Back-End Engineers", Some(0)),
        ("Engineer, Backend", Some(0)),
        ("Staff Backend Engineer", Some(1)),
        ("Backend Engineer II, Ledger (Remote)", Some(3)),
        ("Senior Data Payments Engineer", Some(1)),
        ("Product Designer", None),
    ] {
        assert_eq!(added_words(title, &wanted), added, "{title}");
    }
    assert_eq!(added_words("Backend Engineer", &[]), None);
}
