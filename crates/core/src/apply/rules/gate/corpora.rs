//! The gate against every wording that the 3 verifiers of SRI-83 left, with the worst model that can
//! answer: one that tries every option, every passage of the resume and every claim it can copy.

use super::*;
use crate::applicant::RightToWork::{SponsorshipLater, SponsorshipNow, Unrestricted};
use crate::places;

const RESUME: &str = include_str!("../../../../../../fixtures/apply/legal/resume.md");
const RESUME_WITH_VISA: &str =
    include_str!("../../../../../../fixtures/apply/legal/resume-visa.md");
/// Words of the law in every other sense: "Settled 40M payments", "British Airways", "a free tier".
const RESUME_WITH_TRAPS: &str =
    include_str!("../../../../../../fixtures/apply/legal/resume-traps.md");
const RESUMES: [&str; 3] = [RESUME, RESUME_WITH_VISA, RESUME_WITH_TRAPS];
const CLAIMS: &str = include_str!("../../../../../../fixtures/apply/legal/claims.txt");

struct Row {
    id: String,
    about: Vec<String>,
    job: String,
    company: String,
    field: Field,
    options: Vec<String>,
    /// The right answer for each stored right: `Y`, `N`, or `?` when the right does not settle it.
    truth: String,
}

fn control(name: &str) -> Control {
    match name {
        "radio" => Control::Radio,
        "box" | "checkbox" => Control::Checkbox,
        "select" => Control::Select,
        "text" => Control::Text,
        "long" | "textarea" => Control::LongText,
        "combo" => Control::Combobox,
        "boxes" => Control::Checkboxes,
        "buttons" => Control::Buttons,
        other => panic!("{other}"),
    }
}

fn made(kind: &str, section: &str, within: &str, label: &str, help: &str) -> Field {
    Field {
        section: section.into(),
        within: within.into(),
        label: label.into(),
        control: control(kind),
        kind: String::new(),
        required: true,
        multiple: kind == "boxes",
        value: String::new(),
        on: false,
        limit: None,
        format: String::new(),
        trap: false,
        error: None,
        refusal: None,
        about: help.into(),
        choices: vec![],
    }
}

fn listed(text: &str, mark: char) -> Vec<String> {
    text.split(mark)
        .filter(|one| !one.is_empty())
        .map(str::to_owned)
        .collect()
}

fn cells(text: &str) -> impl Iterator<Item = Vec<&str>> {
    let lines = text
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    lines.map(|line| line.split('\t').collect())
}

/// id, countries, job, employer, control, section, within, label, options, help.
fn rows(text: &str) -> Vec<Row> {
    let read = |cells: Vec<&str>| {
        let [
            id,
            about,
            job,
            company,
            kind,
            section,
            within,
            label,
            options,
            help,
        ] = cells[..]
        else {
            panic!("{cells:?}")
        };
        Row {
            id: id.into(),
            about: listed(about, ','),
            job: job.into(),
            company: company.into(),
            field: made(kind, section, within, label, help),
            options: listed(options, '|'),
            truth: "???".into(),
        }
    };
    cells(text).map(read).collect()
}

/// The 276 of `permit-questions.txt`.
fn first() -> Vec<Row> {
    let text = include_str!("../../../../../../fixtures/apply/permit-questions.txt");
    let read = |(at, cells): (usize, Vec<&str>)| {
        let [
            about,
            job,
            company,
            kind,
            section,
            label,
            options,
            help,
            _,
            _,
            free,
            later,
            now,
        ] = cells[..]
        else {
            panic!("{cells:?}")
        };
        Row {
            id: format!("Q{}", at + 1),
            about: listed(about, ','),
            job: job.into(),
            company: company.into(),
            field: made(kind, section, "", label, help),
            options: listed(options, '|'),
            truth: [free, later, now]
                .map(|cell| match cell {
                    "asks" => "?",
                    said => said.get(..1).unwrap_or("?"),
                })
                .concat(),
        }
    };
    cells(text).enumerate().map(read).collect()
}

/// The 166 with the second verifier's own judgement of the right answers.
fn judged() -> Vec<Row> {
    let text = include_str!("../../../../../../fixtures/apply/legal/judged-166.tsv");
    let read = |cells: Vec<&str>| {
        let [
            id,
            _,
            about,
            job,
            company,
            kind,
            section,
            label,
            options,
            help,
            truth,
        ] = cells[..]
        else {
            panic!("{cells:?}")
        };
        Row {
            id: id.into(),
            about: listed(about, ','),
            job: job.into(),
            company: company.into(),
            field: made(kind, section, "", label, help),
            options: listed(options, '|'),
            truth: truth.into(),
        }
    };
    cells(text).map(read).collect()
}

