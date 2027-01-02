mod common;
#[path = "common/model.rs"]
mod model;
#[path = "common/price.rs"]
mod price;

use std::collections::BTreeSet;
use std::error::Error;
use std::ffi::OsString;
use std::sync::Arc;

use common::{Started, context, start};
use findsyoujobs_core::browser::Host;
use findsyoujobs_core::dispatch::{ACTIONS, Cost, Dispatcher, Reversibility};
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::identity;
use findsyoujobs_core::llm::{Kind, Tools};
use findsyoujobs_fake_llm::FakeLlm;
use model::{connect_to, streamed};
use price::price;
use serde_json::{Value, json};

fn dispatcher() -> Result<Started, Box<dyn Error>> {
    start(ACTIONS)
}

fn keys(object: Option<&Value>) -> BTreeSet<String> {
    object
        .and_then(Value::as_object)
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default()
}

fn names(list: Option<&Value>) -> BTreeSet<String> {
    list.and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn r1_3_every_shipped_action_has_its_documented_cost_and_effect() {
    let rows: Vec<_> = ACTIONS
        .iter()
        .map(|action| {
            (
                action.name,
                action.cost,
                action.reversibility,
                action.autonomy.is_none(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("app.info", Cost::Free, Reversibility::Read, true),
            (
                "app.open_external",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("app.ready", Cost::Free, Reversibility::Read, true),
            (
                "applicant.answer",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "applicant.change",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "applicant.draft",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("applicant.get", Cost::Free, Reversibility::Read, true),
            (
                "applicant.save",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "applications.add_manual",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "applications.archive",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("applications.get", Cost::Free, Reversibility::Read, true),
            ("applications.list", Cost::Free, Reversibility::Read, true),
            (
                "applications.move",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "applications.remove",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "applications.restore",
                Cost::LlmSpend(Some(Kind::Tailor)),
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "applications.set_settled",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "applications.update",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "apply.change",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "apply.code",
                Cost::Application,
                Reversibility::Irreversible,
                false
            ),
            ("apply.get", Cost::Free, Reversibility::Read, true),
            (
                "apply.pause",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("apply.picture", Cost::Free, Reversibility::Read, true),
            (
                "apply.settle",
                Cost::Free,
                Reversibility::Irreversible,
                false
            ),
            (
                "apply.show_pictures",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "apply.start",
                Cost::Application,
                Reversibility::Irreversible,
                false
            ),
            ("apply.steps", Cost::Free, Reversibility::Read, true),
            (
                "apply.take_over",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "asks.stop",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "browser.choose",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "browser.click",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "browser.hand_back",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("browser.hide", Cost::Free, Reversibility::Read, true),
            (
                "browser.input",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "browser.navigate",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("browser.observe", Cost::Free, Reversibility::Read, true),
            ("browser.pages", Cost::Free, Reversibility::Read, true),
            ("browser.read_text", Cost::Free, Reversibility::Read, true),
            ("browser.show", Cost::Free, Reversibility::Read, true),
            ("browser.status", Cost::Free, Reversibility::Read, true),
            (
                "browser.take_control",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "browser.type",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "browser.upload",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "chats.delete",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("chats.get", Cost::Free, Reversibility::Read, true),
            ("chats.list", Cost::Free, Reversibility::Read, true),
            (
                "chats.new",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "chats.read",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "chats.rename",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "chats.send",
                Cost::LlmSpend(Some(Kind::Chat)),
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "chats.set_level",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "chats.undo",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "contacts.never_ask",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("contacts.sync", Cost::SiteMeter, Reversibility::Read, true),
            ("countries.list", Cost::Free, Reversibility::Read, true),
            (
                "documents.export_pdf",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "documents.generate",
                Cost::LlmSpend(Some(Kind::Tailor)),
                Reversibility::ReversibleWrite,
                true
            ),
            ("documents.get", Cost::Free, Reversibility::Read, true),
            (
                "documents.update",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "jobs.apply",
                Cost::LlmSpend(Some(Kind::Tailor)),
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "jobs.dismiss_duplicate",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("jobs.get", Cost::Free, Reversibility::Read, true),
            ("jobs.list", Cost::Free, Reversibility::Read, true),
            (
                "jobs.read",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "jobs.restore",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "jobs.set_referrer",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "jobs.trash",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("llm.holds.list", Cost::Free, Reversibility::Read, true),
            (
                "llm.holds.retry",
                Cost::LlmSpend(None),
                Reversibility::ReversibleWrite,
                true
            ),
            ("llm.models.list", Cost::Free, Reversibility::Read, true),
            (
                "llm.providers.connect",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "llm.providers.disconnect",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("llm.providers.list", Cost::Free, Reversibility::Read, true),
            (
                "llm.providers.test",
                Cost::LlmSpend(None),
                Reversibility::Read,
                true
            ),
            ("llm.routes.get", Cost::Free, Reversibility::Read, true),
            (
                "llm.routes.set",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "llm.routes.set_all",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "llm.subscriptions.check",
                Cost::Free,
                Reversibility::Read,
                true
            ),
            (
                "mail.attach",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "mail.cancel_sign_in",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("mail.check_now", Cost::Free, Reversibility::Read, true),
            (
                "mail.connect",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "mail.disable",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "mail.disconnect",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "mail.enable",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("mail.folders", Cost::Free, Reversibility::Read, true),
            (
                "mail.seen",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "mail.settings.set",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "mail.sign_in",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("mail.signals", Cost::Free, Reversibility::Read, true),
            ("mail.status", Cost::Free, Reversibility::Read, true),
            (
                "nudges.next",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "onboarding.complete",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("onboarding.state", Cost::Free, Reversibility::Read, true),
            (
                "operations.cancel",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("operations.get", Cost::Free, Reversibility::Read, true),
            ("operations.list", Cost::Free, Reversibility::Read, true),
            (
                "operations.retry",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("people.check", Cost::SiteMeter, Reversibility::Read, true),
            (
                "people.connect",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "people.disconnect",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("people.get", Cost::Free, Reversibility::Read, true),
            (
                "people.resume",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "people.set",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("places.suggest", Cost::Free, Reversibility::Read, true),
            ("prefs.get", Cost::Free, Reversibility::Read, true),
            (
                "prefs.save",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "referrals.discover",
                Cost::SiteMeter,
                Reversibility::Read,
                true
            ),
            ("referrals.list", Cost::Free, Reversibility::Read, true),
            (
                "referrals.resolve_company",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "referrals.start",
                Cost::Application,
                Reversibility::Irreversible,
                false
            ),
            ("resume.get", Cost::Free, Reversibility::Read, true),
            ("resume.import", Cost::Free, Reversibility::Read, true),
            (
                "resume.save",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("scan.run", Cost::Free, Reversibility::ReversibleWrite, true),
            ("scan.steps", Cost::Free, Reversibility::Read, true),
            (
                "scoring.rescore",
                Cost::LlmSpend(Some(Kind::Score)),
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "scoring.run",
                Cost::LlmSpend(Some(Kind::Score)),
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "scoring.score",
                Cost::LlmSpend(Some(Kind::Score)),
                Reversibility::Read,
                true
            ),
            ("scoring.status", Cost::Free, Reversibility::Read, true),
            (
                "scoring.stop",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("settings.get", Cost::Free, Reversibility::Read, true),
            (
                "settings.update",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "sources.follow",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            ("sources.list", Cost::Free, Reversibility::Read, true),
            (
                "sources.set_enabled",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "sources.unfollow",
                Cost::Free,
                Reversibility::ReversibleWrite,
                true
            ),
            (
                "titles.from_resume",
                Cost::LlmSpend(Some(Kind::Extract)),
                Reversibility::ReversibleWrite,
                true
            ),
            ("titles.suggest", Cost::Free, Reversibility::Read, true),
            ("usage.summary", Cost::Free, Reversibility::Read, true),
        ]
    );
}

#[test]
fn r1_3_every_action_has_a_description() {
    for action in ACTIONS {
        assert!(!action.description.trim().is_empty(), "{}", action.name);
    }
}

#[test]
fn r1_3_app_ready_says_the_ui_mounted_its_first_screen_and_claims_no_paint() {
    let description = ACTIONS
        .iter()
        .find(|action| action.name == "app.ready")
        .map(|action| action.description);
    assert_eq!(
        description,
        Some(
            "The UI sends it once, when it has mounted its first screen. From then on the app starts the scans that are due. Returns {}"
        )
    );
}

#[test]
fn r1_3_names_are_unique_and_sorted() {
    assert!(
        ACTIONS.windows(2).all(|pair| pair[0].name < pair[1].name),
        "{:?}",
        ACTIONS.iter().map(|action| action.name).collect::<Vec<_>>()
    );
}

#[test]
fn r1_3_every_input_and_output_schema_describes_an_object_and_only_the_kept_resume_may_be_null()
-> Result<(), serde_json::Error> {
    for action in ACTIONS {
        let input = serde_json::to_value((action.input_schema)())?;
        assert_eq!(input["type"], "object", "{}", action.name);
        let output = serde_json::to_value((action.output_schema)())?;
        if action.name == "resume.get" {
            assert_eq!(
                output["anyOf"],
                json!([{ "$ref": "#/$defs/Resume" }, { "type": "null" }])
            );
        } else {
            assert_eq!(output["type"], "object", "{}", action.name);
        }
    }
    Ok(())
}

#[tokio::test]
async fn r1_3_every_action_returns_exactly_the_fields_its_output_schema_lists()
-> Result<(), Box<dyn Error>> {
    let (mut ctx, folder) = context()?;
    ctx.open_link = Arc::new(|_link| Ok(()));
    ctx.open_folder = Arc::new(|_folder| Ok(()));
    ctx.tools = Arc::new(Tools::in_folders(OsString::new(), folder.path()));
    ctx.browser = Arc::new(Host::new(
        vec![folder.path().join("no-chrome")],
        folder.path(),
        Arc::clone(&ctx.clock),
    ));
    ctx.store
        .write(|db| {
            db.execute(
                "INSERT INTO operations (id, kind, state, requested_by, created_at)
                VALUES ('operation-1', 'maintenance', 'queued', 'app', 0)",
                [],
            )?;
            db.execute(
                "INSERT INTO jobs (id, content_hash, title, source, origin, ingested_at, feed_since)
                VALUES ('job-1', 'hash', 'Engineer', 'manual', 'manual', 0, 0)",
                [],
            )?;
            db.execute(
                "INSERT INTO jobs (id, content_hash, title, description, source, origin, ingested_at, feed_since)
                VALUES ('long-job', 'long', 'Engineer', printf('%.*c', 200, 'a'), 'manual', 'manual', 0, 0)",
                [],
            )?;
            db.execute_batch(
                "INSERT INTO jobs (id, content_hash, title, description, source, origin, ingested_at, feed_since)
                VALUES ('tracked-job', 'tracked', 'Engineer', 'a text', 'manual', 'manual', 0, 0),
                    ('mistaken-job', 'mistaken', 'Engineer', 'a text', 'manual', 'manual', 0, 0),
                    ('new-job', 'new', 'Engineer', 'a text', 'manual', 'manual', 0, 0);
                INSERT INTO resume (id, markdown, version, source_format, updated_at)
                VALUES (1, '# Asha' || char(10) || '## Skills' || char(10) || '- Rust', 1, 'typed', 0);
                INSERT INTO applications (id, job_id, stage, origin)
                VALUES ('application-1', 'tracked-job', 'applied', 'manual'),
                    ('application-2', 'mistaken-job', 'queued', 'discovered');
                INSERT INTO documents (id, application_id, operation_id, markdown, model,
                    resume_markdown, resume_version, created_at)
                VALUES ('document-1', 'application-1', 'operation-0', '# Asha', 'a model', '# Asha', 1, 0);
                INSERT INTO application_events (id, application_id, kind, to_stage, made_by, created_at)
                VALUES ('event-1', 'application-1', 'logged', 'applied', 'user', 0),
                    ('event-2', 'application-2', 'started', 'queued', 'user', 0);
                INSERT INTO questions (key, label, options, asked_at)
                VALUES ('your tax id', 'Your tax ID', '[]', 0);
                INSERT INTO apply_runs (id, application_id, operation_id, status, code, source_url,
                    started_at, ended_at)
                VALUES ('run-1', 'application-1', 'operation-0', 'unconfirmed', 'submit_unconfirmed',
                    'https://a.b/c', 0, 0);
                INSERT INTO chats (id, title, face, created_at, updated_at)
                VALUES ('chat-1', '', 0, 0, 0), ('chat-2', '', 1, 0, 0);
                INSERT INTO form_answers (run_id, page, position, section, label, required, source,
                    answer, state)
                VALUES ('run-1', 1, 0, '', 'Email', 1, 'applicant', 'asha@example.com', 'filled');",
            )?;
            let trash = json!({ "tool": "jobs.trash", "args": { "id": "job-1" } });
            let restore = json!({ "tool": "jobs.restore", "args": { "id": "job-1" } });
            db.execute(
                "INSERT INTO chat_messages (id, chat_id, operation_id, role, body, card, card_state, created_at)
                VALUES ('step-1', 'chat-2', 'operation-0', 'tool', ?1, ?2, 'open', 0)",
                (
                    json!({ "say": "I tidy up.", "call": trash, "outcome": null }),
                    json!({ "about": [], "fields": [], "undo": [restore] }),
                ),
            )?;
            Ok(())
        })
        .await?;
    let fake = FakeLlm::start().await?;
    fake.script(streamed(
        "===SCORE===\n78\n===REASONS===\n- fit | a reason | \"a title\"\n===BREAKDOWN===\na table",
    ));
    fake.script(streamed("{\"titles\": [\"a title\"]}"));
    connect_to(&fake, &ctx).await?;
    let dispatcher = Dispatcher::start(ACTIONS, || ctx)?;
    for action in ACTIONS {
        let input = match action.name {
            "app.open_external" => json!({ "url": "https://a.b/c" }),
            "applications.add_manual" => json!({
                "title": "a title",
                "company": "a company",
                "stage": "applied",
                "applied_at": 0,
            }),
            "applicant.answer" => json!({ "key": "your tax id", "answer": "none" }),
            "applicant.draft" => json!({ "key": "your tax id", "draft": "no" }),
            "applicant.save" => json!({
                "first_name": "Asha",
                "last_name": "Verma",
                "preferred_name": "",
                "email": "asha@example.com",
                "phone": "+91 98765 43210",
                "street": "",
                "city": "Pune",
                "region": "Maharashtra",
                "postal_code": "",
                "country": "IN",
                "linkedin": "",
                "github": "",
                "website": "",
                "work_rights": [{ "country": "IN", "right": "unrestricted" }],
                "notice": { "type": "working", "days": 30 },
                "current_pay": null,
            }),
            "apply.get" | "apply.picture" | "apply.start" | "apply.steps" | "apply.take_over" => {
                json!({ "id": "application-1" })
            }
            "apply.change" => {
                json!({ "id": "application-1", "label": "Notice period", "answer": "60 days" })
            }
            "apply.pause" => json!({ "id": "application-1", "is_on": true }),
            "apply.code" => json!({ "id": "application-1", "code": "hQ7rTz2M" }),
            "apply.settle" => json!({ "run_id": "run-1", "sent": false }),
            "apply.show_pictures" => json!({ "run_id": "run-1" }),
            "applications.archive" | "applications.get" => json!({ "id": "application-1" }),
            "applications.remove" | "applications.restore" => json!({ "id": "application-2" }),
            "applications.move" => json!({ "id": "application-1", "stage": "offer" }),
            "applications.set_settled" => json!({ "id": "application-1", "is_settled": true }),
            "applications.update" => json!({ "id": "application-1", "notes": "a note" }),
            "browser.choose" => json!({ "id": "a-1", "option": "on" }),
            "browser.click" => json!({ "id": "a-1" }),
            "browser.navigate" => json!({ "url": "https://a.b/c" }),
            "browser.show" => json!({ "page": 1, "width": 756, "height": 469 }),
            "browser.input" => json!({ "page": 1, "events": [] }),
            "browser.hand_back" | "browser.take_control" => json!({ "page": 1 }),
            "browser.type" => json!({ "id": "a-1", "text": "a text" }),
            "browser.upload" => json!({ "id": "a-1", "document_id": "resume" }),
            "chats.delete" => json!({ "id": "chat-1" }),
            "chats.get" | "chats.read" => json!({ "id": "chat-2" }),
            "chats.rename" => json!({ "id": "chat-2", "title": "a name" }),
            "chats.send" => json!({ "id": "chat-2", "text": "Hello" }),
            "chats.set_level" => json!({ "id": "chat-2", "level": "read_only" }),
            "chats.undo" => json!({ "id": "chat-2", "message_id": "step-1" }),
            "documents.export_pdf" => json!({ "id": "no-document" }),
            "documents.generate" => json!({ "application_id": "application-1" }),
            "documents.get" => json!({ "id": "application-1" }),
            "documents.update" => json!({ "id": "document-1", "markdown": "# Asha Raman" }),
            "jobs.apply" => json!({ "id": "new-job" }),
            "resume.import" => json!({ "filename": "resume.txt", "bytes": "QWRh" }),
            "jobs.get" | "jobs.read" | "jobs.restore" | "jobs.trash" => json!({ "id": "job-1" }),
            "jobs.dismiss_duplicate" => json!({ "id": "job-1", "other_id": "job-2" }),
            "jobs.set_referrer" => json!({ "id": "job-1" }),
            "llm.providers.connect" => json!({ "provider": "anthropic", "key": "a-key" }),
            "llm.models.list" | "llm.providers.disconnect" => json!({ "provider": "anthropic" }),
            "llm.holds.retry" | "llm.providers.test" => json!({ "provider": "openrouter" }),
            "usage.summary" => json!({ "by": "day" }),
            "llm.routes.set" => json!({ "kind": "chat" }),
            "llm.routes.set_all" => json!({ "provider": "openrouter" }),
            "llm.subscriptions.check" => json!({ "provider": "claude" }),
            "operations.cancel" | "operations.get" | "operations.retry" => {
                json!({ "id": "operation-1" })
            }
            "scoring.rescore" => json!({ "id": "long-job", "price": price(&json!({})) }),
            "scoring.run" => json!({ "jobs": ["long-job"], "price": price(&json!({})) }),
            "scoring.score" => json!({
                "resume": "a resume",
                "posting": { "title": "a title", "description": "a".repeat(200) },
            }),
            "mail.attach" => json!({ "mail_id": "no-mail", "application_id": "application-1" }),
            "mail.connect" => json!({
                "address": "asha@example.com", "host": "localhost", "port": 1, "password": "a-password",
            }),
            "mail.seen" => json!({ "id": "application-1" }),
            "mail.sign_in" => {
                json!({ "provider": "microsoft", "goodbye": { "connected": "", "failed": "", "reasons": [], "back": "" } })
            }
            "onboarding.complete" => json!({ "step": "language" }),
            "asks.stop" | "contacts.never_ask" => json!({ "id": "nobody" }),
            "referrals.discover" => json!({ "id": "application-1" }),
            "referrals.resolve_company" => json!({ "id": "application-1" }),
            "referrals.start" => json!({ "id": "new-job" }),
            "places.suggest" | "titles.suggest" => json!({ "text": "a" }),
            "resume.save" => json!({ "markdown": "# Asha Raman", "source_format": "typed" }),
            "sources.follow" => json!({ "company": "https://jobs.lever.co/acme" }),
            "sources.set_enabled" => json!({ "source": "naukri", "is_enabled": false }),
            "sources.unfollow" => json!({ "url": "https://jobs.lever.co/acme" }),
            _ => json!({}),
        };
        let schema = serde_json::to_value((action.input_schema)())?;
        let mut required = names(schema.get("required"));
        if action.name == "llm.providers.connect" {
            required.insert("key".to_owned());
        }
        assert_eq!(required, keys(Some(&input)), "{}", action.name);
        let answer = dispatcher.dispatch(action.name, input).await;
        if action.name == "operations.retry" {
            let no_kind_ships_yet = answer.map_err(|error| error.code());
            assert_eq!(no_kind_ships_yet, Err(ErrorCode::UnknownKind));
            continue;
        }
        let on_a_page = [
            "browser.hand_back",
            "browser.input",
            "browser.show",
            "browser.take_control",
        ];
        if on_a_page.contains(&action.name) {
            let no_run_is_on = answer.map_err(|error| error.code());
            assert_eq!(no_run_is_on, Err(ErrorCode::PageClosed));
            continue;
        }
        if action.name == "documents.export_pdf" {
            let starts_no_chrome = answer.map_err(|error| error.code());
            assert_eq!(starts_no_chrome, Err(ErrorCode::UnknownDocument));
            continue;
        }
        if action.name == "apply.code" {
            let no_form_waits = answer.map_err(|error| error.code());
            assert_eq!(no_form_waits, Err(ErrorCode::InvalidInput));
            continue;
        }
        let is_for_the_window = ["browser.hide", "browser.pages", "browser.status"];
        if action.name.starts_with("browser.") && !is_for_the_window.contains(&action.name) {
            let has_no_page = answer.map_err(|error| error.code());
            assert_eq!(has_no_page, Err(ErrorCode::NoPage), "{}", action.name);
            continue;
        }
        if action.name == "apply.start" {
            let opens_no_form = answer.map_err(|error| error.code());
            assert_eq!(opens_no_form, Err(ErrorCode::AlreadySent));
            continue;
        }
        if action.name == "applications.add_manual" {
            let names_no_job = answer.map_err(|error| error.code());
            assert_eq!(names_no_job, Err(ErrorCode::NoIdentity));
            continue;
        }
        let refused = match action.name {
            "mail.attach" => Some(ErrorCode::UnknownMail),
            "mail.check_now" | "mail.connect" => Some(ErrorCode::MailOff),
            "asks.stop" => Some(ErrorCode::AskIsOut),
            "contacts.sync" | "people.check" | "referrals.discover" | "referrals.start" => {
                Some(ErrorCode::PeopleOff)
            }
            "people.disconnect" => Some(ErrorCode::BrowserMissing),
            "referrals.resolve_company" => Some(ErrorCode::UnknownApplication),
            "mail.folders" => Some(ErrorCode::NoMailbox),
            "mail.sign_in" => Some(ErrorCode::MailUnregistered),
            _ => None,
        };
        if refused.is_some() {
            assert_eq!(answer.err().map(|error| error.code()), refused);
            continue;
        }
        let output = answer?;
        let mut schema = serde_json::to_value((action.output_schema)())?;
        if action.name == "resume.get" {
            schema = schema["$defs"]["Resume"].take();
        }
        assert_eq!(
            keys(Some(&output)),
            keys(schema.get("properties")),
            "{}",
            action.name
        );
        assert_eq!(
            names(schema.get("required")),
            keys(Some(&output)),
            "{}",
            action.name
        );
    }
    Ok(())
}

#[tokio::test]
async fn r1_3_app_info_returns_the_version_data_folder_os_arch_and_build()
-> Result<(), Box<dyn Error>> {
    let info = dispatcher()?.dispatch("app.info", json!({})).await?;
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    assert_eq!(
        info,
        json!({
            "version": identity().version,
            "data_dir": "data-dir-under-test",
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "build": build,
        })
    );
    Ok(())
}

#[tokio::test]
async fn r1_2_app_info_and_app_ready_refuse_an_input_field_they_do_not_take()
-> Result<(), Box<dyn Error>> {
    let dispatcher = dispatcher()?;
    for name in ["app.info", "app.ready"] {
        assert_eq!(
            dispatcher
                .dispatch(name, json!({ "verbose": true }))
                .await
                .map_err(|error| error.code()),
            Err(ErrorCode::InvalidInput),
            "{name}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r1_3_app_ready_answers_an_empty_object_each_time_and_changes_nothing()
-> Result<(), Box<dyn Error>> {
    let dispatcher = dispatcher()?;
    let info = dispatcher.dispatch("app.info", json!({})).await?;
    assert_eq!(
        dispatcher.dispatch("app.ready", json!({})).await?,
        json!({})
    );
    assert_eq!(
        dispatcher.dispatch("app.ready", json!({})).await?,
        json!({})
    );
    assert_eq!(dispatcher.dispatch("app.info", json!({})).await?, info);
    Ok(())
}
