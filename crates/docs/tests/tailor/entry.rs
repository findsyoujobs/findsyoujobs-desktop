use crate::{Outcome, RESUME, count, fixtures, master};

#[test]
fn a_line_stands_under_the_employer_it_is_about() -> Outcome {
    let resume = master(RESUME)?;
    let kelpie = resume.entry(2).ok_or("no line 2")?;
    assert_eq!(
        kelpie.line,
        "Moved 40 services to Kafka with no lost message"
    );
    assert_eq!(kelpie.head, ["Senior engineer, Kelpie Pay, 2021 - Present"]);
    assert_eq!(kelpie.lines.len(), 3);
    let brightwater = resume.entry(5).ok_or("no line 5")?;
    assert_eq!(brightwater.head, ["Engineer, Brightwater, 2018 - 2021"]);
    assert_eq!(
        brightwater.lines,
        ["Wrote the refunds service in Go", "Reported to the CTO"]
    );
    Ok(())
}

#[test]
fn a_line_that_belongs_to_nothing_stands_alone() -> Outcome {
    let resume = master(RESUME)?;
    let skills = resume.entry(8).ok_or("no line 8")?;
    assert_eq!(skills.head, [""; 0]);
    assert_eq!(skills.lines, ["**Data:** PostgreSQL, Kafka, Redis"]);
    assert_eq!(skills.line, skills.lines[0]);
    for number in [0, count(&resume) + 1, usize::MAX] {
        assert_eq!(resume.entry(number), None, "{number}");
    }
    Ok(())
}

#[test]
fn a_second_title_has_the_employer_of_the_heading_over_it() -> Outcome {
    let resume = master(
        "# A\n\n## Experience\n\n### Kelpie Pay\n\n#### Lead, 2021 - Present\n\n- Led 3 people\n\n\
         #### Engineer, 2018 - 2021\n\n- Wrote Go\n\n### Brightwater\n\n#### Intern, 2017\n\n- Wrote C\n\n\
         ## Projects\n\n### Tide tables\n\nA page in Rust\n",
    )?;
    let head = |number| resume.entry(number).map(|entry| entry.head);
    let is = |head: &[&str]| Some(head.iter().map(|line| (*line).to_owned()).collect());
    assert_eq!(head(1), is(&["Kelpie Pay", "Lead, 2021 - Present"]));
    assert_eq!(head(2), is(&["Kelpie Pay", "Engineer, 2018 - 2021"]));
    assert_eq!(head(3), is(&["Brightwater", "Intern, 2017"]));
    assert_eq!(head(4), is(&["Tide tables", "A page in Rust"]));
    let project = resume.entry(4).ok_or("no line 4")?;
    assert_eq!(project.line, "Tide tables, A page in Rust");
    Ok(())
}

#[test]
fn every_numbered_line_of_any_resume_is_in_its_entry() -> Outcome {
    for (path, text) in fixtures()? {
        let resume = master(&text)?;
        for number in 1..=count(&resume) {
            let entry = resume.entry(number).ok_or("a number with no line")?;
            let is_there = entry.lines.contains(&entry.line) || entry.line == entry.head.join(", ");
            assert!(is_there, "{path:?} {entry:?}");
        }
    }
    Ok(())
}
