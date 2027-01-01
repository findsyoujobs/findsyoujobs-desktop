//! Whose phone, email and address a field asks for, on real forms as the app read them
//! (`fixtures/apply/PROVENANCE.md`).

use std::collections::HashMap;
use std::error::Error;

use serde::Deserialize;

use super::super::contact::mark_whose;
use super::facts_test::known_well;
use super::tests::{answered, field, marked, read_in_order, says_at, told};
use super::*;

const OWN: [(&str, &str); 5] = [
    ("Phone Number", "writes +91 9876543210"),
    ("Email", "writes asha@example.com"),
    ("Street Address", "writes 7 Palm Road"),
    ("City", "writes Pune"),
    ("Postal / Zip Code", "writes 411001"),
];
const FULL_ADDRESS: &str = "writes 7 Palm Road, Pune, Maharashtra 411001, India";

pub(super) fn at_home() -> Me {
    let mut me = known_well();
    me.facts.street = "7 Palm Road".to_owned();
    me.facts.city = "Pune".to_owned();
    me.facts.region = "Maharashtra".to_owned();
    me
}

fn under(section: &str, within: &str, label: &str) -> Field {
    Field {
        section: section.to_owned(),
        within: within.to_owned(),
        ..field(label, Control::Text, true)
    }
}

fn block(section: &str, within: &str) -> Vec<Field> {
    let labels = OWN.iter().map(|(label, _)| *label);
    labels.map(|label| under(section, within, label)).collect()
}

fn each(me: &Me, page: Vec<Field>) -> Vec<String> {
    let read = read_in_order(page).into_iter();
    read.map(|(key, field)| says_at(me, &key, &field, &[]))
        .collect()
}

#[derive(Deserialize)]
struct Reading {
    source: String,
    fields: Vec<Field>,
}

/// The fields of the 9 recorded forms that get 1 of the values in `own`.
fn that_get(own: &[&str]) -> Result<Vec<String>, Box<dyn Error>> {
    let me = at_home();
    let mut given = Vec::new();
    for readings in [
        include_str!("../../../../../fixtures/apply/contact-readings.json"),
        include_str!("../../../../../fixtures/apply/jotform-readings.json"),
    ] {
        let readings: Vec<Reading> = serde_json::from_str(readings)?;
        for Reading { source, fields } in readings {
            let form = source.trim_end_matches("/apply.html");
            let form = form.trim_end_matches("/employment");
            let form = form.rsplit('/').next().unwrap_or_default();
            for (key, field) in read_in_order(fields) {
                let says = says_at(&me, &key, &field, &[]);
                if own.contains(&says.as_str()) {
                    let place = [form, &key.section, &key.within, &key.label, &says];
                    given.push(place.join(" | "));
                }
            }
        }
    }
    Ok(given)
}

