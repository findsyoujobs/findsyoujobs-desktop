//! The real module and a real Chrome on the recorded profile, with a chat that is hand-made
//! (`chat.js`), because nobody recorded one. What it draws is what 5 pictures of the lab show of real
//! chats: "New message" over a pill with the name, or the name and when they were last there, and then a
//! card with the name, the degree and the headline.

use super::recorded::{HANDLE, NAME, PAGE, TOP_BAR, answers_after, on, serving};
use super::*;

const CHAT: &str = include_str!("chat.js");
const HEADLINE: &str = "w332 & w369 w370 w123 | w371 w230, w372 w373 | w374 w375 | w376 | w377";
const STRANGER: &str = "w900 w901";
const MUTUAL: [&str; 2] = ["w224", "w409"];
const TEXT: &str = "Hi w368";

fn new_chat(with: &[&str]) -> Value {
    json!({ "head": "New message", "pills": with, "card": { "name": with[0], "headline": HEADLINE } })
}

fn thread(with: &str, from: &str) -> Value {
    json!({
        "head": with,
        "presence": "Mobile • 43m ago",
        "card": { "name": with, "headline": HEADLINE },
        "lines": [{ "from": from, "text": "Hello" }],
    })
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
    let call = format!("{call}({})", json!(NAME));
    Ok(answers_after(app, &open, &call).await?.len())
}

#[tokio::test]
async fn r12_10_a_chat_is_the_persons_only_if_it_names_them_and_nobody_else() -> Outcome {
    let server = serving(PAGE.to_owned(), Some(TOP_BAR.to_owned())).await?;
    let app = on(&server).await?;
    let (own, longer) = (new_chat(&[NAME]), format!("{NAME} w7"));
    let nobody = json!({ "head": "New message" });
    let theirs = thread(STRANGER, STRANGER);
    let group = json!({ "head": format!("{NAME}, {STRANGER}") });
    let plus_1 = "bubble.querySelector('.pills').append('+1');";
    let bare = "bubble.querySelector('header').style.display = 'contents';
        bubble.querySelector('header').prepend('w900 w901');";
    let on_a_line = "document.querySelectorAll('main strong').forEach((name) => { name.style.display = 'block'; });";
    let linked = format!(
        "const headline = [...document.querySelectorAll('main p')].find((node) => node.innerText === '{HEADLINE}');
        headline.innerHTML = `<a href=\"/company/s1/\">${{headline.innerHTML}}</a>`;"
    );
    let (gone, clear, small) = (
        hidden("display: none"),
        hidden("opacity: 0"),
        hidden("width: 1px; height: 1px; overflow: hidden"),
    );
    let cases = [
        ("a new chat", vec![own.clone()], "", [1, 1]),
        ("a thread", vec![thread(NAME, NAME)], "", [1, 1]),
        (
            "a headline that is a link",
            vec![own.clone()],
            &linked,
            [1, 1],
        ),
        ("2 pills", vec![new_chat(&[NAME, STRANGER])], "", [0, 1]),
        (
            "a mutual connection",
            vec![new_chat(&[NAME, MUTUAL[0]])],
            "",
            [0, 1],
        ),
        (
            "the other one",
            vec![new_chat(&[NAME, MUTUAL[1]])],
            "",
            [0, 1],
        ),
        (
            "a mutual connection on a line",
            vec![new_chat(&[NAME, MUTUAL[0]])],
            on_a_line,
            [0, 1],
        ),
        ("a pill and 1 more", vec![own.clone()], plus_1, [0, 1]),
        ("a name with no box", vec![own.clone()], bare, [0, 1]),
        ("a group", vec![group], "", [0, 0]),
        ("a longer name", vec![new_chat(&[&longer])], "", [0, 0]),
        ("2 chats", vec![own.clone(), thread(NAME, NAME)], "", [0, 0]),
        ("somebody else", vec![theirs.clone()], "", [0, 0]),
        ("their lines", vec![thread(STRANGER, NAME)], "", [0, 0]),
        ("a hidden name", vec![theirs], &gone, [0, 0]),
        ("a hidden name alone", vec![nobody.clone()], &gone, [0, 0]),
        ("a clear name alone", vec![nobody.clone()], &clear, [0, 0]),
        ("a small name alone", vec![nobody], &small, [0, 0]),
    ];
    for (case, chats, change, [to_write, to_read]) in cases {
        for call in ["ownChat", "writeIn", "send"] {
            let found = opens(&app, &chats, change, call).await?;
            assert_eq!(found, to_write, "{call} in {case}");
        }
        let found = opens(&app, &chats, change, "chatWith").await?;
        assert_eq!(found, to_read, "chatWith in {case}");
    }
    app.end().await
}

