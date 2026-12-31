use std::collections::HashMap;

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

/// Who each line of work was for, as a person reads it off the 6 resumes. Each line is named by its first words.
const WORK: [(&str, &[(&str, &[&str])]); 6] = [
    (
        "desmond-achterberg",
        &[
            (
                "Operations lead, Lakeshore Cold Storage",
                &["Lead 85", "Raised", "Cut", "Planned", "Set up", "Agreed"],
            ),
            (
                "Shift supervisor, Prairie Freight Lines",
                &["Ran the night", "Found why", "Rebuilt", "Wrote", "Trained"],
            ),
            (
                "Lift truck driver, Prairie Freight Lines",
                &["Loaded", "Checked 11", "Taught 2"],
            ),
            (
                "Stock clerk, Calumet Hardware",
                &["Counted", "Moved the stock list", "Packed"],
            ),
        ],
    ),
    (
        "kaveri-nandgiri",
        &[
            ("वरिष्ठ शिक्षिका, मालवा विद्यालय", &["कक्षा 9", "बोर्ड परीक्षा"]),
            ("शिक्षिका, नर्मदा पब्लिक स्कूल", &["विज्ञान मेले"]),
        ],
    ),
    (
        "marguerite-oyelaran",
        &[
            (
                "Payroll manager, Thornbury Mills",
                &["Moved payroll", "Cut manual", "Wrote the overtime"],
            ),
            (
                "Payroll officer, Aire Valley Transport",
                &["Ran weekly", "Recovered"],
            ),
        ],
    ),
    (
        "rukmini-devadhar",
        &[
            (
                "Data engineer, Sahyadri Insights",
                &["Built the pipeline", "Cut the monthly"],
            ),
            (
                "Junior data engineer, Mulshi Analytics",
                &["Moved 60 reports"],
            ),
            ("Analyst, Koregaon Retail", &["Forecast"]),
            ("Intern, Deccan Textile Exchange", &["Wrote the script"]),
            ("Campus lead, Bhima Coding Club", &["Taught Python"]),
        ],
    ),
    (
        "leopold-vance-marchetti",
        &[
            (
                "General manager, Harbourlight Hotel",
                &["Lifted", "Cut staff"],
            ),
            ("Front desk manager, Pinecrest Inn", &["Trained 34"]),
        ],
    ),
    (
        "thaddeus-okonjo-pryce",
        &[
            (
                "Structural engineer, Gower Bridgeworks",
                &["Checked the fatigue", "Wrote the inspection"],
            ),
            ("Graduate engineer, Severnside Rail", &["Drew 120"]),
        ],
    ),
];

#[test]
fn the_number_a_model_reads_beside_a_line_leads_to_the_employer_of_that_line() -> Outcome {
    let mut resumes: HashMap<_, _> = fixtures()?
        .into_iter()
        .filter_map(|(path, text)| Some((path.file_stem()?.to_str()?.to_owned(), text)))
        .collect();
    for (who, work) in WORK {
        let resume = master(&resumes.remove(who).ok_or(who)?)?;
        let numbered = resume.numbered();
        let shown: Vec<_> = numbered
            .lines()
            .filter_map(|line| line.strip_prefix('[')?.split_once("] "))
            .collect();
        for (job, lines) in work {
            for start in *lines {
                let mut there = shown.iter().filter(|(_, line)| line.contains(start));
                let (number, _) = there.next().ok_or(format!("{who} has no {start}"))?;
                let entry = resume.entry(number.parse()?).ok_or("no such number")?;
                assert!(entry.line.starts_with(start), "{who} {number}: {entry:?}");
                let [head] = &entry.head[..] else {
                    return Err(format!("{who} {number}: {entry:?}").into());
                };
                let head = head.trim_start_matches("**");
                assert!(
                    head.starts_with(job),
                    "{who} {number}: {start} is in {head}"
                );
                let is_own = |(line, start): (&String, &&str)| line.starts_with(start);
                assert!(entry.lines.iter().zip(*lines).all(is_own), "{entry:?}");
                assert_eq!(entry.lines.len(), lines.len(), "{who} {number}: {entry:?}");
            }
        }
    }
    assert!(resumes.is_empty(), "nobody read {:?}", resumes.keys());
    Ok(())
}
