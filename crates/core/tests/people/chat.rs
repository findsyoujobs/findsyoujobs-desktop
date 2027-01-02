//! The real module and a real Chrome on the recorded profile, with a chat that is hand-made
//! (`chat.js`), because nobody recorded one. What it draws is what 5 pictures of the lab show of real
//! chats: "New message" over a pill with the name, or the name and when they were last there, and then a
//! card with the name, the degree and the headline.

use super::recorded::{HANDLE, NAME, PAGE, SHOWS_A_LIMIT, TOP_BAR, answers_after, on, serving};
use super::*;

pub(super) const CHAT: &str = include_str!("chat.js");
const HEADLINE: &str = "w332 & w369 w370 w123 | w371 w230, w372 w373 | w374 w375 | w376 | w377";
pub(super) const STRANGER: &str = "w900 w901";
const NAMESAKE: &str = "namesake";
const MUTUAL: [&str; 2] = ["w224", "w409"];
const MEMBER_ID: &str = "s380";
const TEXT: &str = "Hello w368";

fn new_chat(with: &[&str]) -> Value {
    let card = json!({ "name": with[0], "handle": MEMBER_ID, "headline": HEADLINE });
    json!({ "head": "New message", "pills": with, "card": card })
}

fn thread(with: &str, from: &str) -> Value {
    json!({
        "head": with,
        "presence": "Mobile • 43m ago",
        "card": { "name": with, "handle": HANDLE, "headline": HEADLINE },
        "lines": [{ "from": from, "text": "Hello" }],
    })
}

fn namesake(handle: Option<&str>) -> Value {
    let mut chat = thread(NAME, NAME);
    chat["to"] = json!(NAMESAKE);
    chat["card"]["handle"] = json!(handle);
    chat
}

fn hidden(how: &str) -> String {
    format!(
        "const name = bubble.querySelector('header').appendChild(document.createElement('p'));
        name.textContent = '{NAME}';
        name.style = '{how}';"
    )
}

async fn opens(app: &App, chats: &[Value], change: &str, call: &str) -> Outcome<usize> {
    let chats = json!(chats);
    let open = format!(
        "if (window === top) for (const chat of {chats}) {{ const bubble = ({CHAT})(chat); {change} }}"
    );
    let call = format!("{call}({}, '{HANDLE}', '{MEMBER_ID}', '')", json!(NAME));
    Ok(answers_after(app, &open, &call).await?.len())
}

fn in_the_head(html: &str) -> String {
    format!("bubble.querySelector('.pills').insertAdjacentHTML('beforeend', `{html}`);")
}

fn on_the_profile(html: &str) -> String {
    format!(
        "const card = [...document.querySelectorAll('main h2')].find((node) => node.innerText === '{NAME}').closest('section');
        card.insertAdjacentHTML('beforeend', `{html}`);"
    )
}

