use findsyoujobs_core::dispatch::{ACTIONS, Agent, Cost};
use serde_json::json;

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
