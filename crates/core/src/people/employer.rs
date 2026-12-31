//! Which company on the site the employer of a job is (`coding-agent/specs/12-linkedin-plugin.md`,
//! R12.13). An ask goes to a person, so the app never guesses it.

use findsyoujobs_mail::company_key;
use findsyoujobs_people::Company as Listed;
use findsyoujobs_store::people::{Company, Employer, Referral};

/// How many companies the question offers when none has the employer's name.
const MOST: usize = 5;

/// What the answer is kept under: the employer's own job board, else its name. The host of a job's link
/// does not tell an employer, because employers share one: Lyft's jobs stand on app.careerpuck.com.
pub(super) fn key(referral: &Referral) -> String {
    match &referral.board_url {
        Some(board) => format!("board:{board}"),
        None => format!("name:{}", company_key(&referral.company).join(" ")),
    }
}

/// What the companies that the site lists for a name say of the employer. The only one with the name is
/// the one. Any other list is a question, and an empty one says that the site does not know the employer.
pub(super) fn read(referral: &Referral, listed: Vec<Listed>, now: i64) -> Option<Employer> {
    let name = company_key(&referral.company);
    let companies = listed.into_iter().map(|one| Company {
        handle: one.handle,
        name: one.name,
        about: one.about,
    });
    let (mut same, mut others): (Vec<_>, Vec<_>) =
        companies.partition(|one| company_key(&one.name) == name);
    others.truncate(MOST);
    let handle = match same.as_slice() {
        [only] => Some(only.handle.clone()),
        _ => None,
    };
    if same.is_empty() {
        same = others;
    }
    (!same.is_empty()).then(|| Employer {
        key: key(referral),
        companies: same,
        picked_at: handle.is_some().then_some(now),
        handle,
    })
}

#[cfg(test)]
mod tests {
    use findsyoujobs_store::applications::Stage;

    use super::*;

    fn at(company: &str, board: Option<&str>) -> Referral {
        Referral {
            application_id: "application".to_owned(),
            job_id: "job".to_owned(),
            title: "Backend Engineer".to_owned(),
            company: company.to_owned(),
            board_url: board.map(str::to_owned),
            place: String::new(),
            score: None,
            stage: Stage::SeekingReferral,
            wanted_at: 0,
            next_page: 1,
            searched_at: None,
            pitch: None,
            ended_at: None,
            is_archived: false,
            is_closed: false,
        }
    }

    fn listed(names: &[&str]) -> Vec<Listed> {
        let one = |name: &&str| Listed {
            handle: name.to_lowercase(),
            name: (*name).to_owned(),
            about: String::new(),
        };
        names.iter().map(one).collect()
    }

    fn names(employer: &Employer) -> Vec<&str> {
        let companies = employer.companies.iter();
        companies.map(|one| one.name.as_str()).collect()
    }

    #[test]
    fn two_employers_never_share_an_answer() {
        let board = |slug: &str| format!("https://boards.greenhouse.io/{slug}");
        let lumen = key(&at("Lumen Health", Some(&board("lumen"))));
        assert_ne!(lumen, key(&at("Lumen Health", Some(&board("lumenhealth")))));
        assert_eq!(lumen, key(&at("Lumen Health, Inc.", Some(&board("lumen")))));
        assert_ne!(lumen, key(&at("Lumen Health", None)));
        assert_eq!(
            key(&at("Lumen Health", None)),
            key(&at("LUMEN HEALTH Ltd.", None))
        );
    }

    #[test]
    fn only_1_company_with_the_name_is_the_employer() {
        let job = at("Lumen Health", None);
        for (site, handle, offered) in [
            (
                &["Lumen Health", "Lumen Labs"][..],
                Some("lumen health"),
                &["Lumen Health"][..],
            ),
            (
                &["Lumen Health", "Lumen Labs", "Lumen Health GmbH"],
                None,
                &["Lumen Health", "Lumen Health GmbH"],
            ),
            (&["Lumen Labs"], None, &["Lumen Labs"]),
            (
                &["A", "B", "C", "D", "E", "F"],
                None,
                &["A", "B", "C", "D", "E"],
            ),
        ] {
            let employer = read(&job, listed(site), 7);
            assert_eq!(employer.as_ref().map(names).as_deref(), Some(offered));
            assert_eq!(
                employer.map(|one| (one.handle, one.picked_at)),
                Some((handle.map(str::to_owned), handle.map(|_| 7)))
            );
        }
        assert_eq!(read(&job, Vec::new(), 7), None);
    }
}