#[test]
fn r11_4_on_9_recorded_forms_the_candidates_own_contact_goes_in_no_field_of_somebody_else()
-> Result<(), Box<dyn Error>> {
    let own = OWN.map(|(_, says)| says);
    let own: Vec<&str> = own
        .into_iter()
        .filter(|says| *says != "writes Pune")
        .collect();
    let given = that_get(&own)?;
    let expected = [
        "cooksbuffetdeland.com | Personal Information |  | Street Address | writes 7 Palm Road",
        "cooksbuffetdeland.com | Personal Information |  | ZIP / Postal Code | writes 411001",
        "cooksbuffetdeland.com | Personal Information |  | Phone | writes +91 9876543210",
        "cooksbuffetdeland.com | Personal Information |  | Email Address | writes asha@example.com",
        "www.tlcnurseries.com | Positions available: |  | Email | writes asha@example.com",
        "www.tlcnurseries.com | Positions available: |  | Address | writes 7 Palm Road",
        "www.tlcnurseries.com | Positions available: |  | Phone | writes +91 9876543210",
        "240984503967165 |  | Address | Address Street Address | writes 7 Palm Road",
        "240984503967165 |  | Address | Postal / Zip Code | writes 411001",
        "240984503967165 |  |  | E-mail example@example.com | writes asha@example.com",
        "240984503967165 |  |  | Phone Number | writes +91 9876543210",
        "252054690935158 |  |  | E-mail example@example.com | writes asha@example.com",
        "252054690935158 |  |  | Phone Number | writes +91 9876543210",
        "262155971495063 | Applicant Information |  | Phone Number Please enter a valid phone number. | writes +91 9876543210",
        "262155971495063 | Applicant Information |  | Email Address example@example.com | writes asha@example.com",
        "262155971495063 | Applicant Information |  | Current Address Street Address | writes 7 Palm Road",
        "262155971495063 | Applicant Information |  | Postal / Zip Code | writes 411001",
        "230987663193064 | Available Positions & Job Descriptions | Current Address | Current Address Street Address | writes 7 Palm Road",
        "230987663193064 | Available Positions & Job Descriptions | Current Address | Postal / Zip Code | writes 411001",
        "230987663193064 | Available Positions & Job Descriptions |  | Email Address example@example.com | writes asha@example.com",
        "230987663193064 | Available Positions & Job Descriptions |  | Phone Number | writes +91 9876543210",
        "242356519912056 | Employment Application | Address | Address Street Address | writes 7 Palm Road",
        "242356519912056 | Employment Application | Address | Postal / Zip Code | writes 411001",
        "242356519912056 | Employment Application |  | Main phone number Please enter a valid phone number. | writes +91 9876543210",
        "242356519912056 | Employment Application |  | Email example@example.com | writes asha@example.com",
    ];
    assert_eq!(given, expected, "{given:#?}");
    Ok(())
}

#[test]
fn r11_4_on_9_recorded_forms_the_candidates_own_name_goes_in_no_field_of_somebody_else()
-> Result<(), Box<dyn Error>> {
    let given = that_get(&["writes Asha Verma", "writes Asha", "writes Verma"])?;
    let expected = [
        "cooksbuffetdeland.com | Personal Information |  | First Name | writes Asha",
        "cooksbuffetdeland.com | Personal Information |  | Last Name | writes Verma",
        "www.tlcnurseries.com | Positions available: |  | Name | writes Asha Verma",
        "240984503967165 |  | Full Name | Last Name | writes Verma",
        "252054690935158 |  | Name | Last Name | writes Verma",
        "230987663193064 | Available Positions & Job Descriptions | Full Name | Last Name | writes Verma",
        "261665564731059 | Driver Information |  | Last Name | writes Verma",
        "261665564731059 | Driver Information |  | First Name | writes Asha",
    ];
    assert_eq!(given, expected, "{given:#?}");
    Ok(())
}

/// The candidate's own contact comes first, as on each of the 922 recorded forms.
#[test]
fn r11_4_a_contact_under_any_other_heading_may_be_of_somebody_else() {
    let own = OWN.map(|(_, says)| says);
    for named in [
        "Supervisor",
        "Supervisor 1",
        "Manager Information",
        "Referencia 1",
        "Contacto de emergencia",
        "Persons who have known you for at least 3 years and are no relatives",
        "Neighbour",
        "Company",
        "Current Employer",
        "Next of kin",
        "Emergency Contact",
        "Reference 1",
        "Acknowledgement",
    ] {
        let personal = "Personal Information";
        for (section, within) in [
            (named, ""),
            ("", named),
            (personal, named),
            (named, "Address"),
        ] {
            let mut page = block(personal, "");
            page.extend(block(section, within));
            let says = each(&at_home(), page);
            assert_eq!(says[..5], own, "{section} {within}");
            assert_eq!(says[5..], ["asks whose"; 5], "{section} {within}");
        }
    }
    let mut page = block("Personal Information", "");
    page.extend(block("Employment History", ""));
    assert_eq!(each(&at_home(), page)[5..], ["asks a model"; 5]);
}

/// Forms of no recording: the contact of somebody else comes first, and the candidate's own under a heading that
/// the app does not know.
#[test]
fn r11_4_the_first_contact_may_be_of_somebody_else_when_the_form_asks_for_it_again() {
    let mut page = block("Contacto de emergencia", "");
    page.extend(block("Informaci\u{f3}n personal", ""));
    assert_eq!(each(&at_home(), page), ["asks whose"; 10]);
    let mut page = block("Supervisor", "");
    page.extend(block("Personal Information", ""));
    let says = each(&at_home(), page);
    assert_eq!(says[..5], ["asks whose"; 5]);
    assert_eq!(says[5..], OWN.map(|(_, says)| says));
}