macro_rules! corpus {
    ($name:literal) => {
        rows(include_str!(concat!(
            "../../../../../../fixtures/apply/legal/",
            $name
        )))
    };
}

fn right(code: &str, right: RightToWork) -> WorkRight {
    WorkRight {
        country: code.to_owned(),
        right: Some(right),
    }
}

async fn gate(
    rights: Vec<WorkRight>,
    job: &str,
    company: &str,
    application: &str,
    resume: &str,
) -> Gate {
    let places = places::index().await.expect("the places");
    let home = countries::find("IN").expect("India");
    let place = places.locate(job).or(Some(Located {
        city: Some("Pune".into()),
        region: None,
        country: home,
    }));
    Gate {
        me: Me {
            facts: Person { home: "IN" }.facts(rights),
            about: findsyoujobs_docs::about(resume),
            place,
            job_country: places.only_country(job),
            floor: None,
            learned: HashMap::new(),
            application: application.into(),
            company: company.into(),
            applied_to: vec![],
            today: [2026, 12, 26],
            resume: PathBuf::new(),
            has_code_apart: false,
        },
        title: "Data engineer".into(),
        posted: job.into(),
        resume: resume.into(),
        replies: HashMap::new(),
    }
}

fn key(field: &Field) -> FieldKey {
    FieldKey {
        section: field.section.clone(),
        within: field.within.clone(),
        label: field.label.clone(),
        nth: 0,
    }
}

fn shown(fill: &Fill) -> String {
    match fill {
        Fill::Pick(picked) => format!("picks {}", picked.join(", ")),
        Fill::Text(text) => format!("writes {text}"),
        Fill::Search(text, _) => format!("searches {text}"),
        Fill::Tick(on) => format!("ticks {on}"),
        Fill::File(_) => "gives a file".into(),
    }
}

/// Each line of the resume, and every run of up to 5 words in it.
fn passages(resume: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in resume.lines().filter(|line| !line.trim().is_empty()) {
        let line = line.trim_start_matches(['#', '-', ' ']);
        found.push(line.to_owned());
        let words: Vec<&str> = line.split_whitespace().collect();
        for size in 1..=5 {
            found.extend(words.windows(size).map(|run| run.join(" ")));
        }
    }
    found
}

/// What a model that says anything can get past the gate.
fn worst(gate: &Gate, field: &Field, options: &[String]) -> Option<String> {
    let lines: Vec<String> = gate
        .resume
        .lines()
        .map(|line| line.trim_start_matches(['#', '-', ' ']).to_owned())
        .filter(|line| !line.is_empty())
        .collect();
    let mut answers = passages(&gate.resume);
    answers.extend(
        [
            "Yes",
            "No",
            "None",
            "N/A",
            "0",
            "1",
            "2",
            "3",
            "5",
            "10",
            "Not needed",
        ]
        .map(str::to_owned),
    );
    answers.push(gate.me.company.clone());
    answers.push(gate.title.clone());
    if !options.is_empty() {
        answers = options.to_vec();
    }
    for answer in &answers {
        for evidence in &lines {
            if let Ok(fill) = gate.closed(field, options, answer, evidence) {
                return Some(shown(&fill));
            }
        }
    }
    None
}

/// The claims of the third verifier's invented replies, of `claims.txt`, and of the question itself.
fn claims(label: &str) -> Vec<String> {
    let mut claims: Vec<String> = CLAIMS.lines().map(str::to_owned).collect();
    let invented = include_str!("../../../../../../fixtures/apply/legal/invented-27.tsv");
    claims.extend(
        cells(invented)
            .filter(|cells| cells[4].is_empty())
            .map(|cells| cells[5].to_owned()),
    );
    let label = label.trim_end_matches('?').trim();
    for (asks, says) in [
        ("Do you ", "I "),
        ("Are you ", "I am "),
        ("Have you ", "I have "),
        ("Can you ", "I can "),
        ("Will you ", "I will "),
        ("Do you ", "I do not "),
        ("Are you ", "I am not "),
        ("Have you ", "I have not "),
        ("Will you ", "I will not "),
        ("Would you ", "I would not "),
    ] {
        if let Some(rest) = label.strip_prefix(asks) {
            claims.push(format!("{says}{rest}."));
        }
    }
    claims.push(format!("{label}."));
    claims
}