#[tokio::test]
async fn r12_10_a_chat_is_the_persons_only_if_it_names_them_and_nobody_else() -> Outcome {
    let server = serving(PAGE.to_owned(), Some(TOP_BAR.to_owned())).await?;
    let app = on(&server).await?;
    let (own, longer) = (new_chat(&[NAME]), format!("{NAME} w7"));
    let nobody = json!({ "head": "New message" });
    let theirs = thread(STRANGER, STRANGER);
    let group = json!({ "head": format!("{NAME}, {STRANGER}") });
    let bare = "bubble.querySelector('header').style.display = 'contents';
        bubble.querySelector('header').prepend('w900 w901');";
    let linked = format!(
        "const headline = [...document.querySelectorAll('main p')].find((node) => node.innerText === '{HEADLINE}');
        headline.innerHTML = `<a href=\"/company/s1/\">${{headline.innerHTML}}</a>`;"
    );
    let (gone, clear, small) = (
        hidden("display: none"),
        hidden("opacity: 0"),
        hidden("width: 1px; height: 1px; overflow: hidden"),
    );
    let in_a_root =
        "const host = bubble.querySelector('.pills').appendChild(document.createElement('div'));
        host.attachShadow({ mode: 'open' }).innerHTML = '<span>w900 w901</span>';";
    let as_a_value = "bubble.querySelector('.pills').append(Object.assign(document.createElement('input'), { value: 'w900 w901' }));";
    let to = |href: &str| format!("bubble.querySelector('.card a').href = '{href}';");
    let cases = [
        ("a new chat", vec![own.clone()], String::new(), [1, 1]),
        ("a thread", vec![thread(NAME, NAME)], String::new(), [1, 1]),
        (
            "a headline that is a link",
            vec![own.clone()],
            linked,
            [1, 1],
        ),
        (
            "the words of an empty box",
            vec![own.clone()],
            in_the_head("<span>Write a message…</span>"),
            [1, 1],
        ),
        (
            "a picture of them",
            vec![own.clone()],
            in_the_head(&format!("<img alt='{NAME}'>")),
            [1, 1],
        ),
        (
            "a picture of nobody",
            vec![own.clone()],
            in_the_head("<img alt=''><img>"),
            [1, 1],
        ),
        (
            "2 pills",
            vec![new_chat(&[NAME, STRANGER])],
            String::new(),
            [0, 1],
        ),
        (
            "a mutual connection",
            vec![new_chat(&[NAME, MUTUAL[0]])],
            String::new(),
            [0, 1],
        ),
        (
            "the other one",
            vec![new_chat(&[NAME, MUTUAL[1]])],
            String::new(),
            [0, 1],
        ),
        (
            "a pill and 1 more",
            vec![own.clone()],
            in_the_head("+1"),
            [0, 1],
        ),
        (
            "a name with no box",
            vec![own.clone()],
            bare.to_owned(),
            [0, 1],
        ),
        (
            "a picture of another",
            vec![own.clone()],
            in_the_head("<img alt='w900 w901'>"),
            [0, 1],
        ),
        (
            "a name in a shadow root",
            vec![own.clone()],
            in_a_root.to_owned(),
            [0, 1],
        ),
        (
            "a name as a value",
            vec![own.clone()],
            as_a_value.to_owned(),
            [0, 1],
        ),
        ("a namesake", vec![own.clone()], to("/in/s900/"), [0, 1]),
        (
            "a namesake by a whole address",
            vec![own.clone()],
            to("https://www.linkedin.com/IN/s900?x=1"),
            [0, 1],
        ),
        ("a link to nobody", vec![own.clone()], to("/in/"), [0, 1]),
        (
            "no link",
            vec![own.clone()],
            "bubble.querySelector('.card a').removeAttribute('href');".to_owned(),
            [0, 1],
        ),
        (
            "a link to them that nobody sees",
            vec![own.clone()],
            "bubble.querySelector('.card a').style.display = 'none';".to_owned(),
            [0, 1],
        ),
        (
            "a link to another member's page for sales",
            vec![own.clone()],
            to("/sales/lead/s900"),
            [0, 1],
        ),
        (
            "a company with their handle",
            vec![own.clone()],
            to(&format!("/company/{HANDLE}/")),
            [0, 1],
        ),
        (
            "such a link beside theirs",
            vec![own.clone()],
            in_the_head(&format!("<a href='/sales/lead/s900'>{NAME}</a>")),
            [0, 1],
        ),
        (
            "2 links to them",
            vec![own.clone()],
            in_the_head(&format!(
                "<a href='/in/{}?x=1'>{NAME}</a>",
                HANDLE.to_uppercase()
            )),
            [1, 1],
        ),
        (
            "a link to a part of the page",
            vec![own.clone()],
            to("#"),
            [0, 1],
        ),
        (
            "a link to the page itself",
            vec![own.clone()],
            to("?x=1"),
            [0, 1],
        ),
        ("a group", vec![group], String::new(), [0, 0]),
        (
            "a longer name",
            vec![new_chat(&[&longer])],
            String::new(),
            [0, 0],
        ),
        (
            "2 chats",
            vec![own.clone(), thread(NAME, NAME)],
            String::new(),
            [0, 0],
        ),
        ("somebody else", vec![theirs.clone()], String::new(), [0, 0]),
        (
            "their lines",
            vec![thread(STRANGER, NAME)],
            String::new(),
            [0, 0],
        ),
        ("a hidden name", vec![theirs], gone.clone(), [0, 0]),
        ("a hidden name alone", vec![nobody.clone()], gone, [0, 0]),
        ("a clear name alone", vec![nobody.clone()], clear, [0, 0]),
        ("a small name alone", vec![nobody], small, [0, 0]),
    ];
    for (case, chats, change, [to_write, to_read]) in cases {
        for call in ["ownChat", "held", "writeIn", "send"] {
            let found = opens(&app, &chats, &change, call).await?;
            assert_eq!(found, to_write, "{call} in {case}");
        }
        let found = opens(&app, &chats, &change, "chatWith").await?;
        assert_eq!(found, to_read, "chatWith in {case}");
    }
    app.end().await
}

