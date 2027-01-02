mod common;

use std::cell::Cell;
use std::error::Error;

use common::{context, start};

use findsyoujobs_core::app::NoInput;
use findsyoujobs_core::dispatch::{
    ACTIONS, ActionSpec, Agent, Cost, Ctx, Dispatcher, NoAutonomyRule, Reversibility, json_call,
    schema,
};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

type Outcome = Result<(), Box<dyn Error>>;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Echo {
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct Echoed {
    text: String,
}

async fn echo(_ctx: Ctx, input: Echo) -> Result<Echoed, CoreError> {
    if input.text.is_empty() {
        return Err(CoreError::new(ErrorCode::InvalidInput, "text is empty"));
    }
    Ok(Echoed { text: input.text })
}

async fn huge(_ctx: Ctx, _input: NoInput) -> Result<u128, CoreError> {
    Ok(u128::MAX)
}

#[expect(clippy::panic, reason = "the test needs an action that panics")]
async fn breaks(_ctx: Ctx, _input: NoInput) -> Result<bool, CoreError> {
    panic!("the test action broke")
}

#[expect(clippy::panic, reason = "the test needs an action that panics")]
async fn breaks_with(_ctx: Ctx, input: Echo) -> Result<bool, CoreError> {
    panic!("broke with {}", input.text)
}

#[expect(clippy::panic, reason = "the test needs an action that panics")]
async fn breaks_oddly(_ctx: Ctx, _input: NoInput) -> Result<bool, CoreError> {
    std::panic::panic_any(7_u8)
}

const ECHO: ActionSpec = ActionSpec {
    name: "test.echo",
    description: "Returns its text, and refuses empty text",
    cost: Cost::Free,
    reversibility: Reversibility::Read,
    autonomy: None,
    agent: Agent::AtEveryLevel,
    input_schema: schema::<Echo>,
    output_schema: schema::<Echoed>,
    call: |ctx, input| json_call(ctx, input, echo),
};

const HUGE: ActionSpec = ActionSpec {
    name: "test.huge",
    description: "Returns a number JSON can't hold",
    cost: Cost::Free,
    reversibility: Reversibility::Read,
    autonomy: None,
    agent: Agent::AtEveryLevel,
    input_schema: schema::<NoInput>,
    output_schema: schema::<u128>,
    call: |ctx, input| json_call(ctx, input, huge),
};

const SEND: ActionSpec = ActionSpec {
    name: "test.send",
    description: "Sends something nobody can take back",
    cost: Cost::Application,
    reversibility: Reversibility::Irreversible,
    autonomy: None,
    agent: Agent::AtEveryLevel,
    input_schema: schema::<Echo>,
    output_schema: schema::<Echoed>,
    call: |ctx, input| json_call(ctx, input, echo),
};

const BREAKS: ActionSpec = ActionSpec {
    name: "test.breaks",
    description: "Panics",
    cost: Cost::Free,
    reversibility: Reversibility::Read,
    autonomy: None,
    agent: Agent::AtEveryLevel,
    input_schema: schema::<NoInput>,
    output_schema: schema::<bool>,
    call: |ctx, input| json_call(ctx, input, breaks),
};

const BREAKS_WITH: ActionSpec = ActionSpec {
    name: "test.breaks_with",
    description: "Panics with a message that names its text",
    cost: Cost::Free,
    reversibility: Reversibility::Read,
    autonomy: None,
    agent: Agent::AtEveryLevel,
    input_schema: schema::<Echo>,
    output_schema: schema::<bool>,
    call: |ctx, input| json_call(ctx, input, breaks_with),
};

const BREAKS_ODDLY: ActionSpec = ActionSpec {
    name: "test.breaks_oddly",
    description: "Panics with a number, not text",
    cost: Cost::Free,
    reversibility: Reversibility::Read,
    autonomy: None,
    agent: Agent::AtEveryLevel,
    input_schema: schema::<NoInput>,
    output_schema: schema::<bool>,
    call: |ctx, input| json_call(ctx, input, breaks_oddly),
};

#[expect(
    clippy::panic,
    reason = "the test needs a call that panics before it returns a future"
)]
const BREAKS_AT_ONCE: ActionSpec = ActionSpec {
    name: "test.breaks_at_once",
    description: "Panics before it returns a future",
    cost: Cost::Free,
    reversibility: Reversibility::Read,
    autonomy: None,
    agent: Agent::AtEveryLevel,
    input_schema: schema::<NoInput>,
    output_schema: schema::<bool>,
    call: |_ctx, _input| panic!("the call broke at once"),
};

