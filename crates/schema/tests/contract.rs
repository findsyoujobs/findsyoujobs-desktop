#![recursion_limit = "256"]

use std::collections::BTreeSet;
use std::error::Error;
use std::path::Path;

use findsyoujobs_core::app::NoInput;
use findsyoujobs_core::dispatch::{
    ACTIONS, ActionSpec, Agent, Cost, Ctx, Reversibility, json_call, schema,
};
use findsyoujobs_core::error::CoreError;
use findsyoujobs_core::event::CORE_EVENT;
use findsyoujobs_schema::{ContractError, contract};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Value, json};

type Outcome = Result<(), Box<dyn Error>>;

const COMMITTED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src/api/schema.json");

fn keys(object: &Value) -> BTreeSet<&str> {
    object
        .as_object()
        .map(|map| map.keys().map(String::as_str).collect())
        .unwrap_or_default()
}

fn target<'a>(contract: &'a Value, reference: &Value) -> Option<&'a Value> {
    let name = reference.get("$ref")?.as_str()?.strip_prefix("#/$defs/")?;
    contract.get("$defs")?.get(name)
}

#[test]
fn r1_6_every_action_in_the_table_has_an_input_and_an_output_schema() -> Outcome {
    let contract = contract(ACTIONS)?;
    let actions = &contract["properties"]["actions"];
    assert_eq!(
        keys(&actions["properties"]),
        ACTIONS.iter().map(|action| action.name).collect()
    );
    for action in ACTIONS {
        let call = &actions["properties"][action.name]["properties"];
        for side in ["input", "output"] {
            let schema = target(&contract, &call[side])
                .ok_or(format!("{}'s {side} names no schema", action.name))?;
            let object = match &schema["anyOf"][0] {
                Value::Null => schema,
                or_null => target(&contract, or_null)
                    .ok_or(format!("{}'s {side} names no schema", action.name))?,
            };
            assert_eq!(object["type"], json!("object"), "{} {side}", action.name);
        }
    }
    Ok(())
}

#[test]
fn r1_6_the_committed_schema_json_is_what_the_core_writes_now() -> Outcome {
    let committed: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(COMMITTED))?)?;
    assert!(
        committed == contract(ACTIONS)?,
        "ui/src/api/schema.json differs from the core's types. Run `pnpm codegen` and commit the result"
    );
    Ok(())
}