#[test]
fn r11_4_a_contact_that_the_form_asks_for_again_may_be_of_somebody_else() {
    for (again, says) in [
        ("Confirm Email", "asks whose"),
        ("Cell Phone", "asks whose"),
        ("Full Name", "asks whose"),
        ("Confirm your email", "writes asha@example.com"),
    ] {
        let mut page = vec![under("Application", "", "First Name")];
        page.extend(block("Application", ""));
        page.push(under("Application", "", again));
        assert_eq!(each(&at_home(), page)[6], says, "{again}");
    }
}

#[test]
fn r11_4_a_label_that_names_somebody_else_gets_no_contact_of_the_candidate() {
    for label in [
        "Manager's phone",
        "Company address",
        "Referee 1 email",
        "Spouse email",
        "Next of kin phone",
        "Landlord phone",
        "Recruiter email",
        "School address",
        "Employer #1 Phone Number",
        "Alternate Email",
        "Work phone",
    ] {
        let says = each(&at_home(), vec![under("", "", label)]);
        assert_eq!(says, ["asks a model"], "{label}");
    }
}

#[test]
fn r11_4_a_heading_that_names_the_candidate_or_nobody_is_over_the_candidates_own_contact() {
    let own = OWN.map(|(_, says)| says);
    for section in [
        "Personal Information",
        "My information",
        "Applicant Information",
        "Permanent Address",
        "Contact Info",
        "Employment Application",
        "Employment Eligibility",
        "Submit your application",
        "",
    ] {
        let mut page = vec![under("Senior Civil Engineer (Onsite)", "", "Full Name")];
        page.extend(block(section, ""));
        let says = each(&at_home(), page);
        assert_eq!(says[0], "writes Asha Verma", "{section}");
        assert_eq!(says[1..], own, "{section}");
    }
}

#[test]
fn r11_4_a_later_page_knows_what_the_pages_before_it_asked_the_candidate() {
    let on_page_2 = |section: &str| {
        let mut read = read_in_order(block(section, ""));
        let asked_before = read_in_order(block("Personal Information", ""));
        let asked_before = asked_before.iter();
        let asked_before = asked_before.filter_map(|(key, field)| Contact::asked_by(key, field));
        marked(&mut read, &asked_before.collect::<Vec<_>>(), |_| false);
        let says = read
            .iter()
            .map(|(key, field)| says_at(&at_home(), key, field, &[]));
        says.collect::<Vec<_>>()
    };
    assert_eq!(on_page_2("Neighbour"), ["asks whose"; 5]);
    assert_eq!(on_page_2("My information"), ["asks whose"; 5]);
}

#[test]
fn r11_4_of_2_people_under_1_heading_only_the_first_is_the_candidate() {
    let asks = "asks the candidate";
    for (again, expected) in [
        (&["Full Name", "Email Address", "Phone Number"][..], asks),
        (&["First Name", "Last Name", "Email"], asks),
        (&["Full Name", "Address", "Phone"], "asks whose"),
        (&["Email Address", "Phone Number"], "asks whose"),
        (&["Full Name", "Confirm Email", "Your phone"], "asks whose"),
        (&["First Name", "Last Name"], "asks whose"),
    ] {
        let page = ["Name", "Email", "Phone"].iter().chain(again);
        let page = page.map(|label| under("Positions available:", "", label));
        let says = each(&at_home(), page.collect());
        let own = [
            "writes Asha Verma",
            "writes asha@example.com",
            "writes +91 9876543210",
        ];
        assert_eq!(says[..3], own, "{again:?}");
        let of_the_candidate = |says: &&String| !says.starts_with("writes ");
        let says: Vec<_> = says[3..].iter().filter(of_the_candidate).collect();
        assert!(
            says.iter().all(|says| *says == expected),
            "{again:?}: {says:?}"
        );
    }
    for heading in ["Neighbour", "Page 2"] {
        let mut page = block("Positions available:", "");
        page.extend(block(heading, ""));
        assert_eq!(each(&at_home(), page)[5..], ["asks whose"; 5], "{heading}");
    }
}

