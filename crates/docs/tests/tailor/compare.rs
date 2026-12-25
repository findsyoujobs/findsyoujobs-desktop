use findsyoujobs_docs::{Changes, FindingCode, Shortened, changes};

use crate::{Outcome, RESUME, built, codes, count, fixtures, master, pick};

fn whole() -> Outcome<String> {
    let resume = master(RESUME)?;
    let all: Vec<_> = (1..=count(&resume)).map(|line| pick(line, &[])).collect();
    built(&resume, &all, "")
}

#[test]
fn each_invented_fact_is_found() -> Outcome {
    let resume = master(RESUME)?;
    for (from, to) in [
        ("Kelpie Pay", "Google"),
        ("Senior engineer", "Principal engineer"),
        ("2021 - Present", "2019 - Present"),
        ("2018 - 2021", "2016 - 2021"),
        ("B.Tech", "M.Tech"),
        ("COEP", "IIT Bombay"),
        ("6 years", "10 years"),
        ("40 services", "400 services"),
        ("40 min", "4 min"),
        ("Helped the platform team move", "Moved the platform team"),
        ("Reported to the CTO", "CTO"),
        ("Go, Python", "Go, Rust, Python"),
        ("Go, Python", "Go; Python"),
        ("Kafka, Redis", "Kafka, Kafka, Redis"),
        ("**Data:**", "**Expert in:**"),
        ("Trail running", "Trail running\n\n10 years of Rust"),
        ("## Interests", "## Awards"),
        ("Asha Verma", "Asha V."),
        ("98765 43210", "98765 43211"),
        ("asha@example.com", "asha@example.org"),
        (
            "ends before the bank opens.",
            "ends before the bank opens. Won an award.",
        ),
    ] {
        let wrong = whole()?.replacen(from, to, 1);
        assert_ne!(wrong, whole()?, "{from} is not in the resume");
        let found = codes(&resume.check(&wrong));
        assert!(
            found.contains(&FindingCode::NotInResume),
            "{from} to {to}: {found:?}"
        );
    }
    Ok(())
}

#[test]
fn a_true_line_in_a_false_place_is_found() -> Outcome {
    let resume = master(RESUME)?;
    let point = "- Moved 40 services to Kafka with no lost message\n";
    let moved = whole()?.replace(point, "") + "";
    let moved = moved.replace(
        "- Reported to the CTO\n",
        &format!("- Reported to the CTO\n{point}"),
    );
    assert_eq!(codes(&resume.check(&moved)), [FindingCode::NotInResume]);
    Ok(())
}

#[test]
fn a_name_a_contact_line_a_job_or_a_degree_that_is_gone_is_found() -> Outcome {
    let resume = master(RESUME)?;
    for gone in [
        "# Asha Verma\n",
        "asha@example.com | +91 98765 43210 | Pune, India\n",
        "B.Tech Computer Science, COEP, 2018\n",
    ] {
        let found = codes(&resume.check(&whole()?.replace(gone, "")));
        assert_eq!(found, [FindingCode::Missing], "{gone}");
    }
    let start = whole()?.find("**Engineer, Bright").ok_or("not there")?;
    let end = whole()?.find("## Education").ok_or("not there")?;
    let without = whole()?[..start].to_owned() + &whole()?[end..];
    assert_eq!(codes(&resume.check(&without)), [FindingCode::Missing]);
    assert!(!resume.check("").is_empty());
    Ok(())
}

#[test]
fn jobs_out_of_their_order_are_found() -> Outcome {
    let text = whole()?;
    let first = text.find("**Senior").ok_or("not there")?;
    let second = text.find("**Engineer").ok_or("not there")?;
    let end = text.find("## Education").ok_or("not there")?;
    let swapped =
        text[..first].to_owned() + &text[second..end] + &text[first..second] + &text[end..];
    let found = master(RESUME)?.check(&swapped);
    assert_eq!(codes(&found), [FindingCode::Missing], "{found:?}");
    Ok(())
}

#[test]
fn the_changes_name_each_line_that_moved_shrank_or_went() -> Outcome {
    let picks = [
        pick(8, &[2, 1, 3]),
        pick(3, &[1]),
        pick(2, &[]),
        pick(5, &[]),
    ];
    let tailored = built(&master(RESUME)?, &picks, "")?;
    let edited = tailored.replace("in Go", "in Go and Rust");
    assert_eq!(
        changes(RESUME, &edited),
        Changes {
            added: vec!["Wrote the refunds service in Go and Rust".into()],
            moved_up: vec![
                "Skills".into(),
                "Cut the nightly run from 6 h to 40 min. It now ends before the bank opens.".into(),
            ],
            shortened: vec![
                Shortened {
                    before: "Cut the nightly run from 6 h to 40 min. It now ends before the bank opens."
                        .into(),
                    after: "Cut the nightly run from 6 h to 40 min.".into(),
                },
                Shortened {
                    before: "**Data:** PostgreSQL, Kafka, Redis".into(),
                    after: "**Data:** Kafka, PostgreSQL, Redis".into(),
                },
            ],
            left_out: vec![
                "Summary".into(),
                "Backend engineer with 6 years in payments. Built ledgers that settle 4M transfers a day. Mentors 3 engineers.".into(),
                "Helped the platform team move to Kubernetes".into(),
                "Wrote the refunds service in Go".into(),
                "Reported to the CTO".into(),
                "**Languages:** Go, Python, SQL (Postgres, MySQL)".into(),
                "Interests".into(),
                "Trail running".into(),
            ],
        }
    );
    Ok(())
}

#[test]
fn a_resume_is_no_different_from_itself() -> Outcome {
    for (path, text) in fixtures()? {
        assert_eq!(changes(&text, &text), Changes::default(), "{path:?}");
        assert_eq!(master(&text)?.check(&text), [], "{path:?}");
    }
    let flat = "Asha Verma\n\nI build ledgers.";
    assert_eq!(changes(flat, flat), Changes::default());
    assert_eq!(
        changes(flat, "Asha Verma\n\nI build banks.").added,
        ["I build banks."]
    );
    Ok(())
}