#[test]
fn r1_6_the_contract_holds_the_error_codes_the_events_and_their_channel() -> Outcome {
    let contract = contract(ACTIONS)?;
    let properties = &contract["properties"];
    assert_eq!(
        target(&contract, &properties["error_code"]).map(|codes| &codes["enum"]),
        Some(&Value::from(vec![
            "unknown_action",
            "invalid_input",
            "invalid_output",
            "action_panicked",
            "link_refused",
            "link_not_opened",
            "folder_not_opened",
            "unknown_kind",
            "no_lane",
            "unknown_operation",
            "not_retryable",
            "retry_from_surface",
            "run_panicked",
            "cancel_forced",
            "database_too_new",
            "database_unreadable",
            "data_folder_unwritable",
            "backup_failed",
            "migration_failed",
            "store_panicked",
            "store_failed",
            "auth_failed",
            "key_limit",
            "credits_out",
            "refused_content",
            "quota_exceeded",
            "extra_usage_off",
            "paused",
            "rate_limited",
            "provider_error",
            "timeout",
            "empty_reply",
            "network",
            "reply_cut",
            "reply_too_large",
            "model_unavailable",
            "bad_request",
            "unknown_reply",
            "cancelled",
            "no_model",
            "provider_changed",
            "price_reached",
            "no_resume",
            "address_invalid",
            "key_invalid",
            "key_missing",
            "cli_missing",
            "cli_signed_out",
            "cli_pays_per_call",
            "cli_overridden",
            "cli_started_on_key",
            "cli_unsupported",
            "keychain_unavailable",
            "score_unparseable",
            "posting_closed",
            "posting_empty",
            "resume_flat",
            "document_unparseable",
            "gate_failed",
            "unknown_document",
            "document_superseded",
            "browser_missing",
            "browser_too_old",
            "browser_failed",
            "browser_timed_out",
            "page_closed",
            "file_not_written",
            "titles_unparseable",
            "no_title",
            "doc_format_unsupported",
            "doc_too_large",
            "doc_empty",
            "doc_no_text",
            "doc_unreadable",
            "doc_unsafe",
            "doc_password_protected",
            "doc_timed_out",
            "text_not_utf8",
            "pages_no_preview",
            "pdf_no_text",
            "unknown_job",
            "board_unknown",
            "board_closed",
            "board_unreachable",
            "board_busy",
            "board_unreadable",
            "board_timed_out",
            "board_refused",
            "board_incomplete",
            "no_identity",
            "not_a_web_link",
            "already_tracked",
            "unknown_application",
            "unknown_question",
            "needs_answer",
            "answer_not_offered",
            "file_needed",
            "name_needed",
            "account_needed",
            "captcha_shown",
            "email_code_needed",
            "form_not_found",
            "form_stuck",
            "banner_stays",
            "field_not_filled",
            "upload_unfinished",
            "submit_refused",
            "submit_unconfirmed",
            "stopped_before_submit",
            "request_held_back",
            "already_sent",
            "form_on_its_way",
            "application_rejected",
            "no_link",
            "resume_not_written",
            "answers_unparseable",
            "mail_off",
            "no_mailbox",
            "mail_refused",
            "mail_denied",
            "mail_app_refused",
            "mail_unregistered",
            "mail_unreachable",
            "mail_unreadable",
            "mail_timeout",
            "mail_unparseable",
            "mail_gone",
            "mail_moved",
            "unknown_mail",
            "email_invalid",
            "phone_invalid",
            "unknown_chat",
            "agent_unparseable",
            "too_many_calls",
            "turn_stopped",
            "only_the_user",
            "autopilot_off",
            "no_sending",
            "read_only",
            "no_page",
            "no_click",
            "no_choose",
            "no_type",
            "no_upload",
            "element_expired",
            "people_off",
            "people_signed_out",
            "people_checkpoint",
            "people_paused",
            "person_gone",
            "site_changed",
            "ask_is_out"
        ]))
    );
    let events = target(&contract, &properties["event"]).ok_or("the event names no schema")?;
    let changed = &events["oneOf"][0];
    let browser = &events["oneOf"][1];
    let applications = &events["oneOf"][2];
    let pages = &events["oneOf"][3];
    let scan = &events["oneOf"][4];
    let chat = &events["oneOf"][5];
    let people = &events["oneOf"][6];
    let settings = &events["oneOf"][7];
    assert_eq!(events["oneOf"].as_array().map(Vec::len), Some(8));
    assert_eq!(scan["properties"]["type"]["const"], json!("scan.changed"));
    assert_eq!(keys(&scan["properties"]), BTreeSet::from(["type"]));
    assert_eq!(
        settings["properties"]["type"]["const"],
        json!("settings.changed")
    );
    assert_eq!(keys(&settings["properties"]), BTreeSet::from(["type"]));
    assert_eq!(chat["properties"]["type"]["const"], json!("chat.changed"));
    assert_eq!(keys(&chat["properties"]), BTreeSet::from(["type", "id"]));
    assert_eq!(
        browser["properties"]["type"]["const"],
        json!("browser.status_changed")
    );
    assert_eq!(keys(&browser["properties"]), BTreeSet::from(["type"]));
    assert_eq!(
        pages["properties"]["type"]["const"],
        json!("browser.pages_changed")
    );
    assert_eq!(
        people["properties"]["type"]["const"],
        json!("people.changed")
    );
    assert_eq!(
        applications["properties"]["type"]["const"],
        json!("applications.changed")
    );
    assert_eq!(keys(&applications["properties"]), BTreeSet::from(["type"]));
    assert_eq!(
        changed["properties"]["type"]["const"],
        json!("operation.changed")
    );
    let fields = BTreeSet::from([
        "type",
        "id",
        "kind",
        "state",
        "progress",
        "progress_note",
        "error_code",
    ]);
    assert_eq!(keys(&changed["properties"]), fields);
    let required = changed["required"].as_array().ok_or("no required list")?;
    assert_eq!(
        required
            .iter()
            .filter_map(Value::as_str)
            .collect::<BTreeSet<_>>(),
        fields
    );
    assert_eq!(properties["event_channel"], json!({ "const": CORE_EVENT }));
    Ok(())
}

