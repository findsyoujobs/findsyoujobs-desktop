use super::*;

#[test]
fn a_text_states_no_number_and_no_name_that_the_app_does_not_have() {
    let known = Text::new(&["I moved 40 services to Kafka at Brightwater. 4M transfers"]);
    for (text, stray) in [
        ("Your work on Kafka is what I did at Brightwater.", None),
        ("Moving 40 services taught me care. Speed came later.", None),
        ("I moved 400 services.", Some("400")),
        ("I ran it on Kubernetes.", Some("Kubernetes")),
        ("PostgreSQL is my tool.", Some("PostgreSQL")),
        ("Brightwater's ledgers settle 4M transfers.", None),
    ] {
        assert_eq!(stray_fact(text, &known).as_deref(), stray, "{text}");
    }
}

#[test]
fn a_number_of_years_needs_a_passage_that_states_it() {
    let own = Text::new(&["Backend engineer with 6 years in payments. Kafka since 2018."]);
    let none = Text::new(&[]);
    let question = "Do you have 5+ years of experience in payments?";
    assert_eq!(proven("6 years in payments", question, &own, &none), Ok(()));
    assert!(proven("Kafka since 2018", question, &own, &none).is_err());
    assert!(proven("9 years in payments", question, &own, &none).is_err());
    let more = "Do you have 8+ years of experience in payments?";
    assert!(proven("6 years in payments", more, &own, &none).is_err());
    assert!(proven("", "Do you know Kafka?", &own, &none).is_err());
}

#[test]
fn a_contact_line_or_the_place_the_candidate_lives_in_proves_nothing() {
    let contact =
        "Asha Verma\nasha@example.com\n+91 98765 43210\nPune, India\nLocation: Pune, India";
    let own = Text::new(&[
        "Asha Verma | asha@example.com | +91 98765 43210 | Pune, India",
        "Location: Pune, India",
        "Senior engineer, Brightwater, Pune, India. Kafka in India.",
    ]);
    let contact = Text::new(&[contact]);
    let question = "Do you have experience in India?";
    for (evidence, is_proof) in [
        ("Pune, India", false),
        ("India", false),
        ("Location: Pune, India", false),
        ("asha@example.com | +91 98765 43210 | Pune, India", false),
        ("Asha Verma", false),
        ("Brightwater, Pune, India", true),
        ("Kafka in India", true),
    ] {
        let said = proven(evidence, question, &own, &contact);
        assert_eq!(said.is_ok(), is_proof, "{evidence}: {said:?}");
    }
}

#[test]
fn a_text_of_the_model_says_nothing_of_the_right_to_work_that_the_resume_does_not() {
    let mine = "Backend engineer. Kafka and Visa payments.";
    for (text, resume, is_refused) in [
        ("I am authorized to work in India.", mine, true),
        ("I need no visa and no sponsorship.", mine, true),
        ("I moved 40 services to Kafka.", mine, false),
        ("I built the Visa payments service.", mine, false),
        ("I hold a work permit.", "Work permit for Germany", false),
    ] {
        assert_eq!(states_a_right(text, resume, "Acme"), is_refused, "{text}");
    }
}