static TEST_ACTIONS: &[ActionSpec] = &[
    BREAKS,
    BREAKS_AT_ONCE,
    BREAKS_ODDLY,
    BREAKS_WITH,
    ECHO,
    HUGE,
];
static WITH_AN_UNGUARDED_SEND: &[ActionSpec] = &[ECHO, HUGE, SEND];
static WITH_AN_UNGUARDED_SEND_FIRST: &[ActionSpec] = &[SEND, ECHO, HUGE];
static WITH_AN_UNGUARDED_SEND_6TH: &[ActionSpec] = &[
    BREAKS,
    BREAKS_AT_ONCE,
    BREAKS_ODDLY,
    BREAKS_WITH,
    ECHO,
    SEND,
];
static WITH_AN_UNGUARDED_SEND_LAST_OF_40: [ActionSpec; 40] = {
    let mut table = [ECHO; 40];
    table[39] = SEND;
    table
};

fn refusal(actions: &'static [ActionSpec]) -> Result<Option<NoAutonomyRule>, Box<dyn Error>> {
    let (ctx, _folder) = context()?;
    Ok(Dispatcher::start(actions, || ctx).err())
}

#[tokio::test]
async fn r1_2_dispatch_runs_the_named_action_and_returns_its_output_as_json() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    assert_eq!(
        dispatcher
            .dispatch("test.echo", json!({ "text": "hello" }))
            .await,
        Ok(json!({ "text": "hello" }))
    );
    Ok(())
}

#[tokio::test]
async fn r1_2_an_unknown_action_returns_unknown_action_naming_it() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    assert_eq!(
        dispatcher.dispatch("test.nothing", json!({})).await,
        Err(CoreError::new(ErrorCode::UnknownAction, "test.nothing"))
    );
    Ok(())
}

#[tokio::test]
async fn r1_2_a_name_is_matched_exactly() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    for near_miss in ["test.Echo", "test.echo ", "test", "", "echo"] {
        assert_eq!(
            dispatcher
                .dispatch(near_miss, json!({ "text": "hello" }))
                .await
                .map_err(|error| error.code()),
            Err(ErrorCode::UnknownAction),
            "{near_miss:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r1_2_malformed_input_returns_invalid_input() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    for malformed in [
        json!("hello"),
        json!(42),
        json!(null),
        json!(["hello"]),
        json!({ "text": 42 }),
        json!({ "text": "hello", "extra": true }),
    ] {
        assert_eq!(
            dispatcher
                .dispatch("test.echo", malformed.clone())
                .await
                .map_err(|error| error.code()),
            Err(ErrorCode::InvalidInput),
            "{malformed}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r1_2_an_input_that_is_not_an_object_is_named_by_its_json_type_and_not_echoed() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    for (malformed, kind) in [
        (json!("x".repeat(100_000)), "a string"),
        (json!(42), "a number"),
        (json!(true), "a boolean"),
        (json!(null), "null"),
        (json!(["hello"]), "an array"),
    ] {
        assert_eq!(
            dispatcher.dispatch("test.echo", malformed).await,
            Err(CoreError::new(
                ErrorCode::InvalidInput,
                format!("the input must be a JSON object, not {kind}")
            ))
        );
    }
    Ok(())
}

#[tokio::test]
async fn r1_2_a_missing_field_returns_invalid_input_naming_the_field() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    let refused = dispatcher.dispatch("test.echo", json!({})).await;
    assert_eq!(
        refused.as_ref().map_err(|error| error.code()),
        Err(ErrorCode::InvalidInput)
    );
    assert!(
        refused.is_err_and(|error| error.detail().contains("`text`")),
        "the detail names the missing field"
    );
    Ok(())
}

#[tokio::test]
async fn r1_5_an_unknown_action_name_of_100_000_characters_is_cut_to_200_in_the_detail() -> Outcome
{
    let dispatcher = start(TEST_ACTIONS)?;
    assert_eq!(
        dispatcher
            .dispatch(&"x".repeat(100_000), json!({}))
            .await
            .map_err(|error| (error.code(), error.detail().to_owned())),
        Err((
            ErrorCode::UnknownAction,
            format!("{}... (cut from 100000 characters)", "x".repeat(200))
        ))
    );
    Ok(())
}

#[tokio::test]
async fn r1_5_an_unknown_field_name_of_100_000_characters_is_cut_to_200_in_the_detail() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    let mut input = json!({ "text": "hello" });
    input["y".repeat(100_000).as_str()] = json!(true);
    assert_eq!(
        dispatcher
            .dispatch("test.echo", input)
            .await
            .map_err(|error| (error.code(), error.detail().to_owned())),
        Err((
            ErrorCode::InvalidInput,
            format!(
                "unknown field `{}... (cut from 100033 characters)",
                "y".repeat(185)
            )
        ))
    );
    Ok(())
}