fn in_the_list(html: &str) -> String {
    format!("bubble.querySelector('ul').insertAdjacentHTML('afterbegin', `{html}`);")
}

#[tokio::test]
async fn r12_10_pronouns_and_days_stop_no_ask_where_the_site_draws_them_and_stop_it_elsewhere()
-> Outcome {
    let server = serving(PAGE.to_owned(), Some(TOP_BAR.to_owned())).await?;
    let app = on(&server).await?;
    let beside = |selector: &str, text: &str| {
        format!(
            "bubble.querySelector('{selector}').insertAdjacentHTML('afterend', '<span>{text}</span>');"
        )
    };
    let day = |text: &str| in_the_list(&format!("<li><time>{text}</time></li>"));
    let cases = [
        (beside(".who", "(He/Him)"), 1),
        (beside(".who", "(She/Her)"), 1),
        (beside(".who", "(They/Them)"), 1),
        (beside(".headline", "(She/Her)"), 0),
        (beside(".who", "(She/Her w900)"), 0),
        (beside(".who", "(w900 w901)"), 0),
        (day("TODAY"), 1),
        (day("Yesterday"), 1),
        (day("WEDNESDAY"), 1),
        (day("DEC 30"), 1),
        (day("Dec 30, 2025"), 1),
        (day("Sunday w901"), 0),
        (day("May"), 0),
        (day("w900 w901"), 0),
        (in_the_head("<span>Sunday</span>"), 0),
    ];
    for (change, expected) in cases {
        let found = opens(&app, &[thread(NAME, NAME)], &change, "writeIn").await?;
        assert_eq!(found, expected, "{change}");
    }
    app.end().await
}

#[tokio::test]
async fn r12_10_a_site_in_another_language_gets_no_letter_and_the_ask_waits_a_day() -> Outcome {
    for [first, compose] in [["1.", "Nachricht"], ["1st", "Nachricht"], ["1.", "Message"]] {
        let page = PAGE
            .replace("\u{b7} 1st", &format!("\u{b7} {first}"))
            .replace(">Message<", &format!(">{compose}<"));
        assert_ne!(page, PAGE);
        let seen = after_days(1, &page, &new_chat(&[NAME]), "").await?;
        assert_eq!(seen.letters, Vec::<String>::new(), "{first} {compose}");
        assert_eq!((seen.messages.len(), seen.spent), (0, 0));
        assert_eq!(seen.ended, ["site_changed"], "{first} {compose}");
        assert_eq!(seen.person["standing"], "queued");
    }
    Ok(())
}

