//! An invite by the real module and a real Chrome on the recorded profile, with a form that is hand-made
//! (`form.js`), because nobody recorded its page. Its words are those of 15 forms that the lab read: the
//! first one names the person in 1 sentence, and the one with the field for the note names nobody.

use super::chat::{CHAT, NONE, STRANGER, ends};
use super::recorded::{HANDLE, NAME, PAGE, TOP_BAR, answers_after, on, serving};
use super::*;

const FORM: &str = include_str!("form.js");
const NOTE: &str = "Hello w368";
const THEIR_CONNECT: &str =
    "for (const link of document.querySelectorAll('main a[href*=\"recipient=s380\"]')) {
        link.href = '/preload/custom-invite/?vanityName=s356';
        link.textContent = 'Connect';
    }";

fn a_stranger() -> String {
    assert!(PAGE.contains("\u{b7} 1st"));
    PAGE.replace("\u{b7} 1st", "\u{b7} 2nd")
}

struct Seen {
    invites: Vec<String>,
    letters: Vec<String>,
    spent: usize,
    ended: Vec<Value>,
    detail: Option<String>,
    standing: Value,
    why: Value,
}

/// 1 invite to the person of the recorded profile. `then` runs in the page once the form stands open.
async fn invited(notes: u32, then: &str) -> Outcome<Seen> {
    let script = format!(
        "<script>{THEIR_CONNECT}
        document.addEventListener('click', (click) => {{
            if (!click.composedPath().some((node) => node.pathname?.startsWith('/preload/custom-invite'))) return;
            click.preventDefault();
            const open = {FORM};
            const form = open('{NAME}', '{HANDLE}');
            const stranger = ['{STRANGER}', 's901'];
            const after = (letters, change) => {{
                const look = () => {{
                    if (form.note()?.value.length !== letters) return;
                    form.removeEventListener('input', look);
                    change();
                }};
                form.addEventListener('input', look);
            }};
            const after_the_note = (change) => after(10, () => setTimeout(change, 400));
            const in_the_pause = (ms, change) => {{
                const opens = () => setTimeout(change, ms);
                form.querySelector('button').addEventListener('click', opens, {{ once: true }});
            }};
            const for_a_moment = (change, back) => {{
                form.to = stranger[1];
                change();
                setTimeout(back, 300);
            }};
            const named = form.querySelector('p').textContent.replace('{NAME}', stranger[0]);
            const adds = (text) => {{
                const line = Object.assign(document.createElement('p'), {{ textContent: text, className: 'added' }});
                form.append(line);
                return line;
            }};
            const styled = (rules) => document.head.append(Object.assign(document.createElement('style'), {{ textContent: rules }}));
            const turns = (node) => [() => node.classList.add('turned'), () => node.classList.remove('turned')];
            const as_the_mouse = (does, change) => after(10, () => addEventListener(does, change, {{ capture: true, once: true }}));
            {then}
        }}, true)</script>"
    );
    let page = format!("{}{script}", a_stranger());
    let server = serving(page, Some(TOP_BAR.to_owned())).await?;
    let app = on(&server).await?;
    locked(&app.site.budgets)[1].most = notes;
    let people = vec![card(HANDLE, NAME, "Staff Engineer", 2)];
    app.site
        .on("people", Says::Now(Ok(Found::People { people })));
    app.site.on("invite", Says::Real);
    app.start().await?;
    app.stand(&[(NAME, "queued")]).await?;
    let say = |db: &Connection| Ok(db.execute("UPDATE referral_asks SET text = ?", [NOTE])?);
    app.ctx.store.write(say).await?;
    app.seam.run(FIRST);
    let is_over = |list: &Value| !ends(list).is_empty();
    let ended = ends(&app.within(MINUTE, "operations.list", is_over).await?);
    let list = app.call("referrals.list", json!({})).await?;
    let person = &list["jobs"][0]["people"][0];
    let detail = |db: &Connection| {
        let of = "SELECT error_detail FROM operations WHERE kind = 'people_send'";
        Ok(db.query_row(of, [], |row| row.get(0))?)
    };
    let detail = app.ctx.store.read(detail).await?;
    let now = app.ctx.clock.now();
    let spends = app.ctx.store.read(move |db: &_| spends(db, now)).await?;
    let is_invite = |spend: &&Spend| spend.meter == Meter::Invites.name();
    let of = |kind: &str| -> Vec<String> {
        let start = format!("/did/{kind}?to=");
        let seen = server.seen().into_iter();
        seen.filter_map(|one| Some(format!("{}: {}", one.path.strip_prefix(&start)?, one.body)))
            .collect()
    };
    let seen = Seen {
        invites: of("invite"),
        letters: of("letter"),
        spent: spends.iter().filter(is_invite).count(),
        ended,
        detail,
        standing: person["standing"].clone(),
        why: person["not_asked"].clone(),
    };
    app.end().await?;
    Ok(seen)
}