#[tokio::test]
async fn r1_2_an_error_the_action_returns_reaches_the_caller_unchanged() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    assert_eq!(
        dispatcher
            .dispatch("test.echo", json!({ "text": "" }))
            .await,
        Err(CoreError::new(ErrorCode::InvalidInput, "text is empty"))
    );
    Ok(())
}

#[tokio::test]
async fn r1_2_an_output_json_can_not_hold_returns_invalid_output() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    assert_eq!(
        dispatcher
            .dispatch("test.huge", json!({}))
            .await
            .map_err(|error| error.code()),
        Err(ErrorCode::InvalidOutput)
    );
    Ok(())
}

#[tokio::test]
async fn r1_5_a_panic_in_an_action_returns_action_panicked_naming_the_action() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    assert_eq!(
        dispatcher.dispatch("test.breaks", json!({})).await,
        Err(CoreError::new(
            ErrorCode::ActionPanicked,
            "test.breaks panicked: the test action broke"
        ))
    );
    Ok(())
}

#[tokio::test]
async fn r1_5_a_panic_with_a_formatted_message_keeps_the_message() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    assert_eq!(
        dispatcher
            .dispatch("test.breaks_with", json!({ "text": "a reason" }))
            .await,
        Err(CoreError::new(
            ErrorCode::ActionPanicked,
            "test.breaks_with panicked: broke with a reason"
        ))
    );
    Ok(())
}

#[tokio::test]
async fn r1_5_a_call_that_panics_before_it_returns_a_future_returns_action_panicked() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    assert_eq!(
        dispatcher.dispatch("test.breaks_at_once", json!({})).await,
        Err(CoreError::new(
            ErrorCode::ActionPanicked,
            "test.breaks_at_once panicked: the call broke at once"
        ))
    );
    Ok(())
}

#[tokio::test]
async fn r1_5_a_panic_whose_payload_is_not_text_still_names_the_action() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    assert_eq!(
        dispatcher.dispatch("test.breaks_oddly", json!({})).await,
        Err(CoreError::new(
            ErrorCode::ActionPanicked,
            "test.breaks_oddly panicked"
        ))
    );
    Ok(())
}

#[tokio::test]
async fn r1_5_the_dispatcher_still_answers_after_an_action_panicked() -> Outcome {
    let dispatcher = start(TEST_ACTIONS)?;
    assert!(dispatcher.dispatch("test.breaks", json!({})).await.is_err());
    assert_eq!(
        dispatcher
            .dispatch("test.echo", json!({ "text": "hello" }))
            .await,
        Ok(json!({ "text": "hello" }))
    );
    Ok(())
}

#[test]
fn r1_4_an_irreversible_action_with_no_autonomy_rule_stops_the_start_naming_it() -> Outcome {
    assert_eq!(
        refusal(WITH_AN_UNGUARDED_SEND)?,
        Some(NoAutonomyRule {
            action: "test.send"
        })
    );
    Ok(())
}

#[test]
fn r1_4_the_refusal_names_the_action_in_its_message() -> Outcome {
    assert!(
        refusal(WITH_AN_UNGUARDED_SEND)?
            .is_some_and(|refusal| refusal.to_string().contains("test.send"))
    );
    Ok(())
}

#[test]
fn r1_4_an_irreversible_action_first_in_the_table_stops_the_start() -> Outcome {
    assert_eq!(
        refusal(WITH_AN_UNGUARDED_SEND_FIRST)?,
        Some(NoAutonomyRule {
            action: "test.send"
        })
    );
    Ok(())
}

#[test]
fn r1_4_an_irreversible_action_6th_in_the_table_stops_the_start() -> Outcome {
    assert_eq!(
        refusal(WITH_AN_UNGUARDED_SEND_6TH)?,
        Some(NoAutonomyRule {
            action: "test.send"
        })
    );
    Ok(())
}

#[test]
fn r1_4_an_irreversible_action_last_in_a_table_of_40_stops_the_start() -> Outcome {
    assert_eq!(
        refusal(&WITH_AN_UNGUARDED_SEND_LAST_OF_40)?,
        Some(NoAutonomyRule {
            action: "test.send"
        })
    );
    Ok(())
}

#[test]
fn r1_4_a_refused_start_never_builds_the_context() -> Outcome {
    let (ctx, _folder) = context()?;
    let built = Cell::new(false);
    let refused = Dispatcher::start(WITH_AN_UNGUARDED_SEND, || {
        built.set(true);
        ctx
    });
    assert!(refused.is_err());
    assert!(
        !built.get(),
        "the start built the context of a refused table"
    );
    Ok(())
}

#[test]
fn r1_4_a_table_with_no_irreversible_action_starts() -> Outcome {
    assert_eq!(refusal(TEST_ACTIONS)?, None);
    Ok(())
}