/// Each heading that the model reads here names another person, so a field that gets the candidate's own stands
/// under a heading that no model reads.
#[test]
fn r11_47_the_heading_over_the_candidates_own_contacts_needs_no_model() {
    let mut me = at_home();
    me.facts.linkedin = "https://linkedin.com/in/asha-verma".to_owned();
    let page = "Bewerbung";
    for (first, section, within, is_own) in [
        ("", page, "", true),
        ("", page, "About you", true),
        ("", page, "Partner", false),
        ("", "Partner", "", false),
        ("Bewerber", page, "Bewerber", true),
        ("Bewerber", page, "", false),
        ("Bewerber", page, "Partner", false),
    ] {
        let labels = ["Name", "Email"].iter();
        let mut read: Vec<_> = labels.map(|label| under(page, first, label)).collect();
        read.push(under(section, within, "LinkedIn profile"));
        let mut read = read_in_order(read);
        marked(&mut read, &[], |_| true);
        let expected = match is_own {
            true => "writes https://linkedin.com/in/asha-verma",
            false => "asks the candidate",
        };
        let (key, field) = &read[2];
        assert_eq!(
            says_at(&me, key, field, &[]),
            expected,
            "{first}: {section} {within}"
        );
    }
}

#[test]
fn r11_47_a_model_reads_each_heading_once_and_none_over_a_trap_alone() {
    let trap = Field {
        trap: true,
        ..under("Website", "", "Leave this empty")
    };
    let page = vec![
        under("Partner", "", "Nationality"),
        under("Partner", "", "Gender"),
        under("About you", "", "Gender"),
        trap,
    ];
    let mut read = read_in_order(page);
    let page = read.iter_mut().map(|(key, field)| (&*key, field));
    let sections = mark_whose(page.collect(), &[], &HashMap::new()).into_iter();
    let sections: Vec<String> = sections.map(|heading| heading.section).collect();
    assert_eq!(sections, ["Partner"]);
}

/// TLC Nurseries' form asks for the candidate and then for 3 references, and each of its headings is the same.
#[test]
fn r11_4_the_references_under_the_candidates_own_heading_need_no_model()
-> Result<(), Box<dyn Error>> {
    let readings = include_str!("../../../../../fixtures/apply/contact-readings.json");
    let readings: Vec<Reading> = serde_json::from_str(readings)?;
    let of_tlc = readings
        .into_iter()
        .filter(|form| form.source.contains("tlcnurseries"));
    let read = of_tlc.flat_map(|form| read_in_order(form.fields));
    let names = read.filter(|(_, field)| field.label == "Full Name");
    let says: Vec<String> = names
        .map(|(key, field)| says_at(&at_home(), &key, &field, &[]))
        .collect();
    assert_eq!(says, ["asks whose", "leaves it", "leaves it", "leaves it"]);
    Ok(())
}

/// Jotform 262155971495063 requires 3 references, and Jotform 242356519912056 lets them stay empty.
#[test]
fn r11_4_a_question_on_a_reference_is_kept_with_its_heading_and_its_employer()
-> Result<(), Box<dyn Error>> {
    let readings = include_str!("../../../../../fixtures/apply/jotform-readings.json");
    let readings: Vec<Reading> = serde_json::from_str(readings)?;
    let me = at_home();
    for (form, says, labels) in [
        (
            "262155971495063",
            "asks the candidate",
            [
                "References: Reference 1 - Name (Kelpie Pay)",
                "References: Reference 1 - Relationship (Kelpie Pay)",
            ],
        ),
        (
            "242356519912056",
            "leaves it",
            [
                "References: 1. Name and title (Kelpie Pay)",
                "References: 1. Phone number or email (Kelpie Pay)",
            ],
        ),
    ] {
        let read = readings.iter().filter(|one| one.source.ends_with(form));
        let mut read: Vec<_> = read
            .flat_map(|one| read_in_order(one.fields.clone()))
            .collect();
        marked(&mut read, &[], |heading| heading.section == "References");
        let mut asked = Vec::new();
        for (key, field) in read.iter().filter(|(key, _)| key.section == "References") {
            assert_eq!(says_at(&me, key, field, &[]), says, "{form} {}", key.label);
            asked.push(me.asking(key, field, &[]).label);
        }
        for label in labels {
            assert!(asked.iter().any(|one| one == label), "{label} {asked:#?}");
        }
    }
    Ok(())
}