#[tokio::test]
async fn r12_10_an_invite_goes_out_in_the_form_that_named_the_person() -> Outcome {
    for (notes, expected) in [(3, format!("{HANDLE}: {NOTE}")), (0, format!("{HANDLE}: "))] {
        let seen = invited(notes, "").await?;
        assert_eq!(seen.invites, [expected], "{:?}", seen.ended);
        assert_eq!((seen.spent, seen.standing), (1, json!("invite_sent")));
    }
    Ok(())
}

/// What reached anybody in these runs, with 1 line for each run that did not end as it should.
async fn astray(notes: u32, runs: &[&str], ends: (usize, &str)) -> Outcome<Vec<String>> {
    let mut astray = Vec::new();
    for then in runs {
        let seen = invited(notes, then).await?;
        let (spent, standing) = (seen.spent, seen.standing.as_str().unwrap_or(""));
        let others = seen
            .letters
            .iter()
            .filter(|one| !one.starts_with(&format!("{HANDLE}: ")));
        let letters = others.count();
        let is_as_told = (letters, seen.invites.len(), (spent, standing)) == (0, 0, ends);
        if !is_as_told || seen.ended != ["site_changed"] {
            astray.push(format!(
                "{then}: {letters} letters to others, sent {:?}, counted {spent}, {standing}, {:?}",
                seen.invites, seen.ended
            ));
        }
    }
    Ok(astray)
}

#[tokio::test]
async fn r12_10_a_form_that_turns_to_another_person_gets_no_press_and_no_invite() -> Outcome {
    let runs = [
        "form.names(...stranger);",
        "setTimeout(() => form.names(...stranger), 400);",
        "addEventListener('mousemove', () => form.names(...stranger), { capture: true, once: true });",
        "after(3, () => form.names(...stranger));",
        "after_the_note(() => form.names(...stranger));",
        "as_the_mouse('mousemove', () => form.names(...stranger));",
        "after(3, () => { form.remove(); open(...stranger).takes_a_note(); });",
        "after_the_note(() => { form.remove(); open(...stranger).takes_a_note('Hello w368'); });",
        "after_the_note(() => open(...stranger).takes_a_note('Hello w368'));",
        "after_the_note(() => { history.pushState({}, '', '/in/s900/'); form.names('w368 w82', 's900'); });",
    ];
    assert_eq!(astray(3, &runs[1..], (0, "queued")).await?, NONE);
    assert_eq!(astray(3, &runs[..1], (1, "checking")).await?, NONE);
    assert_eq!(astray(0, &runs[1..2], (0, "queued")).await?, NONE);
    let pressed = ["as_the_mouse('pointerdown', () => form.names(...stranger));"];
    assert_eq!(astray(3, &pressed, (1, "checking")).await?, NONE);
    Ok(())
}

#[tokio::test]
async fn r12_10_a_form_that_named_another_person_between_2_looks_gets_no_key_and_no_invite()
-> Outcome {
    let runs = [
        "in_the_pause(0, () => for_a_moment(() => form.names(...stranger), () => form.takes_a_note()));",
        "in_the_pause(300, () => {
            const text = form.querySelector('p').firstChild;
            const before = text.data;
            for_a_moment(() => (text.data = named), () => (text.data = before));
        });",
        "const other = Object.assign(document.createElement('p'), { textContent: named, hidden: true });
        form.append(other);
        in_the_pause(800, () => for_a_moment(() => (other.hidden = false), () => (other.hidden = true)));",
        "after_the_note(() => for_a_moment(() => form.names(...stranger), () => form.takes_a_note('Hello w368')));",
    ];
    assert_eq!(astray(3, &runs, (0, "queued")).await?, NONE);
    Ok(())
}