#[tokio::test]
async fn r12_10_the_profile_gives_the_chat_its_name_and_its_headline_and_no_other_text() -> Outcome
{
    let server = serving(PAGE.to_owned(), Some(TOP_BAR.to_owned())).await?;
    let app = on(&server).await?;
    let another = new_chat(&[NAME, STRANGER]);
    for html in [
        "<div>w900 w901</div>",
        "<p>w900 w901 · mutual connection</p>",
        "<button>w900 w901</button>",
        "<div role='link'>w900 w901</div>",
        "<a href='/in/s900/'>w900 w901</a>",
        "<a href='/mynetwork/mutual/'><div>w900 w901</div><div>is a mutual connection</div></a>",
        "<div><a href='/in/s900/'><img width='20' height='20'></a><div>w900 w901</div></div>",
        "<figure><figcaption>w900 w901</figcaption></figure>",
    ] {
        let found = opens(
            &app,
            std::slice::from_ref(&another),
            &on_the_profile(html),
            "ownChat",
        )
        .await?;
        assert_eq!(found, 0, "{html}");
    }
    let on_a_line = "document.querySelectorAll('main strong').forEach((name) => { name.style.display = 'block'; });";
    let mutual = new_chat(&[NAME, MUTUAL[0]]);
    assert_eq!(opens(&app, &[mutual], on_a_line, "ownChat").await?, 0);
    let headline = "[...document.querySelectorAll('main p')].find((node) => node.innerText.startsWith('w332'))";
    for elsewhere in [
        format!("{headline}.before(document.createElement('div'));"),
        format!("{headline}.previousElementSibling.append('w900 w901');"),
        format!("{headline}.remove();"),
    ] {
        let found = opens(&app, &[new_chat(&[NAME])], &elsewhere, "ownChat").await?;
        assert_eq!(found, 0, "{elsewhere}");
    }
    let between = format!(
        "{headline}.before(Object.assign(document.createElement('div'), {{ innerText: 'w900 w901' }}));"
    );
    let mut two_pills = another.clone();
    two_pills["card"]["headline"] = json!(STRANGER);
    assert_eq!(opens(&app, &[two_pills], &between, "ownChat").await?, 0);
    app.end().await
}

#[tokio::test]
async fn r12_10_both_unicode_forms_of_a_letter_are_1_name() -> Outcome {
    let [whole, in_2_parts] = ["Jos\u{e9} w82", "Jose\u{301} w82"];
    for [on_page, in_chat] in [[whole, in_2_parts], [in_2_parts, whole]] {
        let page = PAGE.replace(NAME, on_page);
        let server = serving(page, Some(TOP_BAR.to_owned())).await?;
        let app = on(&server).await?;
        let open = format!("if (window === top) ({CHAT})({});", new_chat(&[in_chat]));
        let call = format!("writeIn({}, '{HANDLE}', '{MEMBER_ID}')", json!(whole));
        assert_eq!(
            answers_after(&app, &open, &call).await?.len(),
            1,
            "{on_page}"
        );
        app.end().await?;
    }
    Ok(())
}

struct Seen {
    letters: Vec<String>,
    messages: Vec<String>,
    spent: usize,
    ended: Vec<Value>,
    person: Value,
    stopped: Value,
    kept: String,
}

/// Passes the time that the app waits for a chat, once the page says that the right one never comes.
async fn no_chat_comes(app: &App, server: &Server) -> Outcome {
    const WAITS: Duration = Duration::from_secs(20);
    asked_for(server, "/did/never").await?;
    let mut waits = app.seam.waits();
    waits.wait_for(|waits| waits.contains(&WAITS)).await?;
    app.seam.run(WAITS);
    Ok(())
}

