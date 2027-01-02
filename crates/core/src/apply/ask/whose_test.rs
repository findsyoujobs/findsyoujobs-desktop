use super::*;

/// Haiku gave null for a street and a phone of the candidate on 2 of 52 recorded forms.
#[test]
fn r11_4_a_model_has_to_say_whose_contact_it_is() {
    let says = |answer: Value| {
        whose(&Answer {
            id: 1,
            answer,
            evidence: String::new(),
        })
    };
    assert!(matches!(says(json!("candidate")), Ok(Some(Given::Own))));
    assert!(matches!(says(json!("unsure")), Ok(Some(Given::Unsure))));
    assert!(matches!(says(json!("somebody else")), Ok(None)));
    for other in [Value::Null, json!(""), json!("Asha Verma"), json!(true)] {
        assert!(says(other.clone()).is_err(), "{other}");
    }
}