#[test]
fn r1_4_the_shipped_table_starts() -> Outcome {
    assert_eq!(refusal(ACTIONS)?, None);
    Ok(())
}

#[test]
fn r1_5_a_detail_of_200_characters_stays_whole_and_a_longer_one_is_cut_to_200() {
    let at_the_limit = "€".repeat(200);
    assert_eq!(
        CoreError::new(ErrorCode::InvalidInput, at_the_limit.clone()).detail(),
        at_the_limit
    );
    assert_eq!(
        CoreError::new(ErrorCode::InvalidInput, "€".repeat(201)).detail(),
        format!("{at_the_limit}... (cut from 201 characters)")
    );
}

#[test]
fn r1_5_an_error_crosses_as_a_snake_case_code_and_a_detail() {
    let codes = [
        (ErrorCode::UnknownAction, "unknown_action"),
        (ErrorCode::InvalidInput, "invalid_input"),
        (ErrorCode::InvalidOutput, "invalid_output"),
        (ErrorCode::ActionPanicked, "action_panicked"),
        (ErrorCode::LinkRefused, "link_refused"),
        (ErrorCode::LinkNotOpened, "link_not_opened"),
        (ErrorCode::FolderNotOpened, "folder_not_opened"),
        (ErrorCode::NoLane, "no_lane"),
        (ErrorCode::DatabaseTooNew, "database_too_new"),
        (ErrorCode::DatabaseUnreadable, "database_unreadable"),
        (ErrorCode::DataFolderUnwritable, "data_folder_unwritable"),
        (ErrorCode::BackupFailed, "backup_failed"),
        (ErrorCode::MigrationFailed, "migration_failed"),
        (ErrorCode::StorePanicked, "store_panicked"),
        (ErrorCode::StoreFailed, "store_failed"),
        (ErrorCode::AuthFailed, "auth_failed"),
        (ErrorCode::KeyLimit, "key_limit"),
        (ErrorCode::CreditsOut, "credits_out"),
        (ErrorCode::RefusedContent, "refused_content"),
        (ErrorCode::QuotaExceeded, "quota_exceeded"),
        (ErrorCode::RateLimited, "rate_limited"),
        (ErrorCode::ProviderError, "provider_error"),
        (ErrorCode::Timeout, "timeout"),
        (ErrorCode::EmptyReply, "empty_reply"),
        (ErrorCode::Network, "network"),
        (ErrorCode::ReplyCut, "reply_cut"),
        (ErrorCode::ReplyTooLarge, "reply_too_large"),
        (ErrorCode::ModelUnavailable, "model_unavailable"),
        (ErrorCode::BadRequest, "bad_request"),
        (ErrorCode::UnknownReply, "unknown_reply"),
        (ErrorCode::Cancelled, "cancelled"),
        (ErrorCode::DocFormatUnsupported, "doc_format_unsupported"),
        (ErrorCode::DocTooLarge, "doc_too_large"),
        (ErrorCode::DocEmpty, "doc_empty"),
        (ErrorCode::DocNoText, "doc_no_text"),
        (ErrorCode::DocUnreadable, "doc_unreadable"),
        (ErrorCode::DocUnsafe, "doc_unsafe"),
        (ErrorCode::DocPasswordProtected, "doc_password_protected"),
        (ErrorCode::DocTimedOut, "doc_timed_out"),
        (ErrorCode::TextNotUtf8, "text_not_utf8"),
        (ErrorCode::PagesNoPreview, "pages_no_preview"),
        (ErrorCode::PdfNoText, "pdf_no_text"),
        (ErrorCode::UnknownJob, "unknown_job"),
        (ErrorCode::BoardUnknown, "board_unknown"),
        (ErrorCode::BoardClosed, "board_closed"),
        (ErrorCode::BoardUnreachable, "board_unreachable"),
        (ErrorCode::BoardBusy, "board_busy"),
        (ErrorCode::BoardUnreadable, "board_unreadable"),
        (ErrorCode::BoardTimedOut, "board_timed_out"),
        (ErrorCode::BoardRefused, "board_refused"),
        (ErrorCode::BoardIncomplete, "board_incomplete"),
    ];
    for (code, text) in codes {
        assert_eq!(
            serde_json::to_value(CoreError::new(code, "what went wrong")).ok(),
            Some(json!({ "code": text, "detail": "what went wrong" }))
        );
    }
}

#[test]
fn r1_5_an_error_in_the_log_names_its_code_and_its_detail() {
    assert_eq!(
        CoreError::new(ErrorCode::LinkRefused, "what went wrong").to_string(),
        "LinkRefused: what went wrong"
    );
}