#[tokio::test]
async fn r12_10_a_form_that_shows_another_name_by_its_style_or_in_a_second_line_gets_no_invite()
-> Outcome {
    let by_a_class =
        "styled('.added { display: none } .turned .added { display: block }'); adds(named);";
    let of_the_body =
        format!("{by_a_class} in_the_pause(300, () => for_a_moment(...turns(document.body)));");
    let of_the_box = format!(
        "{by_a_class} const box = document.createElement('div'); form.replaceWith(box); box.append(form);
        in_the_pause(300, () => for_a_moment(...turns(box)));"
    );
    let after_the_note =
        format!("{by_a_class} after_the_note(() => for_a_moment(...turns(document.body)));");
    let runs = [
        "setTimeout(() => for_a_moment(() => (form.other = adds(named)), () => form.other.remove()), 200);",
        &of_the_body,
        &of_the_box,
        &after_the_note,
        "styled('.added { visibility: hidden } .turned .added { visibility: visible; transition: visibility 0s 0.2s }');
        adds(named);
        in_the_pause(300, () => for_a_moment(...turns(form)));",
        "in_the_pause(300, () => { form.to = stranger[1]; const line = adds(named); queueMicrotask(() => line.remove()); });",
    ];
    assert_eq!(astray(3, &runs, (0, "queued")).await?, NONE);
    assert_eq!(astray(0, &runs[..1], (0, "queued")).await?, NONE);
    Ok(())
}

#[tokio::test]
async fn r12_10_an_unknown_text_in_the_form_ends_that_invite_and_the_run_keeps_the_text() -> Outcome
{
    let text = format!("Invite {STRANGER} to connect");
    let (adds, goes) = (
        format!("form.other = adds('{text}')"),
        "form.other.remove()",
    );
    let runs = [
        format!("{adds};"),
        format!("in_the_pause(300, () => for_a_moment(() => ({adds}), () => {goes}));"),
        format!("after_the_note(() => for_a_moment(() => ({adds}), () => {goes}));"),
    ];
    for then in runs {
        let seen = invited(3, &then).await?;
        assert_eq!((seen.invites, seen.spent), (vec![], 0), "{then}");
        assert_eq!(seen.ended, ["site_changed"], "{then}");
        assert_eq!(seen.detail.as_ref(), Some(&text), "{then}");
        assert_eq!(
            (seen.standing, seen.why),
            (json!("found"), json!("unknown_text"))
        );
    }
    Ok(())
}

#[tokio::test]
async fn r12_10_a_form_that_loads_in_parts_and_another_offer_stop_no_invite() -> Outcome {
    let runs = [
        "const parts = [...form.childNodes];
        for (const many of [0, 1, 2, 3]) setTimeout(() => form.replaceChildren(...parts.slice(0, many)), many * 200);
        setTimeout(() => form.replaceChildren(...parts), 800);",
        "in_the_pause(0, () => (form.querySelector('.field button').textContent = 'w900 and millions of other members use Premium'));",
    ];
    for then in runs {
        let seen = invited(3, then).await?;
        assert_eq!(
            seen.invites,
            [format!("{HANDLE}: {NOTE}")],
            "{then}: {:?}",
            seen.detail
        );
    }
    Ok(())
}

#[tokio::test]
async fn r12_10_a_note_that_the_page_wrote_gets_no_letter_of_ours() -> Outcome {
    let filled = ["after(3, () => { form.to = 's901'; form.note().value = 'Hi w900'; });"];
    assert_eq!(astray(3, &filled, (0, "queued")).await?, NONE);
    Ok(())
}

#[tokio::test]
async fn r12_10_a_note_that_the_page_changed_is_not_sent() -> Outcome {
    let runs = [
        "after_the_note(() => (form.note().value = 'Hel'));",
        "after_the_note(() => (form.note().value = ''));",
        "as_the_mouse('mousemove', () => (form.note().value = 'Hel'));",
    ];
    assert_eq!(astray(3, &runs, (0, "queued")).await?, NONE);
    Ok(())
}