/// TLC Nurseries' form asks the candidate for "Full Name" once more, and then for a "Date" and their own address.
#[test]
fn r11_4_contacts_that_stand_together_after_the_candidates_may_be_of_a_second_person() {
    for (again, stand) in [
        (&["Full Name", "Email Address", "Phone Number"][..], 3),
        (&["First Name", "Last Name", "Email"], 3),
        (&["Email Address", "Phone Number"], 2),
        (&["Full Name", "Date", "Street Address", "City"], 0),
        (&["First Name", "Last Name"], 0),
        (&["Full Name"], 0),
        (&["Confirm Email"], 0),
    ] {
        let first = ["Name", "Email", "Phone"];
        let page = first.iter().chain(again);
        let page = page.map(|label| under("Positions available:", "", label));
        let read = read_in_order(page.collect()).into_iter();
        let stands = read.filter(|(_, field)| field.stands_with_another);
        assert_eq!(stands.count(), stand, "{again:?}");
    }
}

#[test]
fn r11_4_a_heading_that_names_the_law_or_the_application_names_nobody() {
    let mut me = at_home();
    me.about.jobs = vec!["Engineer, Brightwater, Mar 2021 - Present".to_owned()];
    for heading in [
        "Employment Application",
        "Employment Eligibility",
        "Employment Authorization",
        "U.S. Employment",
        "US Employment",
        "Equal Employment Opportunity",
        "Equal Opportunity Employment",
        "Previous Spotify Employment",
        "Sr Paralegal, employment and litigation",
    ] {
        let says = each(&me, block(heading, ""));
        assert_eq!(says, OWN.map(|(_, says)| says), "{heading}");
    }
}

#[test]
fn r11_4_what_the_candidate_types_for_somebody_else_never_becomes_their_own() {
    let typed = |label: &str| format!("Theirs, {label}");
    for (section, within) in [
        ("Supervisor", ""),
        ("Next of kin", ""),
        ("Neighbour", ""),
        ("Contact Info", "Neighbour"),
    ] {
        let own = [
            "Cell Phone",
            "Email Address",
            "Current Street Address",
            "Current City",
            "Zip Code",
        ];
        let mut page: Vec<Field> = own.map(|label| under("Contact Info", "", label)).to_vec();
        page.extend(block(section, within));
        let mut me = at_home();
        let theirs = read_in_order(page).split_off(own.len());
        let answers = theirs.iter().map(|(key, field)| {
            let asking = me.asking(key, field, &[]);
            answered(asking, &typed(&field.label))
        });
        me.learned = answers.collect();
        for (key, field) in &theirs {
            let says = says_at(&me, key, field, &[]);
            assert_eq!(says, format!("writes {}", typed(&field.label)), "{section}");
        }
        for heading in ["Contact Info", "", "Employment Application"] {
            let says = each(&me, block(heading, ""));
            assert_eq!(says, OWN.map(|(_, says)| says), "{section} on {heading}");
        }
    }
}

#[test]
fn r11_4_the_order_of_1_form_tells_nothing_of_the_next_form() {
    let second_phone = || {
        let page = [under("", "", "Phone"), under("", "", "Phone")].to_vec();
        read_in_order(page).remove(1)
    };
    let (key, field) = second_phone();
    let mut me = at_home();
    let asking = me.asking(&key, &field, &[]);
    assert_eq!(asking.label, "Phone (Kelpie Pay) (2)");
    me.learned = vec![answered(asking, "+91 22 4000 1234")];
    assert_eq!(says_at(&me, &key, &field, &[]), "writes +91 22 4000 1234");
    me.company = "Tideline Systems".to_owned();
    assert_eq!(says_at(&me, &key, &field, &[]), "asks whose");
}

