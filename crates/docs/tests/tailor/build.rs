use findsyoujobs_docs::{FindingCode, Master};

use crate::{Outcome, RESUME, built, codes, count, fixtures, master, pick};

#[test]
fn a_model_reads_every_line_it_can_choose_and_no_contact() -> Outcome {
    assert_eq!(
        master(RESUME)?.numbered(),
        "\
## Summary
[1] (1) Backend engineer with 6 years in payments. (2) Built ledgers that settle 4M transfers a day. (3) Mentors 3 engineers.
## Experience
(always there) Senior engineer, Kelpie Pay, 2021 - Present
[2] Moved 40 services to Kafka with no lost message
[3] (1) Cut the nightly run from 6 h to 40 min. (2) It now ends before the bank opens.
[4] Helped the platform team move to Kubernetes
(always there) Engineer, Brightwater, 2018 - 2021
[5] Wrote the refunds service in Go
[6] Reported to the CTO
## Education
(always there) B.Tech Computer Science, COEP, 2018
## Skills
[7] **Languages:** (1) Go (2) Python (3) SQL (Postgres, MySQL)
[8] **Data:** (1) PostgreSQL (2) Kafka (3) Redis
## Interests
[9] Trail running
"
    );
    Ok(())
}

#[test]
fn picked_lines_come_in_the_order_asked_under_their_own_job() -> Outcome {
    let picks = [
        pick(8, &[2, 1]),
        pick(5, &[]),
        pick(4, &[]),
        pick(3, &[1]),
        pick(1, &[2, 3]),
    ];
    let tailored = built(&master(RESUME)?, &picks, "We run Postgres and Kafka.")?;
    assert_eq!(
        tailored,
        "\
# Asha Verma
asha@example.com | +91 98765 43210 | Pune, India

## Skills

**Data:** Kafka, Postgres

## Experience

**Senior engineer, Kelpie Pay, 2021 - Present**

- Helped the platform team move to Kubernetes
- Cut the nightly run from 6 h to 40 min.

**Engineer, Brightwater, 2018 - 2021**

- Wrote the refunds service in Go

## Education

B.Tech Computer Science, COEP, 2018

## Summary

Built ledgers that settle 4M transfers a day. Mentors 3 engineers.
"
    );
    Ok(())
}

#[test]
fn a_skill_keeps_its_own_name_when_the_posting_uses_it_too() -> Outcome {
    let resume = master(RESUME)?;
    for posting in ["PostgreSQL, also called Postgres", "PostgresPlus", ""] {
        let tailored = built(&resume, &[pick(8, &[])], posting)?;
        assert!(
            tailored.contains("PostgreSQL, Kafka, Redis"),
            "{posting}: {tailored}"
        );
    }
    Ok(())
}

#[test]
fn picks_the_resume_cannot_meet_are_named() -> Outcome {
    let resume = master(RESUME)?;
    let wrong = |picks: &[_]| codes(&resume.tailored(picks, "").err().unwrap_or_default());
    assert_eq!(wrong(&[]), [FindingCode::NothingPicked]);
    assert_eq!(wrong(&[pick(0, &[])]), [FindingCode::UnknownLine]);
    assert_eq!(wrong(&[pick(10, &[])]), [FindingCode::UnknownLine]);
    assert_eq!(
        wrong(&[pick(2, &[]), pick(2, &[])]),
        [FindingCode::LineTwice]
    );
    assert_eq!(wrong(&[pick(2, &[1])]), [FindingCode::UnknownPart]);
    assert_eq!(wrong(&[pick(8, &[0])]), [FindingCode::UnknownPart]);
    assert_eq!(wrong(&[pick(8, &[1, 1])]), [FindingCode::UnknownPart]);
    assert_eq!(wrong(&[pick(1, &[1, 3])]), [FindingCode::PartsApart]);
    assert_eq!(wrong(&[pick(1, &[2, 1])]), [FindingCode::PartsApart]);
    Ok(())
}

