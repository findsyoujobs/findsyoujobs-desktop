//! The flows as the app sees them: each act the module asks for, and what it makes of the answers. The
//! answers are written by hand. A recorded page proves `me`, `profile`, `message` and the names of
//! `cards` (`crates/core/tests/people/recorded.rs`), and no recorded page proves the others yet.

use std::collections::HashMap;
use std::error::Error;

use findsyoujobs_linkedin::serve;
use findsyoujobs_people::{
    Act, Arrival, Ask, Broke, Fault, Found, FromModule, Meter, Outcome, Person, Request, ToModule,
    Why, channel,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

type Test = Result<(), Box<dyn Error>>;

const SITE: &str = "https://site.test";
const FORM: &str = "Personalize your invitation to Rhea N. by adding a note.";
const CONNECT: &str = "send [Invites] by invite(\"rhea-n\")";
const NOTE: &str = "Hi Rhea, I would like to get a referral.";
const IN_A_CHAT: [&str; 7] = [
    "chatWith", "ownChat", "held", "writeIn", "send", "said", "lines",
];

#[derive(Default)]
struct App {
    shows: HashMap<&'static str, Value>,
    chat_with: &'static str,
    leads: HashMap<&'static str, Result<&'static str, Broke>>,
    broken: HashMap<&'static str, Broke>,
    refuses: Option<(String, Broke)>,
    after: HashMap<&'static str, Vec<(&'static str, Value)>>,
    fails: u32,
    log: Vec<String>,
    acts: Vec<(&'static str, u64)>,
    rests: Vec<u64>,
}

fn called(script: &str) -> (&str, &str) {
    let call = script.rsplit("(verbs).").next().unwrap_or_default();
    call.split_once('(').unwrap_or_default()
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn paced(act: &Act) -> (&'static str, u64) {
    match act {
        Act::Open { .. } => ("open", 0),
        Act::Read { .. } => ("read", 0),
        Act::Await { .. } => ("await", 0),
        Act::Click { path, .. } => ("click", path.iter().map(|step| step.gap_ms).sum()),
        Act::Type { keys, .. } => ("type", keys.iter().map(|key| key.gap_ms).sum()),
        Act::Wheel { turns } => ("wheel", turns.iter().map(|turn| turn.gap_ms).sum()),
        Act::Rest { ms } => ("rest", *ms),
        Act::Send { path, .. } => ("send", path.iter().map(|step| step.gap_ms).sum()),
        Act::Unsent => ("unsent", 0),
        Act::Spend { .. } => ("spend", 0),
    }
}

impl App {
    fn new(shows: &[(&'static str, Value)]) -> Self {
        let mut app = Self {
            chat_with: "Rhea N.",
            ..Self::default()
        };
        app.shows.extend([
            ("drawn", json!(true)),
            ("results", json!(true)),
            ("inbox", json!(true)),
            ("listed", json!(true)),
            ("said", json!(true)),
            ("answered", json!({ "warning": null })),
        ]);
        app.shows.extend(shows.iter().cloned());
        app
    }

    fn shown(&self, script: &str) -> Option<Value> {
        let (name, arguments) = match called(script) {
            ("held", arguments) => ("ownChat", arguments),
            other => other,
        };
        let mut shown = self.shows.get(name).cloned()?;
        if name == "answered" && arguments.starts_with("\"form\"") {
            shown["shown"] = json!(self.shows.get("form"));
        }
        let Some(held) = shown.as_str().filter(|_| name == "ownChat") else {
            return Some(shown);
        };
        let [_, _, _, text]: [String; 4] =
            serde_json::from_str(&format!("[{}]", arguments.strip_suffix(')')?)).ok()?;
        let [held, text] = [held, text.as_str()].map(one_line);
        Some(json!({ "is_whole": held == text, "is_start": text.starts_with(&held) }))
    }

    fn is_for_no_open_chat(&self, script: &str) -> bool {
        let (name, arguments) = called(script);
        IN_A_CHAT.contains(&name) && !arguments.starts_with(&format!("{:?}", self.chat_with))
    }

    fn answer(&mut self, act: Act) -> Result<Value, Broke> {
        self.acts.push(paced(&act));
        match act {
            Act::Read { script } if self.is_for_no_open_chat(&script) => Ok(json!([])),
            Act::Await { script, .. } if self.is_for_no_open_chat(&script) => {
                let detail = called(&script).0.to_owned();
                Err(Broke::TimedOut { detail })
            }
            Act::Type { find, .. } | Act::Send { find, .. } if self.is_for_no_open_chat(&find) => {
                Err(Broke::NoTarget { detail: find })
            }
            Act::Open { url } => {
                let path = url.replacen(SITE, "", 1);
                self.log.push(format!("open {path}"));
                if self.fails > 0 {
                    self.fails -= 1;
                    return Err(Broke::Status { status: 503 });
                }
                let page = path.split('?').next().unwrap_or_default();
                let to = self.leads.get(page).cloned().unwrap_or(Ok(""))?;
                let url = if to.is_empty() {
                    url
                } else {
                    format!("{SITE}{to}")
                };
                Ok(json!(Arrival { url, status: 200 }))
            }
            Act::Read { script } => Ok(match self.shown(&script) {
                Some(list @ Value::Array(_)) => list,
                shown => shown.into_iter().collect(),
            }),
            Act::Await { script, .. } => self.shown(&script).ok_or(Broke::TimedOut {
                detail: called(&script).0.to_owned(),
            }),
            Act::Click { find, path } => self.press("click", &find, path.len()),
            Act::Send {
                meters,
                find,
                path,
                rest_ms,
            } => {
                self.rests.push(rest_ms);
                if let Some((_, refusal)) = self
                    .refuses
                    .as_ref()
                    .filter(|(of, _)| find.ends_with(of.as_str()))
                {
                    return Err(refusal.clone());
                }
                self.press(&format!("send {meters:?} by"), &find, path.len())
            }
            Act::Type { find, keys } => {
                let text: String = keys.iter().map(|key| key.character).collect();
                self.log.push(format!("type {text}"));
                let name = called(&find).0;
                if name == "writeIn" {
                    self.shows.insert("ownChat", json!(text));
                }
                let then = self.after.remove(name).unwrap_or_default();
                let held = then.iter().find(|(shows, _)| *shows == "ownChat");
                let held = held.map_or(json!(text), |(_, held)| held.clone());
                self.shows.extend(then);
                self.ended(name)?;
                Ok(held)
            }
            Act::Unsent => {
                self.log.push("unsent".to_owned());
                Ok(Value::Null)
            }
            Act::Spend { meter } => {
                self.log.push(format!("spend {meter:?}"));
                Ok(Value::Null)
            }
            Act::Wheel { .. } | Act::Rest { .. } => Ok(Value::Null),
        }
    }

    fn press(&mut self, how: &str, find: &str, steps: usize) -> Result<Value, Broke> {
        assert!(steps > 20, "the mouse jumped");
        let (name, arguments) = called(find);
        self.log.push(format!("{how} {name}({arguments}"));
        let label = arguments.split('"').nth(1).unwrap_or_default().to_owned();
        for key in [name, label.as_str()] {
            if let Some(shows) = self.after.remove(key) {
                self.shows.extend(shows);
            }
        }
        self.ended(name)
    }

    fn ended(&self, name: &str) -> Result<Value, Broke> {
        let broke = self.broken.get(name).cloned();
        broke.map_or(Ok(Value::Null), Err)
    }

    async fn run(&mut self, ask: Ask) -> Result<Result<Found, Fault>, Box<dyn Error>> {
        let request = Request {
            origin: SITE.to_owned(),
            ask,
        };
        let request = over_the_wire(&request)?;
        let (mut app, module) = channel();
        let serving = tokio::spawn(serve(request, module));
        let ended = loop {
            let said = app.from_module.recv().await.ok_or("the module left")?;
            match over_the_wire(&said)? {
                FromModule::Browser(act) => {
                    let answer = over_the_wire(&ToModule::Browser(self.answer(act)))?;
                    app.to_module.send(answer).await?;
                }
                FromModule::Progress { .. } => {}
                FromModule::Result(found) => break Ok(found),
                FromModule::Error(fault) => break Err(fault),
            }
        };
        serving.await?;
        Ok(ended)
    }

    fn has(&self, start: &str) -> bool {
        self.log.iter().any(|act| act.starts_with(start))
    }
}

fn over_the_wire<T: Serialize + DeserializeOwned>(message: &T) -> serde_json::Result<T> {
    serde_json::from_str(&serde_json::to_string(message)?)
}

fn rhea() -> Person {
    Person {
        handle: "rhea-n".to_owned(),
        name: "Rhea N.".to_owned(),
    }
}

fn profile(degree: u8, is_invited: bool) -> (&'static str, Value) {
    profile_of("Rhea N.", degree, is_invited)
}

fn profile_of(name: &str, degree: u8, is_invited: bool) -> (&'static str, Value) {
    (
        "profile",
        json!({ "name": name, "is_theirs": true, "degree": degree, "is_invited": is_invited }),
    )
}

fn form(asks_for_email: bool, text: &str) -> (&'static str, Value) {
    (
        "form",
        json!({ "is_theirs": text == FORM, "asks_for_email": asks_for_email, "can_send": !asks_for_email, "can_note": true }),
    )
}

fn invite(note: Option<&str>) -> Ask {
    Ask::Invite {
        person: rhea(),
        note: note.map(str::to_owned),
    }
}

fn outcome(ended: Result<Found, Fault>) -> Result<Outcome, String> {
    match ended {
        Ok(Found::Settled { outcome, rest_ms }) => {
            assert!((30_000..=900_000).contains(&rest_ms), "{rest_ms}");
            Ok(outcome)
        }
        ended => Err(format!("{ended:?}")),
    }
}

#[tokio::test]
async fn an_invite_with_a_note_goes_out_by_its_last_click_and_is_settled_on_the_sent_list() -> Test
{
    let mut app = App::new(&[
        profile(2, false),
        ("invite", json!([null])),
        form(false, FORM),
    ]);
    app.after
        .insert("sendNote", vec![("invited", json!(["someone", "Rhea-N"]))]);
    let ended = app.run(invite(Some(NOTE))).await?;
    let Ok(Found::Settled { rest_ms, .. }) = ended else {
        return Err(format!("{ended:?}").into());
    };
    assert_eq!(app.rests, [rest_ms, rest_ms], "1 run draws 1 rest");
    assert_eq!(outcome(ended)?, Outcome::Sent);
    let typed = format!("type {NOTE}");
    let sent = format!("send [Invites, Notes] by sendNote(\"Rhea N.\", \"rhea-n\", {NOTE:?})");
    assert_eq!(
        app.log[1..],
        [
            "open /in/rhea-n/",
            CONNECT,
            "unsent",
            "click button(\"Add a note\", \"Rhea N.\", \"rhea-n\")",
            typed.as_str(),
            sent.as_str(),
            "open /mynetwork/invitation-manager/sent/",
        ]
    );
    Ok(())
}

#[tokio::test]
async fn an_invite_that_hides_in_the_menu_goes_out_bare() -> Test {
    let mut app = App::new(&[profile(3, false), form(false, FORM)]);
    app.after.insert("more", vec![("invite", json!([null]))]);
    app.after
        .insert("Send without a note", vec![("invited", json!(["rhea-n"]))]);
    assert_eq!(outcome(app.run(invite(None)).await?)?, Outcome::Sent);
    assert_eq!(
        app.log[2..6],
        [
            "click more()",
            CONNECT,
            "unsent",
            "send [Invites] by button(\"Send without a note\", \"Rhea N.\", \"rhea-n\")",
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_person_who_can_get_no_invite_costs_none() -> Test {
    for (shows, why) in [
        (profile(2, true), Why::AlreadyInvited),
        (profile(1, false), Why::AlreadyConnected),
        (profile(3, false), Why::NoInvite),
    ] {
        let mut app = App::new(&[shows]);
        assert_eq!(
            outcome(app.run(invite(None)).await?)?,
            Outcome::NotSent { why }
        );
        assert!(!app.has("send"), "{:#?}", app.log);
    }
    Ok(())
}

#[tokio::test]
async fn a_connect_that_the_app_does_not_know_and_a_form_for_somebody_else_send_nothing() -> Test {
    let unknown = [profile(3, false), ("unknownInvite", json!([null]))];
    let other = [
        profile(2, false),
        ("invite", json!([null])),
        form(
            false,
            "Personalize your invitation to Dev P. by adding a note.",
        ),
    ];
    for (shows, wanted, last) in [
        (&unknown[..], "the person's own Connect", "click more()"),
        (&other[..], "the person's name in the invite form", CONNECT),
    ] {
        let mut app = App::new(shows);
        let wanted = wanted.to_owned();
        assert_eq!(
            app.run(invite(Some(NOTE))).await?,
            Err(Fault::PageChanged { wanted })
        );
        assert_eq!(app.log.last().map(String::as_str), Some(last));
    }
    Ok(())
}

#[tokio::test]
async fn an_invite_with_no_form_after_the_click_is_settled_by_reading() -> Test {
    let mut app = App::new(&[
        profile(2, false),
        ("invite", json!([null])),
        ("invited", json!(["rhea-n"])),
    ]);
    app.shows.remove("answered");
    assert_eq!(outcome(app.run(invite(Some(NOTE))).await?)?, Outcome::Sent);
    assert_eq!(
        app.log[1..],
        [
            "open /in/rhea-n/",
            CONNECT,
            "open /mynetwork/invitation-manager/sent/"
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_form_that_asks_for_an_email_sends_nothing() -> Test {
    let mut app = App::new(&[
        profile(2, false),
        ("invite", json!([null])),
        form(
            true,
            "To verify this member knows you, please enter their email",
        ),
    ]);
    let why = Why::AsksForEmail;
    assert_eq!(
        outcome(app.run(invite(Some(NOTE))).await?)?,
        Outcome::NotSent { why }
    );
    assert_eq!(app.log.last().map(String::as_str), Some(CONNECT));
    Ok(())
}

#[tokio::test]
async fn an_app_that_refuses_a_click_that_can_send_ends_the_module_there() -> Test {
    let shows = [
        profile(2, false),
        ("invite", json!([null])),
        form(false, FORM),
        ("message", json!(["ACo1"])),
        ("ownChat", json!("")),
    ];
    let message = Ask::Message {
        person: rhea(),
        text: "Hi".to_owned(),
    };
    for (ask, degree, refused, last) in [
        (invite(None), 2, "invite(\"rhea-n\")", "open /in/rhea-n/"),
        (
            invite(None),
            2,
            "button(\"Send without a note\", \"Rhea N.\", \"rhea-n\")",
            "unsent",
        ),
        (
            invite(Some(NOTE)),
            2,
            &format!("sendNote(\"Rhea N.\", \"rhea-n\", {NOTE:?})"),
            &format!("type {NOTE}"),
        ),
        (
            message,
            1,
            "send(\"Rhea N.\", \"rhea-n\", \"ACo1\", \"Hi\")",
            "type Hi",
        ),
    ] {
        let mut app = App::new(&shows);
        app.shows.extend([profile(degree, false)]);
        let detail = "no invite is left".to_owned();
        let refusal = Broke::Refused {
            detail: detail.clone(),
        };
        app.refuses = Some((refused.to_owned(), refusal));
        assert_eq!(app.run(ask).await?, Err(Fault::Refused { detail }));
        assert_eq!(app.log.last().map(String::as_str), Some(last));
        assert_eq!(app.acts.last().map(|(kind, _)| *kind), Some("send"));
    }
    Ok(())
}

#[tokio::test]
async fn an_invite_whose_last_click_broke_is_settled_by_reading() -> Test {
    for (listed, expected) in [
        (json!(["rhea-n"]), Outcome::Sent),
        (json!([]), Outcome::NotSent { why: Why::NotThere }),
    ] {
        let mut app = App::new(&[
            profile(2, false),
            ("invite", json!([null])),
            form(false, FORM),
            ("invited", listed),
        ]);
        app.broken.insert(
            "button",
            Broke::Lost {
                detail: "the tab closed".to_owned(),
            },
        );
        assert_eq!(outcome(app.run(invite(None)).await?)?, expected);
        let is_last = |act: &&String| act.starts_with("send") && *act != CONNECT;
        assert_eq!(app.log.iter().filter(is_last).count(), 1, "{:#?}", app.log);
    }
    Ok(())
}

fn clicks_that_can_send() -> [(Ask, u8, &'static str); 4] {
    let message = Ask::Message {
        person: rhea(),
        text: "Hi".to_owned(),
    };
    [
        (invite(None), 2, "invite"),
        (invite(None), 2, "Send without a note"),
        (invite(Some(NOTE)), 2, "sendNote"),
        (message, 1, "send"),
    ]
}

fn ready_to_send(degree: u8) -> App {
    App::new(&[
        profile(degree, false),
        ("invite", json!([null])),
        form(false, FORM),
        ("message", json!(["ACo1"])),
        ("ownChat", json!("")),
    ])
}

#[tokio::test]
async fn r12_6_a_limit_after_a_click_takes_its_count_back_and_ends_the_run() -> Test {
    let text = "You've reached the weekly invitation limit. Try again in 1 week.";
    let for_ms = Some(7 * 24 * 60 * 60 * 1_000);
    for shows in [
        ("answered", json!({ "warning": text })),
        ("warnings", json!([text])),
    ] {
        for (ask, degree, click) in clicks_that_can_send() {
            let mut app = ready_to_send(degree);
            app.after.insert(click, vec![shows.clone()]);
            let ended = app.run(ask).await?;
            assert_eq!(ended, Err(Fault::LimitReached { for_ms }), "{click}");
            let last = &app.log[app.log.len() - 2..];
            assert!(last[0].starts_with("send"), "{click}: {last:?}");
            assert!(last[0].contains(click), "{click}: {last:?}");
            assert_eq!(last[1], "unsent", "{click}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r12_6_a_restriction_after_a_click_proves_nothing_of_the_click() -> Test {
    let text = "Your account is restricted from sending invitations for one week";
    let restricted = Fault::Restricted {
        for_ms: Some(7 * 24 * 60 * 60 * 1_000),
        is_final: false,
    };
    for (ask, degree, click) in clicks_that_can_send() {
        let mut app = ready_to_send(degree);
        let warning = json!({ "warning": text });
        app.after.insert(click, vec![("answered", warning)]);
        assert_eq!(app.run(ask).await?, Err(restricted.clone()), "{click}");
        let last = app.log.last().ok_or("no act")?;
        assert!(last.starts_with("send"), "{click}: {last}");
    }
    Ok(())
}

#[tokio::test]
async fn r12_9_each_click_that_can_send_is_followed_by_a_wait_a_rest_and_a_look() -> Test {
    for (ask, degree, click) in clicks_that_can_send() {
        let mut app = ready_to_send(degree);
        outcome(app.run(ask).await?)?;
        let kinds: Vec<_> = app.acts.iter().map(|(kind, _)| *kind).collect();
        let sends = kinds
            .iter()
            .enumerate()
            .filter(|(_, kind)| **kind == "send");
        for (at, _) in sends {
            let next = &kinds[at + 1..at + 4];
            assert_eq!(next, ["await", "rest", "read"], "{click}: {kinds:?}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn a_message_goes_to_a_connection_once_the_chat_names_them() -> Test {
    let text = "Hi Rhea, thanks for connecting.\nI would like to get a referral.";
    let flat = "Hi Rhea, thanks for connecting. I would like to get a referral.";
    let mut app = App::new(&[
        profile(1, false),
        ("message", json!(["ACo1"])),
        ("chats", json!([null])),
        ("ownChat", json!("")),
    ]);
    app.after.insert("chats", vec![("chats", json!([]))]);
    app.after.insert(
        "send",
        vec![("lines", json!([{ "from": "Asha", "text": flat }]))],
    );
    let ask = Ask::Message {
        person: rhea(),
        text: text.to_owned(),
    };
    assert_eq!(outcome(app.run(ask).await?)?, Outcome::Sent);
    let typed = format!("type {flat}");
    let sent = format!("send [Messages] by send(\"Rhea N.\", \"rhea-n\", \"ACo1\", {text:?})");
    assert_eq!(
        app.log[2..],
        [
            "click chats()",
            "click message(\"rhea-n\")",
            typed.as_str(),
            sent.as_str(),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_message_never_goes_into_a_chat_with_someone_else_and_is_never_read_in_one() -> Test {
    let (person, text) = (rhea(), "Hi".to_owned());
    let look = Ask::IsMessaged {
        person: rhea(),
        text: "Hi".to_owned(),
    };
    let message = Ask::Message { person, text };
    let wrong_chat = |wanted| Fault::WrongChat { wanted };
    let timed_out = |wanted| Fault::TimedOut { wanted };
    for (ask, wanted, boxes, fault) in [
        (message.clone(), "ownChat", 1, wrong_chat as fn(_) -> _),
        (message, "ownChat", 0, timed_out),
        (look, "chatWith", 1, timed_out),
    ] {
        let mut app = App::new(&[
            profile(1, false),
            ("message", json!(["ACo1"])),
            ("chatWith", json!("")),
            ("ownChat", json!("")),
            (
                "talks",
                json!([{ "name": "Rhea N.", "last": "Hi", "is_ours": true }]),
            ),
            ("lines", json!([{ "from": "Asha", "text": "Hi" }])),
            ("box", json!(vec![Value::Null; boxes])),
        ]);
        app.chat_with = "Dev P.";
        assert_eq!(app.run(ask).await?, Err(fault(wanted.to_owned())));
        assert!(!app.has("type") && !app.has("send"), "{:#?}", app.log);
    }
    Ok(())
}

#[tokio::test]
async fn r12_10_a_chat_that_turns_to_another_person_under_the_app_is_a_wrong_chat() -> Test {
    let message = Ask::Message {
        person: rhea(),
        text: "Hi".to_owned(),
    };
    let wrong_chat = |wanted| Fault::WrongChat { wanted };
    let changed = |wanted| Fault::PageChanged { wanted };
    for (ask, degree, act, fault) in [
        (message.clone(), 1, "writeIn", wrong_chat as fn(_) -> _),
        (message, 1, "send", wrong_chat),
        (invite(None), 2, "invite", changed),
    ] {
        let mut app = App::new(&[
            profile(degree, false),
            ("invite", json!([null])),
            ("message", json!(["ACo1"])),
            ("ownChat", json!("")),
        ]);
        let detail = act.to_owned();
        app.broken.insert(act, Broke::HeldBack { detail });
        assert_eq!(app.run(ask).await?, Err(fault(act.to_owned())));
    }
    Ok(())
}

#[tokio::test]
async fn r12_10_an_ask_stops_at_a_profile_with_another_name() -> Test {
    let message = Ask::Message {
        person: rhea(),
        text: "Hi".to_owned(),
    };
    for (ask, degree) in [(message, 1), (invite(Some(NOTE)), 2)] {
        let mut app = App::new(&[
            profile_of("Dev P.", degree, false),
            ("message", json!(["ACo1"])),
            ("invite", json!([null])),
            ("ownChat", json!("")),
        ]);
        let why = Why::AnotherName;
        assert_eq!(outcome(app.run(ask).await?)?, Outcome::NotSent { why });
        assert_eq!(app.log, ["spend Profiles", "open /in/rhea-n/"]);
    }
    Ok(())
}

#[tokio::test]
async fn r12_10_an_ask_stops_at_an_address_that_leads_to_another_profile() -> Test {
    let message = Ask::Message {
        person: rhea(),
        text: "Hi".to_owned(),
    };
    for (ask, degree) in [(message, json!(1)), (invite(Some(NOTE)), json!(null))] {
        let moved =
            json!({ "name": "Rhea N.", "is_theirs": false, "degree": degree, "is_invited": false });
        let mut app = App::new(&[
            ("profile", moved),
            ("message", json!(["ACo1"])),
            ("invite", json!([null])),
            ("ownChat", json!("")),
        ]);
        let why = Why::ProfileMoved;
        assert_eq!(outcome(app.run(ask).await?)?, Outcome::NotSent { why });
        assert_eq!(app.log, ["spend Profiles", "open /in/rhea-n/"]);
    }
    Ok(())
}

#[tokio::test]
async fn r12_10_a_text_that_the_page_changed_is_not_sent_and_only_the_apps_own_words_are_cleared()
-> Test {
    for (then_holds, last) in [("Hi Rh", "type "), ("Hi Rhea w900", "type Hi Rhea")] {
        let mut app = App::new(&[
            profile(1, false),
            ("message", json!(["ACo1"])),
            ("ownChat", json!("")),
        ]);
        app.after
            .insert("writeIn", vec![("ownChat", json!(then_holds))]);
        let ask = Ask::Message {
            person: rhea(),
            text: "Hi Rhea".to_owned(),
        };
        let why = Why::TextChanged;
        assert_eq!(outcome(app.run(ask).await?)?, Outcome::NotSent { why });
        assert_eq!(app.log.last().map(String::as_str), Some(last));
        assert!(!app.has("send"), "{:#?}", app.log);
    }
    Ok(())
}

#[tokio::test]
async fn a_note_that_the_form_cuts_is_not_sent() -> Test {
    let mut app = App::new(&[
        profile(2, false),
        ("invite", json!([null])),
        form(false, FORM),
    ]);
    app.after
        .insert("note", vec![("ownChat", json!("Hi Rhea"))]);
    let wanted = "the whole note".to_owned();
    assert_eq!(
        app.run(invite(Some(NOTE))).await?,
        Err(Fault::PageChanged { wanted })
    );
    assert!(!app.has("send [Invites, Notes]"), "{:#?}", app.log);
    Ok(())
}

#[tokio::test]
async fn r12_10_an_ask_stops_at_a_profile_whose_degree_the_app_cannot_read() -> Test {
    let message = Ask::Message {
        person: rhea(),
        text: "Hi".to_owned(),
    };
    for ask in [message, invite(Some(NOTE))] {
        let unread =
            json!({ "name": "Rhea N.", "is_theirs": true, "degree": null, "is_invited": false });
        let mut app = App::new(&[
            ("profile", unread),
            ("message", json!(["ACo1"])),
            ("invite", json!([null])),
        ]);
        let wanted = "the person's degree".to_owned();
        assert_eq!(app.run(ask).await?, Err(Fault::PageChanged { wanted }));
        assert_eq!(app.log, ["spend Profiles", "open /in/rhea-n/"]);
    }
    Ok(())
}

#[tokio::test]
async fn r12_10_a_middle_name_stops_no_message_and_the_chat_has_to_show_the_new_name() -> Test {
    let mut app = App::new(&[
        profile_of("Dr. Rhea Kiran N.", 1, false),
        ("message", json!(["ACo1"])),
        ("ownChat", json!("")),
    ]);
    app.chat_with = "Dr. Rhea Kiran N.";
    let sent = json!([{ "from": "Asha", "text": "Hi" }]);
    app.after.insert("send", vec![("lines", sent)]);
    let ask = Ask::Message {
        person: rhea(),
        text: "Hi".to_owned(),
    };
    assert_eq!(outcome(app.run(ask).await?)?, Outcome::Sent);
    assert!(app.has("send [Messages] by send(\"Dr. Rhea Kiran N.\", \"rhea-n\""));
    Ok(())
}

#[tokio::test]
async fn r12_9_a_chat_that_never_closes_ends_the_message() -> Test {
    let mut app = App::new(&[profile(1, false), ("chats", json!([null]))]);
    let ask = Ask::Message {
        person: rhea(),
        text: "Hi".to_owned(),
    };
    let wanted = "a chat that closes".to_owned();
    assert_eq!(app.run(ask).await?, Err(Fault::PageChanged { wanted }));
    let closes = app.log.iter().filter(|act| *act == "click chats()");
    assert_eq!(closes.count(), 10);
    Ok(())
}

#[tokio::test]
async fn a_connection_with_no_message_control_of_their_own_costs_no_message() -> Test {
    let mut app = App::new(&[profile(1, false)]);
    let ask = Ask::Message {
        person: rhea(),
        text: "Hi".to_owned(),
    };
    let wanted = "the person's own Message".to_owned();
    assert_eq!(app.run(ask).await?, Err(Fault::PageChanged { wanted }));
    assert!(!app.has("click") && !app.has("send"), "{:#?}", app.log);
    Ok(())
}

#[tokio::test]
async fn a_message_counts_as_sent_only_when_it_is_the_threads_last_and_ours() -> Test {
    for (from, text, expected) in [
        ("Asha", "Hi", Outcome::Sent),
        ("Rhea N.", "Hi", Outcome::Unconfirmed),
        ("Asha", "Hello", Outcome::Unconfirmed),
    ] {
        let mut app = App::new(&[
            profile(1, false),
            ("message", json!(["ACo1"])),
            ("ownChat", json!("")),
            ("lines", json!([{ "from": from, "text": text }])),
        ]);
        let ask = Ask::Message {
            person: rhea(),
            text: "Hi".to_owned(),
        };
        assert_eq!(outcome(app.run(ask).await?)?, expected, "{from}: {text}");
    }
    Ok(())
}

#[tokio::test]
async fn a_message_leaves_a_draft_and_a_stranger_alone() -> Test {
    let draft = ("ownChat", json!("my own words"));
    for (degree, why) in [(1, Why::DraftInTheWay), (2, Why::NotConnected)] {
        let own = ("message", json!(["ACo1"]));
        let mut app = App::new(&[profile(degree, false), own, draft.clone()]);
        let ask = Ask::Message {
            person: rhea(),
            text: "Hi".to_owned(),
        };
        assert_eq!(outcome(app.run(ask).await?)?, Outcome::NotSent { why });
        assert!(!app.has("type") && !app.has("send"), "{:#?}", app.log);
    }
    Ok(())
}

#[tokio::test]
async fn a_draft_that_stops_the_typing_is_left_alone() -> Test {
    let detail = "writeIn".to_owned();
    let stops = [
        Broke::NoTarget {
            detail: detail.clone(),
        },
        Broke::HeldBack { detail },
    ];
    for stop in stops {
        let own = ("message", json!(["ACo1"]));
        let mut app = App::new(&[profile(1, false), own, ("ownChat", json!(""))]);
        let draft = vec![("ownChat", json!("my own words"))];
        app.after.insert("writeIn", draft);
        app.broken.insert("writeIn", stop.clone());
        let ask = Ask::Message {
            person: rhea(),
            text: "Hi".to_owned(),
        };
        let why = Why::DraftInTheWay;
        let ended = outcome(app.run(ask).await?);
        assert_eq!(ended, Ok(Outcome::NotSent { why }), "{stop:?}");
        assert!(!app.has("send"), "{:#?}", app.log);
    }
    Ok(())
}

#[tokio::test]
async fn a_message_that_the_app_typed_before_is_no_draft_of_the_candidate() -> Test {
    for left in ["Hi Rhea, tha", "Hi Rhea,\nthanks for connecting."] {
        let mut app = App::new(&[
            profile(1, false),
            ("message", json!(["ACo1"])),
            ("ownChat", json!(left)),
        ]);
        let text = "Hi Rhea, thanks for connecting.".to_owned();
        let typed = format!("type {text}");
        let sent = format!("send [Messages] by send(\"Rhea N.\", \"rhea-n\", \"ACo1\", {text:?})");
        let person = rhea();
        let ended = app.run(Ask::Message { person, text }).await?;
        assert_eq!(outcome(ended)?, Outcome::Unconfirmed, "{left}");
        assert_eq!(app.log[3..], [typed, sent]);
    }
    Ok(())
}

#[tokio::test]
async fn a_message_in_doubt_is_looked_up_in_its_thread() -> Test {
    let talk = json!([{ "name": "Rhea N.", "last": "Hi", "is_ours": true }]);
    let not_there = Outcome::NotSent { why: Why::NotThere };
    for (talks, lines, expected) in [
        (
            talk.clone(),
            json!([{ "from": "Rhea N.", "text": "Hello" }, { "from": "Asha", "text": "Hi there" }]),
            Outcome::Sent,
        ),
        (
            talk.clone(),
            json!([{ "from": "Asha", "text": "Hi there" }, { "from": "Asha", "text": "One more thing" }]),
            not_there.clone(),
        ),
        (
            talk.clone(),
            json!([{ "from": "Asha", "text": "Hi there" }, { "from": "Rhea N.", "text": "Sure" }]),
            not_there.clone(),
        ),
        (
            talk,
            json!([{ "from": "Rhea N.", "text": "Hi there" }]),
            not_there.clone(),
        ),
        (json!([]), json!([]), not_there),
    ] {
        let mut app = App::new(&[("talks", talks), ("lines", lines), ("chatWith", json!(""))]);
        let ask = Ask::IsMessaged {
            person: rhea(),
            text: "Hi  there".to_owned(),
        };
        assert_eq!(outcome(app.run(ask).await?)?, expected);
        assert!(!app.has("type") && !app.has("send"), "{:#?}", app.log);
    }
    Ok(())
}

const CANNED: &str =
    "/search/results/people/?currentCompany=%5B%221441%22%5D&origin=FACETED_SEARCH";

fn at_northwind(roles: &[&str], page: u32) -> Ask {
    Ask::People {
        company: "northwind-robotics".to_owned(),
        roles: roles.iter().map(|role| (*role).to_owned()).collect(),
        page,
    }
}

fn on_the_company_page() -> App {
    App::new(&[("staff", json!("[\"1441\"]")), ("ofCompany", json!(true))])
}

#[tokio::test]
async fn people_come_from_the_company_itself_and_never_from_a_name_in_a_headline() -> Test {
    let card = json!([{ "person": { "handle": "a", "name": "A" }, "degree": 2, "headline": "Staff Engineer", "place": "", "is_invited": false }]);
    let mut app = on_the_company_page();
    app.shows.insert("cards", card);
    let Ok(Found::People { people }) = app.run(at_northwind(&["engineer", ""], 2)).await? else {
        return Err("no people".into());
    };
    assert_eq!(people[0].person.handle, "a");
    let search = format!("open {CANNED}&keywords=engineer&page=2");
    assert_eq!(
        app.log,
        [
            "open /company/northwind-robotics/",
            "spend Searches",
            search.as_str()
        ]
    );
    Ok(())
}

#[tokio::test]
async fn with_nobody_of_a_role_the_search_takes_anybody_at_the_company() -> Test {
    let mut app = on_the_company_page();
    app.shows.insert("results", json!(false));
    let people = Vec::new();
    assert_eq!(
        app.run(at_northwind(&["engineer", ""], 1)).await?,
        Ok(Found::People { people })
    );
    let search = format!("open {CANNED}&keywords=engineer");
    let anybody = format!("open {CANNED}");
    assert_eq!(
        app.log[1..],
        [
            "spend Searches",
            search.as_str(),
            "spend Searches",
            anybody.as_str()
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_search_that_left_the_company_gives_nobody() -> Test {
    for gone in ["staff", "ofCompany"] {
        let mut app = on_the_company_page();
        app.shows.remove(gone);
        let wanted = gone.to_owned();
        assert_eq!(
            app.run(at_northwind(&[""], 1)).await?,
            Err(Fault::TimedOut { wanted })
        );
    }
    Ok(())
}

#[tokio::test]
async fn r12_9_a_search_is_a_row_of_short_acts_and_its_pauses_are_acts_of_their_own() -> Test {
    let mut app = on_the_company_page();
    app.shows.insert("results", json!(true));
    let card = json!([{ "person": { "handle": "a", "name": "A" }, "degree": 2, "headline": "Staff Engineer", "place": "", "is_invited": false }]);
    app.shows.insert("cards", card);
    let found = app.run(at_northwind(&["engineer"], 1)).await?;
    assert!(matches!(found, Ok(Found::People { .. })), "{found:?}");
    let kinds: Vec<_> = app.acts.iter().map(|(kind, _)| *kind).collect();
    let load = ["open", "await", "read"];
    let pull = ["rest", "wheel"];
    let search: [&[&str]; 6] = [
        &load,
        &["await", "rest", "spend"],
        &load,
        &["await", "await"],
        &pull.repeat(4),
        &["read"],
    ];
    assert_eq!(kinds, search.concat());
    for (kind, ms) in app.acts {
        let is_right = match kind {
            "rest" => (1_200..=2_800).contains(&ms),
            _ => ms < 2_000,
        };
        assert!(is_right, "{kind} takes {ms} ms");
    }
    Ok(())
}

#[tokio::test]
async fn r12_9_the_plan_of_a_text_says_how_long_its_typing_takes() -> Test {
    let mut app = App::new(&[
        profile(1, false),
        ("message", json!(["ACo1"])),
        ("ownChat", json!("")),
    ]);
    let text = "a".repeat(262);
    let ask = Ask::Message {
        person: rhea(),
        text,
    };
    assert_eq!(outcome(app.run(ask).await?)?, Outcome::Unconfirmed);
    let typed: Vec<_> = app
        .acts
        .iter()
        .filter(|(kind, _)| *kind == "type")
        .collect();
    assert!(
        matches!(typed[..], [(_, 30_000..=65_000)]),
        "1 act with the whole plan: {typed:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_list_that_the_app_cannot_read_is_a_changed_page_and_never_an_empty_one() -> Test {
    let unread = json!([{ "person": { "handle": "a", "name": "A" }, "degree": 2, "headline": "", "place": "", "is_invited": false }]);
    let changed = |wanted: &str| Fault::PageChanged {
        wanted: wanted.to_owned(),
    };
    let mut app = on_the_company_page();
    assert_eq!(
        app.run(at_northwind(&[""], 1)).await?,
        Err(changed("cards"))
    );
    app.shows.insert("cards", unread);
    assert_eq!(
        app.run(at_northwind(&[""], 1)).await?,
        Err(changed("a headline"))
    );
    let name = "Northwind Robotics".to_owned();
    assert_eq!(
        app.run(Ask::Companies { name: name.clone() }).await?,
        Err(changed("companies"))
    );
    let mut nobody = App::new(&[("results", json!(false))]);
    let companies = Vec::new();
    assert_eq!(
        nobody.run(Ask::Companies { name }).await?,
        Ok(Found::Companies { companies })
    );
    Ok(())
}

#[tokio::test]
async fn a_page_that_asks_for_a_sign_in_ends_every_flow() -> Test {
    for (to, fault) in [
        ("/authwall?x=1", Fault::SignedOut),
        ("/checkpoint/challenge/x", Fault::Checkpoint),
    ] {
        let mut app = App::new(&[]);
        app.leads.insert("/feed/", Ok(to));
        assert_eq!(app.run(Ask::Session).await?, Err(fault));
    }
    Ok(())
}

#[tokio::test]
async fn a_busy_site_gets_3_tries_and_a_throttle_gets_none() -> Test {
    let mut app = App::new(&[("me", json!({ "name": "Asha Raman" }))]);
    app.fails = 2;
    assert_eq!(
        app.run(Ask::Session).await?,
        Ok(Found::Session {
            name: "Asha Raman".to_owned()
        })
    );
    app.fails = 3;
    app.log.clear();
    assert!(matches!(
        app.run(Ask::Session).await?,
        Err(Fault::Transient { .. })
    ));
    assert_eq!(app.log.len(), 3, "{:#?}", app.log);
    app.leads
        .insert("/feed/", Err(Broke::Status { status: 999 }));
    app.log.clear();
    assert_eq!(app.run(Ask::Session).await?, Err(Fault::Throttled));
    assert_eq!(app.log.len(), 1, "{:#?}", app.log);
    Ok(())
}

#[tokio::test]
async fn a_button_that_is_gone_is_the_wall_that_took_its_place_or_a_changed_page() -> Test {
    let restricted = Fault::Restricted {
        for_ms: None,
        is_final: false,
    };
    let changed = Fault::PageChanged {
        wanted: "more".to_owned(),
    };
    let warning = json!(["We restricted your account"]);
    for (warnings, fault) in [(warning, restricted), (json!([]), changed)] {
        let mut app = App::new(&[profile(3, false)]);
        app.after.insert("more", vec![("warnings", warnings)]);
        let detail = "more".to_owned();
        app.broken.insert("more", Broke::NoTarget { detail });
        assert_eq!(app.run(invite(None)).await?, Err(fault));
    }
    Ok(())
}

#[tokio::test]
async fn a_cancel_ends_the_request_at_its_next_act() -> Test {
    let (mut app, module) = channel();
    let request = Request {
        origin: SITE.to_owned(),
        ask: Ask::Inbox,
    };
    let serving = tokio::spawn(serve(request, module));
    let first = app.from_module.recv().await;
    assert!(
        matches!(first, Some(FromModule::Browser(Act::Open { .. }))),
        "{first:?}"
    );
    app.to_module.send(ToModule::Cancel).await?;
    assert_eq!(
        app.from_module.recv().await,
        Some(FromModule::Error(Fault::Cancelled))
    );
    serving.await?;
    Ok(())
}

#[test]
fn the_app_counts_in_general_words() {
    assert_eq!(
        json!([Meter::Invites, Meter::JobPages]),
        json!(["invites", "job_pages"])
    );
}