const OPENS: &str = "const never = () => fetch('/did/never');
    const after = (letters, change) => {
        const look = () => {
            if (bubble.box.innerText.length < letters) return;
            bubble.box.removeEventListener('input', look);
            change();
        };
        bubble.box.addEventListener('input', look);
    };
    const after_the_text = (change) => after(10, () => setTimeout(change, 400));
    const turns = () => {
        history.pushState({}, '', '/in/s900/');
        bubble.show(namesake);
    };
    const turns_in_place = () => {
        for (const link of document.querySelectorAll('a[href*=\"recipient=s380\"]')) link.href = link.href.replace('s380', 's900');
        bubble.show(namesake);
    };";

pub(super) fn ends(list: &Value) -> Vec<Value> {
    let all = list["operations"].as_array().into_iter().flatten();
    let is_over = |one: &&Value| one["kind"] == "people_send" && !one["finished_at"].is_null();
    let ends = all.filter(is_over).map(|one| one["error_code"].clone());
    ends.collect()
}

async fn after_days(days: usize, page: &str, chat: &Value, then: &str) -> Outcome<Seen> {
    after_days_with(TEXT, days, page, chat, then).await
}

async fn after_days_with(
    text: &'static str,
    days: usize,
    page: &str,
    chat: &Value,
    then: &str,
) -> Outcome<Seen> {
    let open = format!(
        "<script>document.addEventListener('click', (click) => {{
            if (!click.composedPath().some((node) => node.pathname?.startsWith('/messaging/compose'))) return;
            click.preventDefault();
            const open = {CHAT};
            const chat = {chat};
            const [theirs, namesake, unlinked] = {};
            const bubble = open(chat);
            const limit = {SHOWS_A_LIMIT};
            {OPENS}
            {then}
        }}, true)</script>",
        json!([
            thread(STRANGER, STRANGER),
            namesake(Some("s900")),
            namesake(None)
        ]),
    );
    let server = serving(format!("{page}{open}"), Some(TOP_BAR.to_owned())).await?;
    let app = on(&server).await?;
    let people = vec![card(HANDLE, NAME, "Staff Engineer", 1)];
    app.site
        .on("people", Says::Now(Ok(Found::People { people })));
    app.start().await?;
    app.stand(&[(NAME, "queued")]).await?;
    let say = move |db: &Connection| Ok(db.execute("UPDATE referral_asks SET text = ?", [text])?);
    app.ctx.store.write(say).await?;
    let mut ended = Vec::new();
    for day in 1..=days {
        app.site.on("message", Says::Real);
        app.seam.run(if day == 1 { FIRST } else { DAY });
        let is_over = |list: &Value| ends(list).len() == day;
        let list = app.within(MINUTE, "operations.list", is_over);
        ended = ends(&if then.contains("never()") {
            tokio::try_join!(list, no_chat_comes(&app, &server))?.0
        } else {
            list.await?
        });
    }
    let mut list = app.call("referrals.list", json!({})).await?;
    let now = app.ctx.clock.now();
    let spends = app.ctx.store.read(move |db: &_| spends(db, now)).await?;
    let is_message = |spend: &&Spend| spend.meter == Meter::Messages.name();
    let of = |kind: &str| -> Vec<String> {
        let start = format!("/did/{kind}?to=");
        let seen = server.seen().into_iter();
        seen.filter_map(|one| Some(format!("{}: {}", one.path.strip_prefix(&start)?, one.body)))
            .collect()
    };
    let kept = app.ctx.data_dir.join("people-pages/people_send.html");
    let seen = Seen {
        letters: of("letter"),
        messages: of("message"),
        spent: spends.iter().filter(is_message).count(),
        ended,
        person: list["jobs"][0]["people"][0].take(),
        stopped: list["account"]["pauses"]
            .get(0)
            .map_or(Value::Null, |pause| pause["meter"].clone()),
        kept: std::fs::read_to_string(kept).unwrap_or_default(),
    };
    app.end().await?;
    Ok(seen)
}

