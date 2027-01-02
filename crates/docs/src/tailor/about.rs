//! What a resume says of the person: how to reach them, and the head of each job and each degree.

use super::degree::names_a_degree;
use super::outline::{EDUCATION, Group, Outline, bare, lines, name};
use crate::check::{JOB_SECTIONS, has_email, has_phone, is_dated};

/// The facts of a resume that a form asks for. Each text stands in the resume as it is here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    pub name: Option<String>,
    pub email: Option<String>,
    /// With its spaces, such as "+91 98765 43210".
    pub phone: Option<String>,
    pub links: Vec<String>,
    /// What else the contact lines hold, such as "Pune, India".
    pub rest: Vec<String>,
    /// The lines that name each job, the employer, the title and the dates among them, in the
    /// resume's order.
    pub jobs: Vec<String>,
    /// The same for each degree. Each starts with the line that holds its dates, if that line names it too.
    pub degrees: Vec<String>,
}

/// Reads the facts out of a resume.
pub fn about(markdown: &str) -> About {
    let outline = Outline::read(markdown);
    let header = match &outline {
        Some(outline) => outline.header.clone(),
        None => lines(markdown),
    };
    let name = name(markdown);
    let mut about = About::default();
    let parts = header
        .iter()
        .filter(|line| Some(bare(line)) != name.as_deref())
        .flat_map(|line| line.split(['|', '•', '·', '\n']))
        .map(plain)
        .filter(|part| !part.is_empty());
    for part in parts {
        let last = part.split([' ', '(', ')']).next_back().unwrap_or_default();
        if has_email(&part) {
            let word = part.split_whitespace().find(|word| word.contains('@'));
            about.email = about.email.or(word.map(str::to_owned));
        } else if part.contains("://") || is_address(last) {
            about.links.push(last.to_owned());
        } else if has_phone(&part) {
            let number =
                part.trim_start_matches(|c: char| !c.is_ascii_digit() && !"+(".contains(c));
            about.phone = about.phone.or(Some(number.to_owned()));
        } else {
            about.rest.push(part);
        }
    }
    about.name = name;
    for section in outline.iter().flat_map(|outline| &outline.sections) {
        let title = bare(&section.title).to_lowercase();
        if EDUCATION.iter().any(|word| title.contains(word)) {
            about
                .degrees
                .extend(section.groups.iter().flat_map(degrees));
        } else if JOB_SECTIONS.iter().any(|word| title.contains(word)) {
            let heads = section.groups.iter().map(|group| head(&group.head));
            about.jobs.extend(heads.filter(|head| !head.is_empty()));
        }
    }
    if about.degrees.iter().any(|entry| names_a_degree(entry)) {
        about.degrees.retain(|entry| names_a_degree(entry));
    }
    about
}

fn head(lines: &[String]) -> String {
    let lines: Vec<String> = lines.iter().map(|line| plain(line)).collect();
    lines.join(", ")
}

/// The degrees of 1 part of an education section. Nothing marks where the next degree starts, so each line that
/// names a degree starts one. If a line stands above the first, such as its school, so does one above each other.
/// A heading starts one too.
fn degrees(group: &Group) -> Vec<String> {
    let items: Vec<String> = group.lines.iter().map(|line| line.text.clone()).collect();
    let is_list = group.head.is_empty();
    let lines = if is_list { &items } else { &group.head };
    let named = (0..lines.len()).filter(|at| names_a_degree(&lines[*at]));
    let named: Vec<usize> = named.collect();
    let Some(above) = named.first() else {
        return match is_list {
            true => items.iter().map(|item| plain(item)).collect(),
            false => vec![head(lines)],
        };
    };
    let ends = named.iter().zip(named.iter().skip(1));
    let ends = ends.map(|(at, next)| (next - above).max(at + 1));
    let mut from = 0;
    let parts = named.iter().zip(ends.chain([lines.len()]));
    parts
        .map(|(at, to)| {
            let title = (from..=*at)
                .rev()
                .find(|line| lines[*line].starts_with('#'));
            let top = title.unwrap_or(from);
            let part = degree(&lines[top..to], at - top);
            from = to;
            part
        })
        .collect()
}

/// The lines of 1 degree, with the line that names it first. If that line has no date, and a line above it and a
/// line below it have one, nothing says which is the degree's, so both go.
fn degree(lines: &[String], named: usize) -> String {
    let is_dated = |at: &usize| is_dated(&lines[*at]);
    let (mut above, mut below) = (0..named, named + 1..lines.len());
    let is_unsure =
        !is_dated(&named) && above.any(|at| is_dated(&at)) && below.any(|at| is_dated(&at));
    let others = (0..lines.len()).filter(|at| *at != named && !(is_unsure && is_dated(at)));
    let lines: Vec<String> = [named]
        .into_iter()
        .chain(others)
        .map(|at| lines[at].clone())
        .collect();
    head(&lines)
}