#[test]
fn r11_4_a_date_or_a_name_of_somebody_else_keeps_its_heading() {
    let mut me = at_home();
    for (section, within, label, shown, own) in [
        (
            "References",
            "Date of Birth",
            "Year",
            "References Date of Birth: Year",
            under("About you", "Date of Birth", "Year"),
        ),
        (
            "Spouse",
            "",
            "Date of birth",
            "Spouse: Date of birth",
            under("About you", "", "Date of birth"),
        ),
        (
            "Supervisor",
            "",
            "Last Name",
            "Supervisor: Last Name",
            under("", "", "Last Name"),
        ),
    ] {
        let theirs = told(&me, &under(section, within, label), &[], "Theirs");
        assert_eq!(theirs.asking.label, format!("{shown} (Kelpie Pay)"));
        me.learned = vec![theirs];
        assert_ne!(each(&me, vec![own]), ["writes Theirs"], "{shown}");
    }
}

#[test]
fn r11_4_the_rule_fills_the_candidates_own_contact_however_a_real_form_asks_for_it() {
    let own = |label: &str| {
        let own = OWN.iter().find(|(name, _)| *name == label);
        own.map_or(FULL_ADDRESS, |(_, says)| says)
    };
    for (section, label, says) in [
        ("Personal information", "Phone +91", own("Phone Number")),
        ("", "Tel\u{e9}fono", own("Phone Number")),
        (
            "Notice To Applicants",
            "Primary Phone Number This question is required.",
            own("Phone Number"),
        ),
        ("", "Best phone number", own("Phone Number")),
        ("Job Application", "Email example@gmail.com", own("Email")),
        ("", "Correo electr\u{f3}nico", own("Email")),
        ("", "Email / Messagerie \u{e9}lectronique", own("Email")),
        ("", "Zip Code of Residence", own("Postal / Zip Code")),
        (
            "Apply for this job",
            "What is your Zip code of residency?",
            own("Postal / Zip Code"),
        ),
        (
            "Application Questions",
            "Current Address (Postal Code)",
            own("Postal / Zip Code"),
        ),
        ("", "What is your street address?", own("Street Address")),
        ("", "Current Street Address", own("Street Address")),
        ("", "Permanent Address", FULL_ADDRESS),
        ("", "Please list your home address", FULL_ADDRESS),
        ("", "Please provide your physical address.", FULL_ADDRESS),
        ("", "What is your primary mailing address?", FULL_ADDRESS),
        (
            "1) Basic Info",
            "What is your current address (please include city, state and zip code)?",
            FULL_ADDRESS,
        ),
        (
            "U.S. Location",
            "What is your full permanent address (Street, City, State, Zip)?",
            FULL_ADDRESS,
        ),
        (
            "",
            "City, State, Zip Code",
            "writes Pune, Maharashtra 411001",
        ),
        (
            "",
            "What is your City, State and Zip Code?",
            "writes Pune, Maharashtra 411001",
        ),
    ] {
        let given = each(&at_home(), vec![under(section, "", label)]);
        assert_eq!(given, [says], "{label}");
    }
    let mut me = at_home();
    let searched = Field {
        control: Control::Combobox,
        ..under("Personal information", "", "Address Required")
    };
    assert_eq!(each(&me, vec![searched]), ["asks a model"]);
    me.facts.street = String::new();
    let whole = under("", "", "Permanent Address");
    assert_eq!(each(&me, vec![whole]), ["asks the candidate"]);
}

/// Breezy's label of a field also holds the words of the fields before it.
#[test]
fn r11_4_a_label_that_ends_with_its_heading_asks_for_what_the_heading_names() {
    let before = "Personal Details Full Name A full name is required Email Address";
    let phone = format!("{before} An email is required An email is required Phone Number");
    let address = format!("{phone} A phone number is required Address");
    for (section, label, says) in [
        (
            "Full Name *",
            "Personal Details Full Name",
            "writes Asha Verma",
        ),
        ("Email Address *", before, "writes asha@example.com"),
        ("Phone Number *", &phone, "writes +91 9876543210"),
        ("Address *", &address, "writes 7 Palm Road"),
    ] {
        let given = each(&at_home(), vec![under(section, "", label)]);
        assert_eq!(given, [says], "{section}");
    }
}
