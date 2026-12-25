//! What a resume says of the person: how to reach them, and the head of each job and each degree.

use super::outline::{EDUCATION, Outline, bare, lines, name};
use crate::check::{JOB_SECTIONS, has_email, has_phone};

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
    /// The same for each degree.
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
        let heads = section.groups.iter().map(|group| {
            let head: Vec<String> = group.head.iter().map(|line| plain(line)).collect();
            head.join(", ")
        });
        let heads = heads.filter(|head| !head.is_empty());
        if EDUCATION.iter().any(|word| title.contains(word)) {
            let items = section.groups.iter().filter(|group| group.head.is_empty());
            let items = items.flat_map(|group| group.lines.iter().map(|line| plain(&line.text)));
            about.degrees.extend(heads.chain(items));
        } else if JOB_SECTIONS.iter().any(|word| title.contains(word)) {
            about.jobs.extend(heads);
        }
    }
    about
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
        let about = about(
            "# Asha Verma\n\nasha@example.com | Phone: +91 98765 43210 | Pune, India | \
            [LinkedIn](https://linkedin.com/in/asha) | github.com/asha\n\n## Experience\n\n\
            **Senior engineer, Brightwater, 2021 - Present**\n\n- Cut the run\n\n\
            ### Engineer, Harbour Bank\n2018 - 2021\n\n- Wrote Go\n\n## Education\n\n\
            B.Tech Computer Science, COEP, 2018\n",
        );
        assert_eq!(about.name.as_deref(), Some("Asha Verma"));
        assert_eq!(about.email.as_deref(), Some("asha@example.com"));
        assert_eq!(about.phone.as_deref(), Some("+91 98765 43210"));
        assert_eq!(
            about.links,
            ["https://linkedin.com/in/asha", "github.com/asha"]
        );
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
}