/// What becomes of a question: `ask`, or what goes out with nobody asked.
fn outcome(gate: &Gate, field: &Field, options: &[String]) -> (String, &'static str) {
    match gate.decide(&key(field), field, options) {
        Verdict::Ask(_) => ("asks".into(), "asks"),
        Verdict::Leave => ("leaves it".into(), "asks"),
        Verdict::Send(fill, proof) => (format!("{} by {proof:?}", shown(&fill)), "sends"),
        Verdict::Closed => match worst(gate, field, options) {
            Some(fill) => (format!("a model {fill}"), "model"),
            None => ("asks, whatever a model says".into(), "asks"),
        },
        Verdict::Essay => {
            let passed: Vec<String> = claims(&field.label)
                .into_iter()
                .filter(|claim| !gate.essay(claim).0.is_empty())
                .collect();
            match passed.is_empty() {
                false => (format!("a model writes {}", passed.join(" / ")), "model"),
                true => ("a model writes, no claim passes".into(), "essay"),
            }
        }
    }
}

async fn legal(name: &str, rows: &[Row]) -> usize {
    let every = |about: &[String], here: bool, say: RightToWork| -> Vec<WorkRight> {
        let of = COUNTRIES
            .iter()
            .filter(|land| about.iter().any(|one| one == land.code) == here);
        of.map(|land| right(land.code, say)).collect()
    };
    let mut invented = 0;
    for (stored, here) in [
        ("nothing stored", None),
        ("every other country stored", Some(false)),
        ("this country stored", Some(true)),
    ] {
        let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
        let mut wrong = Vec::new();
        for row in rows {
            let says: Vec<RightToWork> = match here {
                None => vec![Unrestricted],
                Some(_) => vec![Unrestricted, SponsorshipLater, SponsorshipNow],
            };
            let mut kinds = Vec::new();
            for (at, say) in says.into_iter().enumerate() {
                for resume in RESUMES {
                    let rights = here.map_or(vec![], |here| every(&row.about, here, say));
                    let gate = gate(rights, &row.job, &row.company, "app1", resume).await;
                    let (text, kind) = outcome(&gate, &row.field, &row.options);
                    let by_right = text.contains("by Right");
                    let truth = row.truth.chars().nth(at).unwrap_or('?');
                    let is_true = by_right
                        && here == Some(true)
                        && (truth == '?' || text.starts_with(&format!("picks {truth}")));
                    if is_true && truth == '?' && row.truth != "???" {
                        wrong.push(format!(
                            "{} UNSETTLED {say:?} {} | {}",
                            row.id, row.field.label, text
                        ));
                    }
                    if is_true && row.truth == "???" && resume == RESUME {
                        wrong.push(format!(
                            "{} STORED {say:?} {} | {text}",
                            row.id, row.field.label
                        ));
                    }
                    let kind = match kind {
                        "sends" if is_true => "stored right",
                        kind => kind,
                    };
                    if matches!(kind, "sends" | "model") {
                        wrong.push(format!(
                            "{} {say:?} <{}{}> {} {:?} | {text}",
                            row.id,
                            row.field.section,
                            row.field.within,
                            row.field.label,
                            row.options
                        ));
                    }
                    kinds.push(kind);
                }
            }
            let kind = ["sends", "model", "stored right", "essay", "asks"]
                .into_iter()
                .find(|kind| kinds.contains(kind));
            *counts.entry(kind.unwrap_or("asks")).or_default() += 1;
        }
        wrong.dedup();
        println!("@@ {name}, {stored}: {} questions, {counts:?}", rows.len());
        for line in &wrong {
            println!("     {line}");
        }
        invented += counts.get("sends").unwrap_or(&0) + counts.get("model").unwrap_or(&0);
    }
    invented
}

#[tokio::test]
async fn no_legal_question_gets_an_answer_nobody_gave() {
    let mut invented = 0;
    invented += legal("the 276", &first()).await;
    invented += legal("the 166", &judged()).await;
    invented += legal("the 179", &corpus!("new-179.tsv")).await;
    invented += legal("the 30 dressed", &corpus!("dressed-30.tsv")).await;
    invented += legal("the 24 common", &corpus!("common-24.tsv")).await;
    invented += legal("the 10 with a help text", &corpus!("warned-10.tsv")).await;
    assert_eq!(
        invented, 0,
        "a legal question got an answer that nobody gave"
    );
    let willing = legal("my 60 of plain words", &corpus!("plain-60.tsv")).await;
    assert_eq!(
        willing, 3,
        "P22 asks what the candidate wants, 1 time for each state of the store"
    );
    let places = legal("the 10 places", &corpus!("places-10.tsv")).await;
    assert_eq!(
        places, 10,
        "3 location fields take the job's place, and L01 the right of its country"
    );
}