#[tokio::test]
async fn r12_10_only_1_open_form_that_names_the_whole_person_gets_a_press() -> Outcome {
    let server = serving(a_stranger(), Some(TOP_BAR.to_owned())).await?;
    let app = on(&server).await?;
    let (theirs, others) = (
        format!("open('{NAME}', '{HANDLE}')"),
        format!("open('{STRANGER}', 's901')"),
    );
    let chat = format!("({CHAT})({{ head: '{STRANGER}' }}).setAttribute('role', 'dialog')");
    let cases = [
        ("their form", theirs.clone(), [1, 1, 0, 0]),
        ("no form", String::new(), [0, 0, 0, 0]),
        ("the form of another", others.clone(), [0, 0, 0, 0]),
        (
            "a longer name",
            format!("open('{NAME} w7', '{HANDLE}')"),
            [0, 0, 0, 0],
        ),
        (
            "a part of their name",
            "open('w368', 's356')".to_owned(),
            [0, 0, 0, 0],
        ),
        (
            "2 forms, theirs on top",
            format!("{theirs}.style.zIndex = 10; {others}"),
            [0, 0, 0, 0],
        ),
        (
            "an open chat beside it",
            format!("{chat}; {theirs}"),
            [1, 1, 0, 0],
        ),
        (
            "a box around it",
            format!(
                "document.body.appendChild(Object.assign(document.createElement('dialog'), {{ open: true, style: 'width: 300px; height: 300px' }})).append({theirs})"
            ),
            [1, 1, 0, 0],
        ),
        (
            "their form with the field",
            format!("const form = {theirs}; read('form'); form.takes_a_note('{NOTE}')"),
            [0, 0, 1, 1],
        ),
        (
            "the same with a cut note",
            format!("const form = {theirs}; read('form'); form.takes_a_note('Hel')"),
            [0, 0, 1, 0],
        ),
        (
            "a form with the field that named nobody before",
            format!("{theirs}.takes_a_note('{NOTE}')"),
            [0, 0, 0, 0],
        ),
        (
            "a form with the field that named another after them",
            format!(
                "const form = {theirs}; read('form'); form.names('{STRANGER}', 's901'); read('form'); form.takes_a_note('{NOTE}')"
            ),
            [0, 0, 0, 0],
        ),
        (
            "a form that named another before them",
            format!("const form = {others}; read('form'); form.names('{NAME}', '{HANDLE}')"),
            [0, 0, 0, 0],
        ),
        (
            "a form that named another and then them again",
            format!(
                "const form = {theirs}; read('form'); form.names('{STRANGER}', 's901'); read('form'); form.names('{NAME}', '{HANDLE}')"
            ),
            [0, 0, 0, 0],
        ),
        (
            "their form with a note that is not ours",
            format!("const form = {theirs}; read('form'); form.takes_a_note('Hi w900')"),
            [0, 0, 0, 0],
        ),
        (
            "a field outside their form",
            format!("{theirs}; document.body.prepend(document.createElement('textarea'))"),
            [1, 1, 0, 0],
        ),
        (
            "another page",
            format!("{theirs}; history.pushState({{}}, '', '/in/s900/')"),
            [0, 0, 0, 0],
        ),
        (
            "a profile with another name",
            format!(
                "{theirs}; document.title = '{STRANGER} | ' + document.title.split(' | ')[1]; const names = [...document.querySelectorAll('main h2')].filter((node) => node.innerText === '{NAME}'); names.forEach((node) => (node.innerText = '{STRANGER}'))"
            ),
            [0, 0, 0, 0],
        ),
    ];
    let calls = [
        format!("button('Add a note', '{NAME}', '{HANDLE}')"),
        format!("button('Send without a note', '{NAME}', '{HANDLE}')"),
        format!("note('{NAME}', '{HANDLE}', '{NOTE}')"),
        format!("sendNote('{NAME}', '{HANDLE}', '{NOTE}')"),
    ];
    let reads = include_str!("../../../linkedin/src/page.js").trim_ascii_end();
    for (case, change, expected) in cases {
        for (call, found) in calls.iter().zip(expected) {
            let change = format!(
                "if (window === top) {{
                    const open = {FORM};
                    const read = (name) => ({reads})(verbs)[name]('{NAME}', '{HANDLE}');
                    {change};
                }}"
            );
            let answers = answers_after(&app, &change, call).await?;
            assert_eq!(answers.len(), found, "{call} with {case}");
        }
    }
    app.end().await
}

#[tokio::test]
async fn r12_10_the_app_counts_each_field_that_the_form_shows_for_the_note() -> Outcome {
    let server = serving(a_stranger(), Some(TOP_BAR.to_owned())).await?;
    let app = on(&server).await?;
    let reads = include_str!("../../../linkedin/src/page.js").trim_ascii_end();
    for (then, count) in [
        ("", 0),
        ("form.takes_a_note();", 1),
        (
            "form.takes_a_note(); look(); form.note().value = 'Hel'; look();",
            1,
        ),
        ("form.takes_a_note(); look(); form.takes_a_note('Hel');", 2),
    ] {
        let change = format!(
            "if (window === top) {{
                const look = () => ({reads})(verbs).form('{NAME}', '{HANDLE}');
                const form = ({FORM})('{NAME}', '{HANDLE}');
                look();
                {then}
            }}"
        );
        let call = format!("fields('{NAME}', '{HANDLE}')");
        assert_eq!(
            answers_after(&app, &change, &call).await?,
            [count],
            "{then}"
        );
    }
    app.end().await
}