const TWO_EVENTS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/scripts/fixtures/two-events.json"
);

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Verdict {
    Done,
    Failed,
}

#[derive(Serialize, JsonSchema)]
#[serde(tag = "type")]
#[schemars(rename = "Event")]
enum TwoEvents {
    #[serde(rename = "operation.progress")]
    Progress {
        operation_id: String,
        done: u32,
        total: u32,
    },
    #[serde(rename = "operation.finished")]
    Finished {
        operation_id: String,
        verdict: Verdict,
    },
}

#[test]
fn r1_6_the_codegen_fixture_holds_the_schema_schemars_writes_for_2_events_with_payloads() -> Outcome
{
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(TWO_EVENTS))?)?;
    let written = schema::<TwoEvents>().to_value();
    assert!(
        fixture == written,
        "ui/scripts/fixtures/two-events.json differs from what schemars writes for 2 events now:\n{}",
        serde_json::to_string_pretty(&written)?
    );
    Ok(())
}

const DESCRIBED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/scripts/fixtures/described.json"
);

/// Why a step stopped.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum EndReason {
    /// The candidate stopped it.
    Stopped,
    TimedOut,
    /// The site refused it.
    ///
    /// The site's page named no cause.
    Refused,
}

/// A message about a step, tagged by `type`.
#[derive(Serialize, JsonSchema)]
#[serde(tag = "type")]
#[schemars(rename = "Event")]
enum DescribedEvents {
    /// A step ended.
    #[serde(rename = "step.ended")]
    Ended {
        /// The step's id.
        step_id: String,
        /// Why the step ended.
        reason: EndReason,
    },
    /// A step started on the pages that match `jobs/*/apply`.
    #[serde(rename = "step.started")]
    Started {
        /// The step's id, as `step/*/id`.
        step_id: String,
    },
}

#[test]
fn r1_6_the_codegen_fixture_holds_the_schema_schemars_writes_for_described_types() -> Outcome {
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(DESCRIBED))?)?;
    let written = schema::<DescribedEvents>().to_value();
    assert!(
        fixture == written,
        "ui/scripts/fixtures/described.json differs from what schemars writes for described types now:\n{}",
        serde_json::to_string_pretty(&written)?
    );
    Ok(())
}

#[test]
fn r1_6_the_described_fixture_events_serialize_as_objects_tagged_by_type() -> Outcome {
    let events = [
        DescribedEvents::Ended {
            step_id: "step-1".into(),
            reason: EndReason::Refused,
        },
        DescribedEvents::Ended {
            step_id: "step-2".into(),
            reason: EndReason::TimedOut,
        },
        DescribedEvents::Ended {
            step_id: "step-3".into(),
            reason: EndReason::Stopped,
        },
        DescribedEvents::Started {
            step_id: "step-4".into(),
        },
    ];
    let written = events
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        written,
        [
            json!({ "type": "step.ended", "step_id": "step-1", "reason": "refused" }),
            json!({ "type": "step.ended", "step_id": "step-2", "reason": "timed_out" }),
            json!({ "type": "step.ended", "step_id": "step-3", "reason": "stopped" }),
            json!({ "type": "step.started", "step_id": "step-4" }),
        ]
    );
    Ok(())
}