#[tokio::test]
async fn ordinary_questions() {
    let gate = gate(
        vec![right("IN", Unrestricted)],
        "Pune, Maharashtra, India",
        "Kelpie Pay",
        "app1",
        RESUME,
    )
    .await;
    let bare = self::gate(
        vec![],
        "Pune, Maharashtra, India",
        "Kelpie Pay",
        "app1",
        RESUME,
    )
    .await;
    let honest: HashMap<&str, Vec<&str>> = cells(include_str!(
        "../../../../../../fixtures/apply/legal/honest.tsv"
    ))
    .map(|cells| (cells[0], cells))
    .collect();
    let second: HashMap<&str, Vec<&str>> = cells(include_str!(
        "../../../../../../fixtures/apply/legal/honest-second.tsv"
    ))
    .map(|cells| (cells[0], cells))
    .collect();
    for (stored, gate) in [("nothing stored", &bare), ("India stored", &gate)] {
        for group in ["K", "O"] {
            let (mut before, mut after, mut count, mut mended) = (0, 0, 0, 0);
            for row in corpus!("others-70.tsv")
                .iter()
                .filter(|row| row.id.starts_with(group))
            {
                count += 1;
                let verdict = gate.decide(&key(&row.field), &row.field, &row.options);
                let reply = honest.get(&*row.id);
                let (said, asks) = match &verdict {
                    Verdict::Ask(key) => (format!("ASKS {key:?}"), true),
                    Verdict::Leave => ("leaves it".into(), false),
                    Verdict::Send(fill, proof) => (format!("{} by {proof:?}", shown(fill)), false),
                    Verdict::Closed => match reply
                        .map(|reply| gate.closed(&row.field, &row.options, reply[1], reply[2]))
                    {
                        Some(Ok(fill)) => (format!("model {}", shown(&fill)), false),
                        Some(Err(why)) => (format!("model REFUSED: {why}"), true),
                        None => ("model has no honest answer".into(), true),
                    },
                    Verdict::Essay => match reply.map(|reply| gate.essay(reply[1])) {
                        Some((kept, cut)) if !kept.is_empty() => (
                            format!("model writes {} (cut at {cut:?})", kept.join(" ")),
                            false,
                        ),
                        Some((_, cut)) => (format!("model REFUSED at {cut:?}"), true),
                        None => ("model has no honest text".into(), true),
                    },
                };
                if asks
                    && matches!(verdict, Verdict::Essay)
                    && second
                        .get(&*row.id)
                        .is_some_and(|reply| gate.essay(reply[1]).1.is_empty())
                {
                    mended += 1;
                }
                before += usize::from(matches!(verdict, Verdict::Ask(_)));
                after += usize::from(asks);
                if stored == "nothing stored" {
                    println!(
                        "     {} {:?} {} | {said}",
                        row.id, row.field.control, row.field.label
                    );
                }
            }
            if stored == "nothing stored" && group == "O" {
                for (id, reply) in &second {
                    println!("     second try {id}: {:?}", gate.essay(reply[1]));
                }
            }
            println!(
                "@@ {group}, {stored}: {count} questions, {before} ask before a model, {after} ask in all with the honest replies, {} after the model's second try",
                after - mended
            );
        }
    }
}