/// A link with no scheme, such as `linkedin.com/in/asha`.
fn is_address(word: &str) -> bool {
    word.split_once('/').is_some_and(|(host, path)| {
        !path.is_empty() && host.contains('.') && !host.starts_with(|c: char| c.is_numeric())
    })
}

/// The text with no marks of Markdown. A link becomes its address.
fn plain(text: &str) -> String {
    let text = match text.split_once("](") {
        Some((_, link)) => link.split(')').next().unwrap_or_default(),
        None => text,
    };
    let text = text.trim_matches(|c: char| c.is_whitespace() || "#<>".contains(c));
    text.replace("**", "").replace('*', "").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resume_gives_the_contact_the_jobs_and_the_degrees() {
        let link = "https://linkedin.com/in/asha";
        let about = about(&format!(
            "# Asha Verma\n\nasha@example.com | Phone: +91 98765 43210 | Pune, India | \
            [LinkedIn]({link}) | github.com/asha\n\n## Experience\n\n\
            **Senior engineer, Brightwater, 2021 - Present**\n\n- Cut the run\n\n\
            ### Engineer, Harbour Bank\n2018 - 2021\n\n- Wrote Go\n\n## Education\n\n\
            B.Tech Computer Science, COEP, 2018\n",
        ));
        assert_eq!(about.name.as_deref(), Some("Asha Verma"));
        assert_eq!(about.email.as_deref(), Some("asha@example.com"));
        assert_eq!(about.phone.as_deref(), Some("+91 98765 43210"));
        assert_eq!(about.links, [link, "github.com/asha"]);
        assert_eq!(about.rest, ["Pune, India"]);
        assert_eq!(
            about.jobs,
            [
                "Senior engineer, Brightwater, 2021 - Present",
                "Engineer, Harbour Bank, 2018 - 2021"
            ]
        );
        assert_eq!(about.degrees, ["B.Tech Computer Science, COEP, 2018"]);
    }

    #[test]
    fn a_resume_with_no_contact_gives_none() {
        let about = about("# Asha\n\n## Education\n\n- B.Sc, COEP, 2018\n- 12th, KV, 2014\n");
        assert_eq!((about.email, about.phone), (None, None));
        assert_eq!(about.degrees, ["B.Sc, COEP, 2018", "12th, KV, 2014"]);
    }

    #[test]
    fn each_degree_of_a_resume_is_an_entry_with_its_own_dates() {
        for (section, degrees) in [
            (
                "**MS Statistics** · **Sep 2014 – May 2016**\n\nUniversity of Harbourtown, US\n\n[Probability, \
                 Sampling]\n\n**BE Civil Engineering** · **Jul 2008 – Apr 2012**\n\nUniversity of Riverbend\n",
                &[
                    "MS Statistics · Sep 2014 – May 2016, University of Harbourtown, US, [Probability, Sampling]",
                    "BE Civil Engineering · Jul 2008 – Apr 2012, University of Riverbend",
                ][..],
            ),
            (
                "University of Harbourtown\nMS Statistics, 2014 - 2016\nDean's List, 2015\nUniversity of \
                 Riverbend\nBE Civil Engineering, 2008 - 2012\n",
                &[
                    "MS Statistics, 2014 - 2016, University of Harbourtown, Dean's List, 2015",
                    "BE Civil Engineering, 2008 - 2012, University of Riverbend",
                ],
            ),
            (
                "PhD Physics, MIT, 2022\nMS Physics, MIT, 2018\nBS Physics, MIT, 2016\n",
                &[
                    "PhD Physics, MIT, 2022",
                    "MS Physics, MIT, 2018",
                    "BS Physics, MIT, 2016",
                ],
            ),
            (
                "Machine learning course, 2021\nMS Physics\nMIT, 2016 - 2018\n",
                &["MS Physics"],
            ),
            (
                "- BE Physics, COEP, 2014\n- GPA 3.9\n- 12th, KV, 2010\n",
                &["BE Physics, COEP, 2014, GPA 3.9", "12th, KV, 2010"],
            ),
            (
                "### Online course\nRobotics, 2021\n\n### MIT\nMS Physics, 2018\n",
                &["MS Physics, 2018, MIT"],
            ),
            (
                "Abitur, Gymnasium Ulm, 2012\n",
                &["Abitur, Gymnasium Ulm, 2012"],
            ),
        ] {
            let about = about(&format!("# Asha\n\n## Education\n\n{section}"));
            assert_eq!(about.degrees, degrees, "{section}");
        }
    }
}