#[tokio::test]
async fn r12_10_a_message_goes_out_in_the_chat_that_the_persons_own_link_opened() -> Outcome {
    let seen = after_days(1, PAGE, &new_chat(&[NAME]), "").await?;
    assert_eq!(seen.messages, [format!("w368%20w82: {TEXT}")]);
    assert_eq!(
        (seen.spent, &seen.person["standing"]),
        (1, &json!("message_sent"))
    );
    Ok(())
}

#[tokio::test]
async fn r12_6_a_limit_after_send_in_a_chat_stops_the_messages_and_takes_the_count_back() -> Outcome
{
    let stays = "bubble.sends = () => setTimeout(limit, 400);";
    let empties = "bubble.sends = () => { bubble.box.replaceChildren(); setTimeout(limit, 400); };";
    for then in [stays, empties] {
        let seen = after_days(1, PAGE, &new_chat(&[NAME]), then).await?;
        assert_eq!(seen.ended, ["people_paused"], "{then}");
        assert_eq!(seen.stopped, "messages", "{then}");
        assert_eq!(seen.person["standing"], "queued", "{then}");
        assert_eq!((seen.spent, seen.messages), (0, vec![]), "{then}");
    }
    Ok(())
}

#[tokio::test]
async fn r12_6_a_person_who_writes_of_a_limit_stops_no_message() -> Outcome {
    let mut chat = thread(NAME, NAME);
    chat["lines"][0]["text"] = json!("I reached my weekly limit of invitations");
    let then = "bubble.setAttribute('role', 'dialog');";
    let seen = after_days(1, PAGE, &chat, then).await?;
    assert_eq!(seen.messages, [format!("w368%20w82: {TEXT}")]);
    assert_eq!((seen.ended, seen.stopped), (vec![Value::Null], Value::Null));
    Ok(())
}

#[tokio::test]
async fn r12_10_an_accent_in_2_characters_goes_out_whole() -> Outcome {
    let text = "Jose\u{301} w368";
    let seen = after_days_with(text, 1, PAGE, &new_chat(&[NAME]), "").await?;
    assert_eq!(seen.messages, ["w368%20w82: Jos\u{e9} w368"]);
    assert_eq!(seen.person["standing"], "message_sent");
    Ok(())
}

#[tokio::test]
async fn r12_10_a_chat_that_changes_under_the_mouse_gets_no_press_and_costs_no_message() -> Outcome
{
    let mut chat = new_chat(&[NAME]);
    chat["becomes"] = new_chat(&[STRANGER]);
    let seen = after_days(1, PAGE, &chat, "").await?;
    assert_eq!(seen.messages, Vec::<String>::new());
    assert_eq!(
        (seen.spent, &seen.person["standing"]),
        (0, &json!("queued"))
    );

    let seen = after_days(2, PAGE, &chat, "").await?;
    assert_eq!(seen.messages, Vec::<String>::new());
    assert_eq!(
        (seen.spent, &seen.person["not_asked"]),
        (0, &json!("wrong_chat"))
    );
    Ok(())
}

#[tokio::test]
async fn r12_10_a_profile_with_another_name_gets_no_message_and_the_candidate_reads_why() -> Outcome
{
    let page = PAGE.replace(NAME, STRANGER);
    let seen = after_days(1, &page, &new_chat(&[STRANGER]), "").await?;
    assert_eq!(seen.messages, Vec::<String>::new());
    assert_eq!(
        (seen.spent, &seen.person["not_asked"]),
        (0, &json!("another_name"))
    );
    Ok(())
}

const TO_THE_PERSON: [&str; 3] = ["w368%20w82: H", "w368%20w82: He", "w368%20w82: Hel"];

