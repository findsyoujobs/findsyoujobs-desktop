//! A resume built for 1 job holds only what the candidate's own resume says, and draws as a page.

mod build;
mod compare;
mod entry;
mod page;

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use findsyoujobs_docs::{Finding, FindingCode, Master, Pick};

const RESUME: &str = "\
# Asha Verma

asha@example.com | +91 98765 43210 | Pune, India

## Summary

Backend engineer with 6 years in payments. Built ledgers that settle 4M transfers a day. Mentors 3 engineers.

## Experience

**Senior engineer, Kelpie Pay, 2021 - Present**

- Moved 40 services to Kafka with no lost message
- Cut the nightly run from 6 h to 40 min. It now ends before the bank opens.
- Helped the platform team move to Kubernetes

**Engineer, Brightwater, 2018 - 2021**

- Wrote the refunds service in Go
- Reported to the CTO

## Education

B.Tech Computer Science, COEP, 2018

## Skills

**Languages:** Go, Python, SQL (Postgres, MySQL)
**Data:** PostgreSQL, Kafka, Redis

## Interests

Trail running
";

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

fn master(markdown: &str) -> Outcome<Master> {
    Ok(Master::read(markdown).ok_or("the resume has no section")?)
}

fn built(master: &Master, picks: &[Pick], posting: &str) -> Outcome<String> {
    let tailored = master.tailored(picks, posting);
    tailored.map_err(|findings| format!("held back: {findings:?}").into())
}

fn pick(line: usize, parts: &[usize]) -> Pick {
    Pick {
        line,
        parts: parts.to_vec(),
    }
}

fn count(master: &Master) -> usize {
    master
        .numbered()
        .lines()
        .filter(|line| line.starts_with('['))
        .count()
}

fn codes(findings: &[Finding]) -> Vec<FindingCode> {
    findings.iter().map(|finding| finding.code).collect()
}

/// Every fixture resume that is kept as markdown.
fn fixtures() -> Outcome<Vec<(PathBuf, String)>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/resumes");
    let mut found = Vec::new();
    for folder in ["libreoffice", "second"] {
        for entry in fs::read_dir(root.join(folder))? {
            let path = entry?.path();
            if path.extension().is_some_and(|end| end == "md") {
                let text = fs::read_to_string(&path)?;
                found.push((path, text));
            }
        }
    }
    assert!(found.len() >= 6, "only {} fixtures", found.len());
    Ok(found)
}