#[test]
fn a_resume_without_sections_cannot_be_chosen_from() -> Outcome {
    for flat in [
        "",
        "# Asha Verma",
        "Asha Verma\n\nI build ledgers.",
        "# Asha\n\n## Contact\n\na@example.com",
    ] {
        assert!(Master::read(flat).is_none(), "{flat}");
    }
    Ok(())
}

#[test]
fn a_line_that_leans_on_another_goes_with_it() -> Outcome {
    let resume = master(
        "# A\n\n## Skills\n\nFamiliar with:\n\nRust, Haskell\n\n## Projects\n\n- Read but did not write:\n  - The compiler\n  - The kernel\n- Wrote a parser\n  in 2 days\n\n## Other\n\n### Learning\n\nPolish\n",
    )?;
    assert_eq!(
        resume.numbered(),
        "## Skills\n[1] Familiar with: / Rust, Haskell\n## Projects\n[2] Read but did not write: - The compiler - The kernel\n[3] Wrote a parser in 2 days\n## Other\n[4] Learning / Polish\n"
    );
    let tailored = built(&resume, &[pick(2, &[]), pick(1, &[])], "")?;
    assert_eq!(
        tailored,
        "# A\n\n## Projects\n\n- Read but did not write:\n  - The compiler\n  - The kernel\n\n## Skills\n\nFamiliar with:\nRust, Haskell\n"
    );
    assert!(resume.check(&tailored).is_empty());
    Ok(())
}

#[test]
fn a_level_or_a_count_of_years_stays_with_its_skill() -> Outcome {
    let resume = master(
        "# A\n\n## Skills\n\nSage 200 · 9 years · Expert\n\nFrench, fluent\n\nJava, five years, Go\n\nPython (basic, 1 course), Go\n",
    )?;
    assert_eq!(
        resume.numbered(),
        "## Skills\n[1] Sage 200 · 9 years · Expert\n[2] French, fluent\n[3] Java, five years, Go\n[4] (1) Python (basic, 1 course) (2) Go\n"
    );
    Ok(())
}

#[test]
fn any_choice_from_any_resume_says_only_what_the_resume_says() -> Outcome {
    let mut seed = 7_usize;
    let mut roll = |below: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963);
        (seed >> 33) % below
    };
    let mut good = 0;
    for (path, text) in fixtures()? {
        let resume = master(&text)?;
        let lines = count(&resume);
        for _ in 0..200 {
            let mut left: Vec<usize> = (1..=lines).collect();
            let picks: Vec<_> = (0..=roll(lines))
                .map(|_| {
                    let parts: &[usize] =
                        [&[][..], &[1], &[2], &[1, 2]][roll(40).saturating_sub(36)];
                    pick(left.swap_remove(roll(left.len())), parts)
                })
                .collect();
            if let Ok(tailored) = resume.tailored(&picks, "Postgres, JS and K8s") {
                good += 1;
                assert_eq!(
                    resume.check(&tailored),
                    [],
                    "{path:?} {picks:?}\n{tailored}"
                );
            }
        }
        let all: Vec<_> = (1..=lines).map(|line| pick(line, &[])).collect();
        let whole = built(&resume, &all, "")?;
        let changes = findsyoujobs_docs::changes(&text, &whole);
        assert_eq!(changes, findsyoujobs_docs::Changes::default(), "{path:?}");
    }
    assert!(good > 300, "only {good} resumes were built");
    Ok(())
}

#[test]
fn a_huge_resume_is_built_in_time() -> Outcome {
    let mut text = "# A\n\n## Projects\n\n".to_owned();
    for line in 0..2_000 {
        text.push_str(&format!("- Shipped part {line} of the plan\n"));
    }
    let resume = master(&text)?;
    assert_eq!(count(&resume), 2_000);
    let all: Vec<_> = (1..=2_000).rev().map(|line| pick(line, &[])).collect();
    let tailored = built(&resume, &all, "")?;
    assert_eq!(resume.check(&tailored), []);
    Ok(())
}