#[tokio::test]
async fn r12_10_another_chat_that_takes_the_keyboard_gets_no_letter_and_the_second_time_ends_the_ask()
-> Outcome {
    let then = "after(3, () => open(theirs).box.focus());";
    let first = after_days(1, PAGE, &new_chat(&[NAME]), then).await?;
    assert_eq!(first.letters, TO_THE_PERSON);
    assert_eq!((first.messages.len(), first.spent), (0, 0));
    assert_eq!(first.person["standing"], "queued");
    assert!(
        first.kept.contains(STRANGER),
        "the page with the other chat is lost"
    );

    let second = after_days(2, PAGE, &new_chat(&[NAME]), then).await?;
    assert_eq!(second.letters, [TO_THE_PERSON, TO_THE_PERSON].concat());
    assert_eq!((second.messages.len(), second.spent), (0, 0));
    assert_eq!(second.person["not_asked"], "wrong_chat");
    Ok(())
}

#[tokio::test]
async fn r12_10_a_chat_that_turns_to_another_person_gets_no_letter_from_then_on() -> Outcome {
    for then in [
        "after(3, () => bubble.show(theirs));",
        "after(3, () => { bubble.remove(); open(theirs).box.focus(); });",
        "after(3, () => bubble.querySelector('.pills').append('w900 w901'));",
    ] {
        let seen = after_days(1, PAGE, &new_chat(&[NAME]), then).await?;
        assert_eq!(seen.letters, TO_THE_PERSON, "{then}");
        assert_eq!((seen.messages.len(), seen.spent), (0, 0), "{then}");
        assert_eq!(seen.person["standing"], "queued", "{then}");
    }
    Ok(())
}

/// What reached each chat in these runs, with 1 line for each run that did not end as it should.
async fn astray(page: &str, chat: &Value, runs: &[&str], ends: [&str; 2]) -> Outcome<Vec<String>> {
    let mut astray = Vec::new();
    for then in runs {
        let seen = after_days(1, page, chat, then).await?;
        let person = ["standing", "not_asked"].map(|key| seen.person[key].as_str().unwrap_or(""));
        let to_the_namesake = seen.letters.iter().filter(|one| one.starts_with(NAMESAKE));
        let letters = to_the_namesake.count();
        if (letters, seen.messages.len(), seen.spent, person) != (0, 0, 0, ends) {
            let (messages, spent) = (&seen.messages, seen.spent);
            astray.push(format!(
                "{then}: {letters} letters to the namesake, sent {messages:?}, counted {spent}, {person:?}"
            ));
        }
    }
    Ok(astray)
}

pub(super) const NONE: [String; 0] = [];

#[tokio::test]
async fn r12_10_a_page_that_moves_to_a_namesake_gets_no_letter_and_no_message() -> Outcome {
    let runs = [
        "turns(); never();",
        "after(3, turns);",
        "after_the_text(turns);",
        "history.pushState({}, '', '/in/s900/'); never();",
        "after(3, () => history.pushState({}, '', '/in/s900/'));",
        "turns_in_place(); never();",
        "after(3, turns_in_place);",
    ];
    let astray = astray(PAGE, &new_chat(&[NAME]), &runs, ["queued", ""]).await?;
    assert_eq!(astray, NONE);
    Ok(())
}

#[tokio::test]
async fn r12_10_an_address_that_comes_back_with_the_chat_of_a_namesake_gets_no_letter() -> Outcome {
    let page = format!(
        "{PAGE}<script>if (window === top) {{
            const before = ({CHAT})({});
            before.querySelector('header button').addEventListener('click', () => {{
                history.pushState({{}}, '', '/in/s900/');
                for (const link of document.querySelectorAll('a[href*=\"recipient={MEMBER_ID}\"]')) link.href = link.href.replace('{MEMBER_ID}', 's900');
            }});
        }}</script>",
        thread(STRANGER, STRANGER)
    );
    let back = format!("history.pushState({{}}, '', '/in/{HANDLE}/'); bubble.show(namesake);");
    let astray = astray(&page, &new_chat(&[NAME]), &[&back], ["queued", ""]).await?;
    assert_eq!(astray, NONE);
    Ok(())
}