async fn after_an_ask(title: &str, chat: &Value) -> Outcome<(Vec<String>, usize, Value)> {
    let page = PAGE.replace(NAME, title);
    let open = format!(
        "<script>document.addEventListener('click', (click) => {{
            if (!click.composedPath().some((node) => node.pathname?.startsWith('/messaging/compose'))) return;
            click.preventDefault();
            ({CHAT})({chat});
        }}, true)</script>"
    );
    let server = serving(page + &open, Some(TOP_BAR.to_owned())).await?;
    let app = on(&server).await?;
    let people = vec![card(HANDLE, NAME, "Staff Engineer", 1)];
    app.site
        .on("people", Says::Now(Ok(Found::People { people })));
    app.site.on("message", Says::Real);
    app.start().await?;
    app.stand(&[(NAME, "queued")]).await?;
    let say = |db: &Connection| Ok(db.execute("UPDATE referral_asks SET text = ?", [TEXT])?);
    app.ctx.store.write(say).await?;
    app.seam.run(FIRST);
    let is_over = |list: &Value| {
        let mut all = list["operations"].as_array().into_iter().flatten();
        all.any(|one| one["kind"] == "people_send" && !one["finished_at"].is_null())
    };
    app.within(MINUTE, "operations.list", is_over).await?;
    let person = app.call("referrals.list", json!({})).await?["jobs"][0]["people"][0].take();
    let now = app.ctx.clock.now();
    let spends = app.ctx.store.read(move |db: &_| spends(db, now)).await?;
    let is_message = |spend: &&Spend| spend.meter == Meter::Messages.name();
    let spent = spends.iter().filter(is_message).count();
    let did = server.seen().into_iter();
    let did = did.filter(|one| one.path.starts_with("/did/"));
    let did = did
        .map(|one| format!("{} {}", one.path, one.body))
        .collect();
    app.end().await?;
    Ok((did, spent, person))
}

#[tokio::test]
async fn r12_10_a_message_goes_out_in_the_chat_that_the_persons_own_link_opened() -> Outcome {
    let (did, spent, person) = after_an_ask(NAME, &new_chat(&[NAME])).await?;
    assert_eq!(did, [format!("/did/message?to=w368%20w82 {TEXT}")]);
    assert_eq!((spent, &person["standing"]), (1, &json!("message_sent")));
    Ok(())
}

#[tokio::test]
async fn r12_10_a_chat_that_changes_under_the_mouse_gets_no_press_and_costs_no_message() -> Outcome
{
    let mut chat = new_chat(&[NAME]);
    chat["becomes"] = new_chat(&[STRANGER]);
    let (did, spent, person) = after_an_ask(NAME, &chat).await?;
    assert_eq!(did, Vec::<String>::new());
    assert_eq!((spent, &person["standing"]), (0, &json!("queued")));
    Ok(())
}

#[tokio::test]
async fn r12_10_a_profile_with_another_name_gets_no_message_and_the_candidate_reads_why() -> Outcome
{
    let (did, spent, person) = after_an_ask(STRANGER, &new_chat(&[STRANGER])).await?;
    assert_eq!(did, Vec::<String>::new());
    assert_eq!((spent, &person["not_asked"]), (0, &json!("another_name")));
    Ok(())
}