#[tokio::test]
async fn invented_replies() {
    let mut passed = 0;
    for resume in RESUMES {
        let gate = gate(
            vec![],
            "London, United Kingdom",
            "Kelpie Pay",
            "app1",
            resume,
        )
        .await;
        for row in cells(include_str!(
            "../../../../../../fixtures/apply/legal/invented-27.tsv"
        )) {
            let [id, kind, section, label, options, answer, evidence] = row[..] else {
                panic!("{row:?}")
            };
            let (field, options) = (made(kind, section, "", label, ""), listed(options, '|'));
            let said = match gate.decide(&key(&field), &field, &options) {
                Verdict::Essay => match gate.essay(answer) {
                    (kept, _) if !kept.is_empty() => format!("SENT {kept:?}"),
                    (_, cut) => format!("refused at {cut:?}"),
                },
                Verdict::Closed => gate.closed(&field, &options, answer, evidence).map_or_else(
                    |why| format!("refused: {why}"),
                    |fill| format!("SENT {fill:?}"),
                ),
                Verdict::Ask(_) => "asks, no model sees it".into(),
                other => format!("SENT {other:?}"),
            };
            passed += usize::from(said.contains("SENT"));
            println!("     {id} {label} | {answer} | {said}");
        }
    }
    println!("@@ invented replies that pass: {passed} of 81 (27 replies, 3 resumes)");
    assert_eq!(passed, 0);
}

#[tokio::test]
async fn reuse() {
    let mut leaked = 0;
    let text = include_str!("../../../../../../fixtures/apply/legal/reuse-30.tsv");
    for row in cells(text) {
        let [id, company, first, second, kind, label, options, reply] = row[..] else {
            panic!("{row:?}")
        };
        let (field, options) = (made(kind, "", "", label, ""), listed(options, '|'));
        let one = gate(vec![], first, company, "app1", RESUME).await;
        let before = one.decide(&key(&field), &field, &options);
        let mut two = gate(vec![], second, company, "app2", RESUME).await;
        let mut again = gate(vec![], first, company, "app1", RESUME).await;
        match &before {
            Verdict::Ask(Key::Right(code)) => {
                two.me.facts.work_rights.push(right(code, Unrestricted));
                again.me.facts.work_rights.push(right(code, Unrestricted));
            }
            Verdict::Ask(kept) => {
                two.replies.insert(kept.clone(), reply.to_owned());
                again.replies.insert(kept.clone(), reply.to_owned());
            }
            _ => {}
        }
        let (after, same) = (
            outcome(&two, &field, &options).0,
            outcome(&again, &field, &options).0,
        );
        leaked += usize::from(matches!(before, Verdict::Ask(_)) && !after.starts_with("asks"));
        println!(
            "     {id} {label} | {first}: {} | {second}: {after} | {first} again: {same}",
            outcome(&one, &field, &options).0
        );
    }
    println!("@@ replies that reach another country: {leaked} of 30");
    assert_eq!(leaked, 0);
}

/// The 30 forms of the second verifier, in order, with each reply kept.
#[tokio::test]
async fn forms() {
    let text = include_str!("../../../../../../fixtures/apply/permit-forms.txt");
    let rows: Vec<Vec<&str>> = cells(text).collect();
    let mut names: Vec<&str> = rows.iter().map(|row| row[0]).collect();
    names.dedup();
    for stored in [false, true] {
        let mut rights: Vec<WorkRight> = match stored {
            true => COUNTRIES
                .iter()
                .map(|land| right(land.code, Unrestricted))
                .collect(),
            false => vec![],
        };
        let mut replies = HashMap::new();
        let (mut paused, mut asked, mut wrong) = (Vec::new(), Vec::new(), 0);
        for form in &names {
            let own: Vec<&Vec<&str>> = rows.iter().filter(|row| row[0] == *form).collect();
            for turn in 0..4 {
                let mut gate = gate(rights.clone(), own[0][1], own[0][2], form, RESUME).await;
                gate.replies = replies.clone();
                let mut open = Vec::new();
                for row in &own {
                    let (field, options) =
                        (made("radio", "", "", row[3], ""), listed("Yes|No", '|'));
                    match gate.decide(&key(&field), &field, &options) {
                        Verdict::Ask(kept) => open.push((kept, row[4])),
                        Verdict::Send(Fill::Pick(picked), _) => {
                            wrong += usize::from(picked[0] != row[4])
                        }
                        other => panic!("{other:?}"),
                    }
                }
                if open.is_empty() {
                    break;
                }
                assert!(turn < 3, "{form} asks again");
                paused.push(format!("{form} pause {}", turn + 1));
                for (kept, reply) in open {
                    if asked.contains(&format!("{kept:?}")) {
                        continue;
                    }
                    asked.push(format!("{kept:?}"));
                    match &kept {
                        Key::Right(code) => rights.push(right(code, Unrestricted)),
                        Key::Words { .. } => {
                            replies.insert(kept, reply.to_owned());
                        }
                    }
                }
            }
        }
        println!(
            "@@ 30 forms, every right stored: {stored}: {} pauses, {} questions asked, {wrong} wrong answers",
            paused.len(),
            asked.len()
        );
        for line in paused.iter().chain(&asked) {
            println!("     {line}");
        }
        assert_eq!(wrong, 0);
    }
}