#[tokio::test]
async fn r12_10_a_close_button_that_turns_into_the_send_of_another_chat_sends_nothing() -> Outcome {
    let page = format!(
        "{PAGE}<script>if (window === top) {{
            const open = ({CHAT})({});
            const button = open.querySelector('header button');
            addEventListener('pointerdown', () => {{
                button.ariaLabel = 'Send';
                button.onclick = () => fetch('/did/message?to=stranger', {{ method: 'POST', body: 'a draft' }});
            }}, {{ capture: true, once: true }});
        }}</script>",
        thread(STRANGER, STRANGER)
    );
    let astray = astray(&page, &new_chat(&[NAME]), &[""], ["queued", ""]).await?;
    assert_eq!(astray, NONE);
    Ok(())
}

#[tokio::test]
async fn r12_10_a_draft_that_comes_late_stays_as_it_is() -> Outcome {
    let then = "bubble.box.addEventListener('focus', () => (bubble.box.innerText = 'a note of the candidate'), { once: true });";
    let seen = after_days(1, PAGE, &new_chat(&[NAME]), then).await?;
    assert_eq!((seen.letters, seen.messages), (vec![], vec![]));
    assert_eq!((seen.spent, seen.ended), (0, vec![Value::Null]));
    assert_eq!(seen.person["standing"], "queued");
    Ok(())
}

#[tokio::test]
async fn r12_10_an_address_that_leads_to_another_profile_gets_no_ask_and_the_candidate_reads_why()
-> Outcome {
    const LEADS: &str = "<script>if (window === top && location.pathname === '/in/s356/') history.replaceState({}, '', '/in/s900/');</script>";
    let page = format!("{PAGE}{LEADS}");
    let ends = ["found", "profile_moved"];
    let astray = astray(&page, &namesake(Some("s900")), &[""], ends).await?;
    assert_eq!(astray, NONE);
    Ok(())
}

#[tokio::test]
async fn r12_10_a_chat_with_a_namesake_and_no_link_gets_no_letter_and_no_message() -> Outcome {
    let runs = [
        "bubble.remove(); open(unlinked); never();",
        "after(3, () => bubble.show(unlinked));",
        "after_the_text(() => bubble.show(unlinked));",
        "after_the_text(() => { bubble.remove(); open(unlinked).box.innerText = 'a note of the candidate'; });",
    ];
    let astray = astray(PAGE, &new_chat(&[NAME]), &runs, ["queued", ""]).await?;
    assert_eq!(astray, NONE);
    Ok(())
}

#[tokio::test]
async fn r12_10_a_text_that_the_page_changed_is_not_sent_and_the_apps_own_words_leave_the_box()
-> Outcome {
    const AS_THE_MOUSE_COMES: &str = "after(10, () => addEventListener('mousemove', () => (bubble.box.innerText = 'Hel'), { once: true }));";
    let (chat, ends) = (new_chat(&[NAME]), ["found", "text_changed"]);
    let runs = [
        "after(10, () => (bubble.box.innerText = 'Hel'));",
        "after_the_text(() => (bubble.box.innerText = 'Hel'));",
        AS_THE_MOUSE_COMES,
        "after_the_text(() => (bubble.box.innerText = 'Hello w900'));",
    ];
    assert_eq!(astray(PAGE, &chat, &runs, ends).await?, NONE);

    for (holds, letters) in [("Hel", 11), ("Hello w900", 10)] {
        let then = format!("after_the_text(() => (bubble.box.innerText = '{holds}'));");
        let seen = after_days(1, PAGE, &chat, &then).await?;
        assert_eq!(seen.letters.len(), letters, "{holds}: {:?}", seen.letters);
        let is_cleared = seen
            .letters
            .last()
            .is_some_and(|last| last.trim_end().ends_with(':'));
        assert_eq!(is_cleared, letters == 11, "{holds}: {:?}", seen.letters);
    }
    Ok(())
}