#[test]
fn r1_6_the_2_fixture_events_serialize_as_objects_tagged_by_type() -> Outcome {
    let events = [
        TwoEvents::Progress {
            operation_id: "op-1".into(),
            done: 2,
            total: 5,
        },
        TwoEvents::Finished {
            operation_id: "op-1".into(),
            verdict: Verdict::Done,
        },
        TwoEvents::Finished {
            operation_id: "op-2".into(),
            verdict: Verdict::Failed,
        },
    ];
    let written = events
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        written,
        [
            json!({ "type": "operation.progress", "operation_id": "op-1", "done": 2, "total": 5 }),
            json!({ "type": "operation.finished", "operation_id": "op-1", "verdict": "done" }),
            json!({ "type": "operation.finished", "operation_id": "op-2", "verdict": "failed" }),
        ]
    );
    Ok(())
}

#[test]
fn r1_6_a_nested_type_keeps_its_own_name_in_the_contract() -> Outcome {
    let contract = contract(ACTIONS)?;
    assert_eq!(
        contract["$defs"]["AppInfo"]["properties"]["build"],
        json!({ "$ref": "#/$defs/Build" })
    );
    assert_eq!(
        contract["$defs"]["Build"]["enum"],
        json!(["release", "debug"])
    );
    Ok(())
}

mod first {
    use super::{JsonSchema, Serialize};

    #[derive(Serialize, JsonSchema)]
    pub struct Same {
        pub text: String,
    }
}

mod second {
    use super::{JsonSchema, Serialize};

    #[derive(Serialize, JsonSchema)]
    pub struct Same {
        pub count: u32,
    }
}

async fn first_same(_ctx: Ctx, _input: NoInput) -> Result<first::Same, CoreError> {
    Ok(first::Same { text: "a".into() })
}

async fn second_same(_ctx: Ctx, _input: NoInput) -> Result<second::Same, CoreError> {
    Ok(second::Same { count: 1 })
}

static TWO_TYPES_ONE_NAME: &[ActionSpec] = &[
    ActionSpec {
        name: "test.first",
        description: "Returns the first type named Same",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        input_schema: schema::<NoInput>,
        output_schema: schema::<first::Same>,
        call: |ctx, input| json_call(ctx, input, first_same),
    },
    ActionSpec {
        name: "test.second",
        description: "Returns the second type named Same",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        input_schema: schema::<NoInput>,
        output_schema: schema::<second::Same>,
        call: |ctx, input| json_call(ctx, input, second_same),
    },
];

#[test]
fn r1_6_2_different_types_with_1_name_stop_the_contract_naming_it() {
    assert_eq!(
        contract(TWO_TYPES_ONE_NAME).err(),
        Some(ContractError::TwoSchemasOneName("Same".into()))
    );
}

static AN_UNTITLED_OUTPUT: &[ActionSpec] = &[ActionSpec {
    name: "test.untitled",
    description: "Returns a schema with no title",
    cost: Cost::Free,
    reversibility: Reversibility::Read,
    autonomy: None,
    agent: Agent::AtEveryLevel,
    input_schema: schema::<NoInput>,
    output_schema: || schemars::Schema::from(true),
    call: |ctx, input| json_call(ctx, input, first_same),
}];

#[test]
fn r1_6_a_schema_with_no_title_stops_the_contract_naming_its_action() {
    assert_eq!(
        contract(AN_UNTITLED_OUTPUT).err(),
        Some(ContractError::Untitled("test.untitled".into()))
    );
}

#[test]
fn r1_6_each_contract_error_says_which_schema_stops_it() {
    assert_eq!(
        ContractError::Untitled("test.untitled".into()).to_string(),
        "a schema of test.untitled has no title"
    );
    assert_eq!(
        ContractError::TwoSchemasOneName("Same".into()).to_string(),
        "2 different schemas are both named Same"
    );
}
