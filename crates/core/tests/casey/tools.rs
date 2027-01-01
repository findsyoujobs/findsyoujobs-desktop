use findsyoujobs_core::dispatch::{ACTIONS, Agent, Cost};
use findsyoujobs_store::Connection;
use serde_json::{Deserializer, Value, json};

use super::turn::told;
use super::{App, Outcome, calls, says, shown};

#[tokio::test]
async fn r13_1_the_model_gets_each_action_but_the_excluded_ones_and_nothing_else() -> Outcome {
    let app = App::new().await?;
    app.asked("Hello", &[says("Hello.")]).await?;
    let requests = app.fake.requests();
    let request = requests.last().ok_or("no request")?.json()?;
    let system = request["messages"][0]["content"]
        .as_str()
        .ok_or("no system text")?;
    let (_, list) = system.split_once("\nTools:\n\n").ok_or("no tools")?;
    let (tools, types) = list.split_once("\n\nTypes:\n\n").ok_or("no types")?;
    let told: Vec<&str> = tools
        .lines()
        .filter_map(|line| line.strip_prefix("- ")?.split(' ').next())
        .collect();
    let expected: Vec<&str> = ACTIONS
        .iter()
        .filter(|action| !matches!(action.agent, Agent::Excluded(_) | Agent::Withheld(..)))
        .map(|action| action.name)
        .collect();
    assert_eq!(told, expected);
    for withheld in [
        "browser.click",
        "browser.choose",
        "browser.type",
        "browser.upload",
    ] {
        assert!(!system.contains(withheld), "{system}");
    }
    let paid = ACTIONS.iter().filter(|action| action.cost != Cost::Free);
    for action in paid.filter(|action| told.contains(&action.name)) {
        assert!(
            !tools.contains(&format!("- {} (cost: free)", action.name)),
            "{}",
            action.name
        );
    }
    assert!(tools.contains("Input: \"JobQuery\""), "{tools}");
    assert!(types.contains("- JobQuery: {"), "{types}");
    assert!(types.contains("\"posted_within_days\""), "{types}");
    assert!(
        types.contains("- JobTab: "),
        "a type that a type names: {types}"
    );
    Ok(())
}

#[tokio::test]
async fn j13_3_a_tool_that_casey_may_not_call_fails_with_its_code_and_the_turn_goes_on() -> Outcome
{
    let app = App::new().await?;
    let yes = json!({ "id": "a-1", "option": "Yes" });
    let name = json!({ "id": "a-1", "text": "Asha" });
    let own = json!({ "id": "a-1", "document_id": "resume" });
    let resume = json!({ "markdown": "# Me", "source_format": "typed", "source_filename": null });
    let chat = app
        .asked(
            "Do all of it",
            &[
                calls("I look.", "jobs.eat", json!({})),
                calls("I list.", "jobs.list", json!({ "colour": "red" })),
                calls("I save.", "resume.save", resume),
                calls("I press it.", "browser.click", json!({ "id": "a-1" })),
                calls("I say yes.", "browser.choose", yes),
                calls("I write.", "browser.type", name),
                calls("I attach it.", "browser.upload", own),
                says("I can't change your resume."),
            ],
        )
        .await?;
    let step = |text: &str, code: &str| ("tool".to_owned(), text.to_owned(), code.to_owned());
    assert_eq!(
        shown(&chat)[1..8],
        [
            step("I look.", "unknown_action"),
            step("I list.", "invalid_input"),
            step("I save.", "only_the_user"),
            step("I press it.", "no_click"),
            step("I say yes.", "no_choose"),
            step("I write.", "no_type"),
            step("I attach it.", "no_upload"),
        ]
    );
    assert!(
        app.call("resume.get", json!({})).await?.is_null()
            || app.call("resume.get", json!({})).await?["resume"].is_null()
    );
    let last = app
        .fake
        .requests()
        .pop()
        .ok_or("no request")?
        .json()?
        .to_string();
    assert!(last.contains("only the user edits their resume"), "{last}");
    Ok(())
}

/// 2 calls in the last millisecond of November, then 48 in December, all on the plan.
const CALLS: &str = "WITH RECURSIVE number(n) AS (
        SELECT 1 UNION ALL SELECT n + 1 FROM number WHERE n < 50
    )
    INSERT INTO llm_calls (id, kind, provider, model, tokens_in, tokens_out, cost_usd, cost_source,
        state, created_at)
    SELECT 'call ' || n,
        CASE WHEN n <= 33 THEN 'apply' WHEN n <= 49 THEN 'tailor' ELSE 'extract' END,
        'claude', 'claude-sonnet-5-6', 1000 * n, 10 * n, 0.5, 'plan', 'ok',
        unixepoch('2026-12-01', 'utc') * 1000 + CASE WHEN n <= 2 THEN -1 ELSE (n - 3) * 60000 END
    FROM number";

/// What `usage.summary` gives Casey's model for this span, with the text that tells it what the span is.
async fn used(by: &str) -> Outcome<(String, Value)> {
    let app = App::new().await?;
    let keep = |db: &Connection| Ok(db.execute_batch(CALLS)?);
    app.ctx.store.write(keep).await?;
    let looks = calls("I look it up.", "usage.summary", json!({ "by": by }));
    app.asked("What did AI cost me this month?", &[looks, says("$0.")])
        .await?;
    let request = app.fake.requests().pop().ok_or("no request")?;
    let system = request.json()?["messages"][0]["content"].to_string();
    let last = told(&request)?;
    let answer = last
        .iter()
        .find_map(|(_, text)| text.split_once("returned]\n"));
    let (_, answer) = answer.ok_or_else(|| format!("no answer of the tool: {last:?}"))?;
    let mut answer = Deserializer::from_str(answer).into_iter::<Value>();
    Ok((system, answer.next().ok_or("an empty answer")??))
}

const OWN_CALL: (i64, i64) = (2_400, 310);

#[tokio::test]
async fn casey_reads_the_calls_and_the_tokens_of_this_month_as_the_app_kept_them() -> Outcome {
    let (_, used) = used("day").await?;
    let of_december: i64 = (3..=50).sum();
    assert_eq!(used["total"]["calls"], 49);
    assert_eq!(used["total"]["plan"], 48);
    assert_eq!(used["total"]["tokens_in"], 1_000 * of_december + OWN_CALL.0);
    assert_eq!(used["total"]["tokens_out"], 10 * of_december + OWN_CALL.1);
    let kinds = used["kinds"].as_array().ok_or("no kinds")?;
    let mut kinds: Vec<_> = kinds
        .iter()
        .map(|kind| (kind["kind"].as_str(), kind["used"]["calls"].as_i64()))
        .collect();
    kinds.sort_unstable();
    let counted = [("apply", 31), ("chat", 1), ("extract", 1), ("tailor", 16)];
    assert_eq!(
        kinds,
        counted.map(|(kind, calls)| (Some(kind), Some(calls)))
    );
    Ok(())
}

#[tokio::test]
async fn casey_reads_that_the_totals_by_month_go_back_to_the_first_call() -> Outcome {
    let (system, used) = used("month").await?;
    assert_eq!(used["total"]["calls"], 51);
    assert!(
        system.contains("this month by day") && system.contains("since the first call by month"),
        "{system}"
    );
    Ok(())
}
