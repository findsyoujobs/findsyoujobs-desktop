use findsyoujobs_sources::identity::{JobKey, content_hash, fingerprint, is_duplicate};
use serde::Deserialize;

use crate::Checked;

#[derive(Deserialize)]
struct Bench {
    company: String,
    title: String,
    python_fingerprint: i64,
    description: String,
}

fn bench() -> Result<Vec<Bench>, serde_json::Error> {
    serde_json::from_str(include_str!(
        "../../../../fixtures/sources/fingerprints.json"
    ))
}

#[test]
fn the_same_text_pasted_twice_gives_1_hash() {
    let pasted = "Forward Deployed Engineer\n\nYou will build the agent, and ship it.";
    let hash = content_hash(pasted);
    assert_eq!(
        hash.as_deref(),
        Some("ffa53bdee085cad9bf78809cd214ab755e44fb3af257c562989572ada3aced64")
    );
    for same in [
        "forward deployed engineer you will build the agent and ship it",
        "  FORWARD-DEPLOYED ENGINEER: You will build the agent; and ship it!!  ",
        "Forward\u{a0}Deployed\u{2003}Engineer You will build the agent and ship it",
        "Ｆorward Deployed Engineer You will build the agent and ship it",
    ] {
        assert_eq!(content_hash(same), hash, "{same}");
    }
    for other in [
        "Forward Deployed Engineer. You will build agent and ship it",
        "Forward Deployed Engineer. You will build the agent and ship",
        "ForwardDeployed Engineer You will build the agent and ship it",
    ] {
        assert_ne!(content_hash(other), hash, "{other}");
    }
}

#[test]
fn a_text_in_any_script_gets_a_hash_and_an_empty_one_gets_none() {
    assert!(content_hash("フォワードデプロイドエンジニア").is_some());
    assert_ne!(content_hash("مهندس"), content_hash("مطور"));
    assert_eq!(
        content_hash("ENTWICKLER*IN FÜR KÖLN"),
        content_hash("Entwickler in fu\u{308}r Ko\u{308}ln")
    );
    for empty in ["", " \n\t", "--- *** ---"] {
        assert_eq!(content_hash(empty), None);
        assert_eq!(fingerprint(empty), None);
    }
}

#[test]
fn a_fingerprint_equals_the_old_apps_on_8_real_postings() -> Checked {
    let postings = bench()?;
    assert_eq!(postings.len(), 8);
    for posting in postings {
        assert_eq!(
            fingerprint(&posting.description),
            Some(posting.python_fingerprint),
            "{}",
            posting.title
        );
    }
    Ok(())
}

#[test]
fn a_fingerprint_needs_3_words() {
    assert_eq!(fingerprint("AI Engineer"), None);
    assert!(fingerprint("Senior AI Engineer").is_some());
}

#[test]
fn only_a_real_twin_in_the_bench_is_a_duplicate() -> Checked {
    let postings = bench()?;
    let keys: Vec<JobKey> = postings
        .iter()
        .map(|posting| JobKey {
            company: &posting.company,
            title: &posting.title,
            fingerprint: fingerprint(&posting.description),
        })
        .collect();
    let mut twins = Vec::new();
    for (index, first) in keys.iter().enumerate() {
        for second in &keys[index + 1..] {
            assert_eq!(is_duplicate(first, second), is_duplicate(second, first));
            if is_duplicate(first, second) {
                twins.push((first.company, first.title));
            }
        }
    }
    assert_eq!(
        twins,
        [
            ("OneTrust", "Staff Software Engineer"),
            ("Kaseya Careers", "Staff Software Engineer")
        ]
    );
    Ok(())
}

#[test]
fn a_duplicate_agrees_on_58_of_64_bits_and_on_company_and_title() {
    let job = JobKey {
        company: "UiPath, Inc.",
        title: "Senior Engineer (AI)",
        fingerprint: Some(-1),
    };
    let same = JobKey {
        company: "uipath inc",
        title: "senior engineer - AI",
        fingerprint: Some(-1),
    };
    assert!(is_duplicate(&job, &same));
    assert!(is_duplicate(
        &job,
        &JobKey {
            fingerprint: Some(!0b11_1111),
            ..same
        }
    ));
    assert!(!is_duplicate(
        &job,
        &JobKey {
            fingerprint: Some(!0b111_1111),
            ..same
        }
    ));
    assert!(!is_duplicate(
        &job,
        &JobKey {
            title: "Principal Engineer (AI)",
            ..same
        }
    ));
    assert!(!is_duplicate(
        &job,
        &JobKey {
            company: "Globex",
            ..same
        }
    ));
    assert!(!is_duplicate(
        &job,
        &JobKey {
            fingerprint: None,
            ..same
        }
    ));
    let nameless = JobKey { company: "", ..job };
    assert!(!is_duplicate(&nameless, &nameless));
}