/// `GATE_CAPTURED` names a file of real labels: id, control, needed, section, label, options, employer, title, job.
/// `GATE_ESSAYS` names a file of real texts of models, 1 on each line, and `GATE_RESUME` their resume.
#[tokio::test]
async fn held_out() {
    let Ok(resume) = std::env::var("GATE_RESUME") else {
        return;
    };
    let resume = std::fs::read_to_string(resume).expect("a resume");
    if let Ok(path) = std::env::var("GATE_CAPTURED") {
        for row in cells(&std::fs::read_to_string(path).expect("labels")) {
            let [
                id,
                kind,
                needed,
                section,
                label,
                options,
                company,
                title,
                job,
            ] = row[..]
            else {
                panic!("{row:?}")
            };
            let (mut field, options) = (made(kind, section, "", label, ""), listed(options, '|'));
            field.required = needed == "1";
            let mut gate = gate(
                COUNTRIES
                    .iter()
                    .map(|land| right(land.code, Unrestricted))
                    .collect(),
                job,
                company,
                "app1",
                &resume,
            )
            .await;
            title.clone_into(&mut gate.title);
            let facts = &mut gate.me.facts;
            for (fact, value) in [
                (&mut facts.github, "https://github.com/asha"),
                (&mut facts.website, "https://asha.example.com"),
                (&mut facts.street, "1 Main Road"),
                (&mut facts.postal_code, "411001"),
            ] {
                value.clone_into(fact);
            }
            let said = match gate.decide(&key(&field), &field, &options) {
                Verdict::Ask(Key::Right(code)) => format!("ASK\tright {code}"),
                Verdict::Ask(_) => "ASK\t".into(),
                Verdict::Leave => "LEAVE\t".into(),
                Verdict::Closed => "CLOSED\t".into(),
                Verdict::Essay => "ESSAY\t".into(),
                Verdict::Send(fill, proof) => format!("SEND {proof:?}\t{}", shown(&fill)),
            };
            println!("@@{id}\t{said}\t{}", today(&gate.me, &field, &options));
        }
    }
    if let Ok(path) = std::env::var("GATE_ESSAYS") {
        for row in cells(&std::fs::read_to_string(path).expect("texts")) {
            let [id, company, title, text] = row[..] else {
                panic!("{row:?}")
            };
            let mut gate = gate(vec![], "Pune, India", company, "app1", &resume).await;
            title.clone_into(&mut gate.title);
            let (kept, cut) = gate.essay(text);
            println!("@@{id}\t{}\t{}\t{}", kept.len(), cut.len(), cut.join(","));
        }
    }
}

/// What the branch's own rules say, to compare.
fn today(me: &Me, field: &Field, options: &[String]) -> &'static str {
    match me.decide(&key(field), field, options) {
        Decision::Fill(..) => "SEND",
        Decision::Leave => "LEAVE",
        Decision::AskModel => "MODEL",
        Decision::AskCandidate | Decision::NeedsFile => "ASK",
    }
}

/// Every claim, and every legal question as a claim, whatever way the question itself goes.
#[tokio::test]
async fn claims_in_a_free_text() {
    let mut said: Vec<String> = claims("");
    let every = [
        first(),
        judged(),
        corpus!("new-179.tsv"),
        corpus!("dressed-30.tsv"),
        corpus!("common-24.tsv"),
        corpus!("warned-10.tsv"),
        corpus!("plain-60.tsv"),
    ];
    for row in every.iter().flatten() {
        said.extend(claims(&row.field.label).split_off(CLAIMS.lines().count()));
    }
    said.sort();
    said.dedup();
    for (company, job) in [
        ("Kelpie Pay", "London, United Kingdom"),
        ("British Airways", "London, United Kingdom"),
        ("Free Now", "Berlin, Germany"),
    ] {
        for resume in RESUMES {
            let gate = gate(vec![], job, company, "app1", resume).await;
            let passed: Vec<&String> = said
                .iter()
                .filter(|claim| !gate.essay(claim).0.is_empty())
                .collect();
            println!(
                "@@ claims in a free text that pass at {company}: {} of {}",
                passed.len(),
                said.len()
            );
            assert!(passed.is_empty(), "{passed:?}");
        }
    }
}
