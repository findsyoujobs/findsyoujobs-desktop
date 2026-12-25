//! Names that mean the same thing, so a skill can carry the spelling a posting searches for.

const SAME: [&[&str]; 25] = [
    &["PostgreSQL", "Postgres"],
    &["Kubernetes", "K8s"],
    &["JavaScript", "JS"],
    &["TypeScript", "TS"],
    &["Go", "Golang"],
    &["AWS", "Amazon Web Services"],
    &["GCP", "Google Cloud Platform", "Google Cloud"],
    &["Azure", "Microsoft Azure"],
    &["React", "React.js", "ReactJS"],
    &["Node.js", "NodeJS", "Node"],
    &["Vue", "Vue.js", "VueJS"],
    &["Next.js", "NextJS"],
    &["Machine Learning", "ML"],
    &["Natural Language Processing", "NLP"],
    &["Large Language Models", "LLMs"],
    &["Infrastructure as Code", "IaC"],
    &["CI/CD", "Continuous Integration and Delivery"],
    &["MongoDB", "Mongo"],
    &["Elasticsearch", "Elastic Search"],
    &["Kafka", "Apache Kafka"],
    &["Spark", "Apache Spark"],
    &["Airflow", "Apache Airflow"],
    &["SQL Server", "MS SQL", "MSSQL", "Microsoft SQL Server"],
    &["Excel", "Microsoft Excel", "MS Excel"],
    &["PowerPoint", "Microsoft PowerPoint", "MS PowerPoint"],
];

fn names(skill: &str) -> Option<&'static [&'static str]> {
    let is = |name: &&str| name.eq_ignore_ascii_case(skill);
    SAME.into_iter().find(|names| names.iter().any(is))
}

pub(super) fn is_same(one: &str, other: &str) -> bool {
    one == other || names(one).is_some_and(|of| Some(of) == names(other))
}

/// The posting's name for the skill, when the posting has only another name for it.
pub(super) fn spelled_as(skill: &str, posting: &str) -> Option<&'static str> {
    let names = names(skill)?;
    let is_used = |name: &str| {
        posting.match_indices(name).any(|(at, _)| {
            let before = posting[..at].chars().next_back();
            let after = posting[at + name.len()..].chars().next();
            ![before, after]
                .into_iter()
                .flatten()
                .any(char::is_alphanumeric)
        })
    };
    if is_used(skill) {
        return None;
    }
    names.iter().copied().find(|name| is_used(name))
}
