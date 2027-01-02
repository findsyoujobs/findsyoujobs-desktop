use super::*;

#[test]
fn r11_47_a_model_has_to_say_whether_a_heading_names_another_person() {
    for (answer, names) in [
        (json!("another person"), Ok(true)),
        (json!("a person or a job"), Ok(true)),
        (json!("the employer's words"), Ok(false)),
        (json!("the title of a job"), Ok(false)),
        (json!("no person"), Ok(false)),
    ] {
        assert_eq!(names_another(&answer), names, "{answer}");
    }
    for other in [
        Value::Null,
        json!(""),
        json!("No person."),
        json!("Asha"),
        json!(true),
    ] {
        assert!(names_another(&other).is_err(), "{other}");
    }
}

#[test]
fn r11_47_the_prompt_holds_each_answer_that_the_app_takes() {
    for answer in NAMES_ANOTHER.iter().chain(&NAMES_NOBODY_ELSE) {
        assert!(PROMPT.contains(&format!("- \"{answer}\": ")), "{answer}");
    }
}
