use super::super::form::{Control, Field, FieldKey};
use super::tests::{answered, field, key_of, me, says, says_at, told};
use super::{Me, Part};
use crate::applicant::{Facts, Notice, RightToWork};
use crate::prefs::PayFloor;
use findsyoujobs_docs::about;

/// A candidate who gave every fact, for a job in Pune.
pub fn known_well() -> Me {
    let mut me = me(Some(RightToWork::Unrestricted), "IN");
    let own = str::to_owned;
    let pay = |amount| PayFloor {
        amount,
        currency: own("INR"),
    };
    me.facts = Facts {
        first_name: own("Asha"),
        last_name: own("Verma"),
        preferred_name: own("Ash"),
        email: own("asha@example.com"),
        phone: own("+91 9876543210"),
        country: own("IN"),
        postal_code: own("411001"),
        linkedin: own("https://www.linkedin.com/in/asha"),
        github: own("https://github.com/asha"),
        website: own("https://asha.example.com"),
        notice: Some(Notice::Working { days: Some(30) }),
        current_pay: Some(pay(2_500_000)),
        ..me.facts
    };
    me.floor = Some((5_000_000, own("INR")));
    me.about.degrees = vec![own("B.Tech, Pune Institute, 2013 - 2017")];
    if let Some(place) = &mut me.place {
        place.city = Some(own("Pune"));
    }
    me
}

#[test]
fn r11_4_a_fact_goes_in_no_field_that_asks_for_something_else() {
    let me = known_well();
    let of = |label: &str, control| field(label, control, true);
    let number = |label: &str| Field {
        kind: "number".to_owned(),
        ..of(label, Control::Text)
    };
    let long = "Please provide your current annual variable pay (e.g., annual bonus, performance incentives, commissions, or any other pay that is not part of your fixed base salary).";
    let auditor = "Due to SEC auditor independence requirements, please let us know whether you have previously worked at, or if currently working at PricewaterhouseCoopers (PwC), who is our independent auditor.";
    for asked in [
        number("Start date year"),
        of("Start date month", Control::Combobox),
        of("What is your GitLab username?", Control::Text),
        of("What was your work email?", Control::Text),
        of("Preferred First Name Pronunciation", Control::Text),
        of(long, Control::LongText),
        of("Are you currently based in the USA?", Control::Text),
        of("Data Protection Notice", Control::Combobox),
        of(
            "Please review and acknowledge Roblox's Job Applicant Privacy Notice",
            Control::Combobox,
        ),
        of(
            "[Compensation] Do you accept the listed salary range for this position?",
            Control::Combobox,
        ),
        of(
            "Are you comfortable with the compensation range advertised on the role posting?",
            Control::LongText,
        ),
        of(
            "If you are serving your notice period, when is your last working day?",
            Control::Text,
        ),
    ] {
        assert_eq!(says(&me, &asked, &[]), "asks a model", "{}", asked.label);
    }
    let radio = of(auditor, Control::Radio);
    let options = [
        "Yes - I have been employed by PwC",
        "No - I have never been employed by PwC",
    ];
    assert_eq!(says(&me, &radio, &options), "asks a model");
    let code = of("Country / Territory Phone Code", Control::Combobox);
    assert!(says(&me, &code, &[]).contains("PhoneCode"), "{code:?}");
}

#[test]
fn r11_4_an_amount_goes_in_with_the_unit_that_the_field_asks() {
    let me = known_well();
    let text = |label: &str| field(label, Control::Text, true);
    let number = |label: &str| Field {
        kind: "number".to_owned(),
        ..text(label)
    };
    for (asked, answer) in [
        (number("Notice period (in months)"), "writes 1"),
        (number("Notice Period (In days)"), "writes 30"),
        (
            text("Please indicate your desired gross compensation per month (in USD)."),
            "asks once: What is your expected pay a year in USD, before tax? Write the number alone.",
        ),
        (number("Expected annual salary"), "writes 5000000"),
        (text("What is your current salary range?"), "asks a model"),
    ] {
        assert_eq!(says(&me, &asked, &[]), answer, "{}", asked.label);
    }
    let weeks = ["Up to 4 weeks", "5-8 weeks", "9-12 weeks", "12+ weeks"];
    let mixed = ["15 days", "1 month", "2-3 months", "More than 3 months"];
    let below = ["Immediate", "Less than 30", "30 days", "60 days"];
    let within = ["90 days or less", "60 days or less", "30 days or less"];
    let less = [
        "Less than 90 days",
        "Less than 60 days",
        "Less than 30 days",
    ];
    let more = ["Under 30", "Over 30"];
    for (days, options, answer) in [
        (30, &weeks[..], "asks a model"),
        (28, &weeks, "picks Up to 4 weeks"),
        (90, &weeks, "picks 12+ weeks"),
        (15, &mixed, "picks 15 days"),
        (30, &mixed, "picks 1 month"),
        (90, &mixed, "picks 2-3 months"),
        (30, &below, "picks 30 days"),
        (30, &within, "picks 30 days or less"),
        (30, &less, "picks Less than 60 days"),
        (30, &more, "asks a model"),
        (15, &more, "picks Under 30"),
        (60, &more, "picks Over 30"),
    ] {
        let mut me = known_well();
        me.facts.notice = Some(Notice::Working { days: Some(days) });
        let asked = field("What is your current notice period?", Control::Radio, true);
        assert_eq!(says(&me, &asked, options), answer, "{days} {options:?}");
    }
}

/// "Notice Period (in weeks)" is YouTrip's own field on Workable.
#[test]
fn r11_4_a_notice_goes_in_whole_in_the_unit_that_the_field_asks() {
    let weeks = "Notice Period (in weeks)";
    let months = "Notice period (in months)";
    for (days, label, words, number) in [
        (30, weeks, "writes 4 weeks and 2 days", "asks the candidate"),
        (28, weeks, "writes 4 weeks", "writes 4"),
        (8, weeks, "writes 1 week and 1 day", "asks the candidate"),
        (7, weeks, "writes 1 week", "writes 1"),
        (3, weeks, "writes 3 days", "asks the candidate"),
        (0, weeks, "writes Available immediately", "writes 0"),
        (30, months, "writes 1 month", "writes 1"),
        (
            45,
            months,
            "writes 1 month and 15 days",
            "asks the candidate",
        ),
        (90, months, "writes 3 months", "writes 3"),
        (30, "Notice Period (In days)", "writes 30", "writes 30"),
        (30, "Notice period", "writes 30 days", "writes 30"),
    ] {
        let mut me = known_well();
        me.facts.notice = Some(Notice::Working { days: Some(days) });
        let of = |kind: &str, required| Field {
            kind: kind.to_owned(),
            ..field(label, Control::Text, required)
        };
        let said = [("text", true), ("number", true)];
        let said = said.map(|(kind, required)| says(&me, &of(kind, required), &[]));
        assert_eq!(said, [words, number], "{days} days, {label}");
        let left = match number {
            "asks the candidate" => "leaves it",
            fits => fits,
        };
        let optional = says(&me, &of("number", false), &[]);
        assert_eq!(optional, left, "{days} days, an optional {label}");
    }
    let of = |label: &str, kind: &str, format: &str| Field {
        kind: kind.to_owned(),
        format: format.to_owned(),
        ..field(label, Control::Text, true)
    };
    for (asked, answer) in [
        (
            of("Notice period", "text", "in weeks"),
            "writes 4 weeks and 2 days",
        ),
        (
            of("Notice period", "number", "in weeks"),
            "asks the candidate",
        ),
        (of("Notice period", "number", "in days"), "writes 30"),
        (
            of("Notice period", "text", "e.g. 60 days"),
            "writes 30 days",
        ),
    ] {
        assert_eq!(says(&known_well(), &asked, &[]), answer, "{asked:?}");
    }
}

/// "Year of High School Graduation" and "High School Name" are Palantir's own fields on Lever.
#[test]
fn r11_4_a_fact_of_a_high_school_comes_from_no_other_school() {
    let palantir = "HIGH SCHOOL NAME & GRADUATION YEAR";
    let years = ["2020", "2021", "2022", "2023", "2024", "Other"];
    let earlier = ["2011", "2012", "2013", "2014", "2015", "2016", "2017"];
    let of = |section: &str, label: &str, control| Field {
        section: section.to_owned(),
        ..field(label, control, true)
    };
    let year = "Year of High School Graduation";
    let graduate = known_well();
    let mut both = known_well();
    let school = "Higher Secondary (12th), Delhi Public School, 2011 - 2013";
    both.about.degrees.push(school.to_owned());
    for (asked, options, answer, with_school) in [
        (
            of(palantir, year, Control::Menu),
            &years[..],
            "asks the candidate",
            "asks the candidate",
        ),
        (
            of(palantir, year, Control::Menu),
            &earlier,
            "asks the candidate",
            "picks 2013",
        ),
        (
            of("Education", year, Control::Menu),
            &earlier,
            "asks the candidate",
            "picks 2013",
        ),
        (
            of("", year, Control::Text),
            &[],
            "asks the candidate",
            "writes 2013",
        ),
        (
            Field {
                kind: "number".to_owned(),
                ..of("", year, Control::Text)
            },
            &[],
            "asks the candidate",
            "writes 2013",
        ),
        (
            of(palantir, "High School Name", Control::LongText),
            &[],
            "asks the candidate",
            "asks a model",
        ),
        (
            of("High School", "Graduation year", Control::Menu),
            &earlier,
            "asks the candidate",
            "picks 2013",
        ),
        (
            of("High School", "School name", Control::Text),
            &[],
            "asks the candidate",
            "asks a model",
        ),
        (
            of("Education", "12th passing year", Control::Text),
            &[],
            "asks the candidate",
            "asks a model",
        ),
        (
            of("Education", "10th percentage", Control::Text),
            &[],
            "asks the candidate",
            "asks the candidate",
        ),
    ] {
        assert_eq!(says(&graduate, &asked, options), answer, "{asked:?}");
        assert_eq!(says(&both, &asked, options), with_school, "{asked:?}");
    }
    let optional = Field {
        required: false,
        ..of(palantir, "High School Name", Control::LongText)
    };
    assert_eq!(says(&graduate, &optional, &[]), "leaves it");
    let levels = [
        "High school diploma or equivalent",
        "Associate degree",
        "Bachelor's degree",
        "Graduate degree",
    ];
    let highest = of(
        "",
        "What is the highest level of education you received?",
        Control::Radio,
    );
    assert_eq!(says(&graduate, &highest, &levels), "asks a model");
    let holds = of(
        "",
        "Do you have a high school diploma or equivalent?",
        Control::Radio,
    );
    assert_eq!(says(&graduate, &holds, &["Yes", "No"]), "asks a model");
}

/// The candidate is asked for the year of the high school, and not for the year of any graduation.
#[test]
fn r11_4_a_question_under_a_heading_for_a_high_school_names_it_to_the_candidate() {
    let me = known_well();
    for (section, label, asked) in [
        (
            "High School",
            "Graduation year",
            "High School: Graduation year",
        ),
        (
            "Education",
            "Year of High School Graduation",
            "Year of High School Graduation",
        ),
        (
            "Education",
            "Graduation year",
            "Graduation year (B.Tech, Pune Institute, 2013 - 2017)",
        ),
    ] {
        let field = field(label, Control::Text, true);
        assert_eq!(me.asked(&key(section, label), &field), asked);
    }
    let adds_to = |section: &str| Part::named([section, "Add another"]);
    assert_eq!(adds_to("Education"), Some(Part::Degrees));
    assert_eq!(adds_to("Employment"), Some(Part::Jobs));
    assert_eq!(adds_to("High School"), None);
}

/// The build manager's decision, 2026-12-31: a notice alone picks no year.
#[test]
fn r11_4_a_menu_of_years_for_the_start_date_goes_to_the_candidate() {
    let years = ["2026", "2027"];
    let whole = field("Start date year", Control::Menu, true);
    let part = Field {
        within: "Start date".to_owned(),
        ..field("Year", Control::Menu, true)
    };
    for asked in [whole, part] {
        let answer = says(&known_well(), &asked, &years);
        assert_eq!(answer, "asks the candidate", "{asked:?}");
    }
    let soon = field("How soon can you start?", Control::Menu, true);
    let in_days = ["15 days", "30 days", "60 days"];
    assert_eq!(says(&known_well(), &soon, &in_days), "picks 30 days");
}

#[test]
fn r11_4_a_field_under_a_heading_gets_only_what_that_heading_is_about() {
    let me = known_well();
    let of = |section: &str, label: &str, control| Field {
        section: section.to_owned(),
        ..field(label, control, true)
    };
    for (label, answer) in [
        ("Start date year", "writes 2013"),
        ("End date year", "writes 2017"),
        ("Graduation Year", "writes 2017"),
    ] {
        let asked = of("Education", label, Control::Text);
        assert_eq!(says(&me, &asked, &[]), answer, "{label}");
    }
    for (section, label) in [
        ("Work Experience", "Location"),
        ("Professional references", "Email"),
        ("Emergency contact", "Name"),
    ] {
        let asked = of(section, label, Control::Text);
        assert_eq!(says(&me, &asked, &[]), "asks a model", "{section}");
    }
}

fn key(section: &str, label: &str) -> FieldKey {
    FieldKey {
        section: section.to_owned(),
        within: String::new(),
        label: label.to_owned(),
        nth: 0,
    }
}

fn under(section: &str, within: &str, label: &str) -> Field {
    Field {
        section: section.to_owned(),
        within: within.to_owned(),
        ..field(label, Control::Text, true)
    }
}

#[test]
fn r11_4_the_contact_of_an_employer_or_a_reference_gets_no_fact_of_the_candidate() {
    let mut me = known_well();
    me.facts.street = "7 Palm Road".to_owned();
    for jobs in [&[][..], &["Engineer, Brightwater, 2021 - Present"]] {
        me.about.jobs = jobs.iter().map(|&job| job.to_owned()).collect();
        for (section, within, label) in [
            ("Experience 1", "", "Phone Number"),
            ("Experience 1", "Address:", "Address: Street Address"),
            ("Experience 1", "Address:", "City"),
            ("Experience 1", "Address:", "Postal / Zip Code"),
            ("Employer 1", "", "Address"),
            ("Employer 2", "", "Address"),
            ("Employment", "", "Employer Phone Number"),
            ("Employment History", "", "Phone Number"),
            ("Work Experience:", "", "Phone Number"),
            ("Current/Previous Employment", "Address", "City"),
            (
                "43 Farms Job Application Online Form",
                "",
                "Employer #1 Phone Number",
            ),
            ("Reference 1", "", "Phone"),
            ("Personal References", "Address", "City"),
        ] {
            let asked = under(section, within, label);
            let says = says(&me, &asked, &[]);
            assert_eq!(says, "asks a model", "{section} {within} {label}");
        }
    }
}

#[test]
fn r11_4_the_number_in_the_heading_of_an_employer_is_the_job_of_the_resume() {
    let mut me = known_well();
    let jobs = [
        "Engineer, Brightwater, 2021 - Present",
        "Intern, Acme, 2019",
    ];
    me.about.jobs = jobs.map(str::to_owned).to_vec();
    for (section, asked) in [
        ("Experience 1", format!("Phone Number ({})", jobs[0])),
        ("Employer 2", format!("Phone Number ({})", jobs[1])),
        ("Employer #2", format!("Phone Number ({})", jobs[1])),
        ("Employer 3", "Employer 3: Phone Number".to_owned()),
    ] {
        let field = under(section, "", "Phone Number");
        assert_eq!(me.asked(&key(section, "Phone Number"), &field), asked);
    }
}

#[test]
fn r11_4_a_heading_that_names_the_application_is_about_the_candidate() {
    let mut me = known_well();
    me.about.jobs = vec!["Engineer, Brightwater, Mar 2021 - Present".to_owned()];
    let (phone, email) = ("writes +91 9876543210", "writes asha@example.com");
    for (section, within, label, answer) in [
        ("Employment Application", "", "Phone Number", phone),
        ("Employment Application", "", "Email Address", email),
        ("Employment Application", "", "Zip Code", "writes 411001"),
        ("Employment Application", "Address", "City", "writes Pune"),
        ("APPLICATION FOR EMPLOYMENT", "", "E-mail Address", email),
        (
            "APPLICATION FOR EMPLOYMENT",
            "Address",
            "City",
            "writes Pune",
        ),
        ("COOK\u{2019}S EMPLOYMENT APPLICATION", "", "Phone", phone),
        ("Employment Position", "", "Phone Number", phone),
    ] {
        let asked = under(section, within, label);
        let says = says(&me, &asked, &[]);
        assert_eq!(says, answer, "{section} {within} {label}");
    }
    for (section, within, label) in [
        ("Employment Desired:", "Date You Can Start", "Year"),
        (
            "Employment Position",
            "Available Date to start work?",
            "Date",
        ),
        ("Employment Application", "Date of application", "Date"),
    ] {
        let says = says(&me, &under(section, within, label), &[]);
        assert!(!says.contains("2021"), "{section} {within}: {says}");
    }
}

#[test]
fn r11_4_an_answer_about_1_date_1_job_or_1_person_goes_in_no_other_field() {
    let mut me = known_well();
    me.about.jobs = vec!["Engineer, Brightwater, 2021 - Present".to_owned()];
    let of = |section: &str, within: &str, label: &str| Field {
        section: section.to_owned(),
        within: within.to_owned(),
        ..field(label, Control::Text, true)
    };
    let born = of("About you", "Date of birth", "Year");
    let served = of("Military Service", "From:", "Date");
    let available = of("", "Available start date:", "Date");
    let there = of("Work Experience", "", "Location");
    let theirs = of("References", "Referee 1", "Email");
    for (asked, shown, others) in [
        (
            born,
            "Date of birth: Year",
            [of("", "Date available", "Year"), of("", "", "Year")],
        ),
        (
            served,
            "Military Service From: Date",
            [of("Volunteer work", "From", "Date"), of("", "", "Date")],
        ),
        (
            available,
            "Available start date: Date",
            [of("", "Date available", "Date"), of("", "", "Date")],
        ),
        (
            there,
            "Location (Engineer, Brightwater, 2021 - Present)",
            [of("", "", "Location"), of("Address", "", "Location")],
        ),
        (
            theirs,
            "References Referee 1: Email",
            [of("", "", "Email"), of("References", "Referee 2", "Email")],
        ),
    ] {
        let secret = told(&me, &asked, &[], "Secret");
        assert_eq!(secret.asking.label, shown);
        me.learned = vec![secret];
        assert_eq!(says(&me, &asked, &[]), "writes Secret");
        for other in others {
            assert_ne!(says(&me, &other, &[]), "writes Secret", "{other:?}");
        }
    }
}

#[test]
fn r11_4_a_fact_still_goes_in_each_field_that_asks_for_it() {
    let me = known_well();
    let (linkedin, github) = (&me.facts.linkedin, &me.facts.github);
    let (email, phone) = (&me.facts.email, &me.facts.phone);
    for (answer, labels) in [
        (
            linkedin,
            &[
                "LinkedIn",
                "Paste your LinkedIn profile here:",
                "LinkedIn Profile (Strongly Preferred)",
                "Professional Profile (LinkedIn, Github, Website, etc)",
                "What is your LinkedIn URL?",
            ][..],
        ),
        (
            github,
            &["GitHub Profile URL", "Website/Portfolio/Github etc:"],
        ),
        (
            &me.facts.website,
            &["Website(s)", "Other website / links", "Portfolio URL"],
        ),
        (
            email,
            &[
                "Confirm your email",
                "Please share your email address",
                "E-Mail (erforderlich)",
            ],
        ),
        (
            phone,
            &["Contact Phone Number", "Phone number with country code"],
        ),
        (
            &me.facts.postal_code,
            &["What is your home Zip Code?", "Zip / postal code"],
        ),
        (
            &me.facts.preferred_name,
            &["Preferred Name or Nickname", "What is your preferred name?"],
        ),
    ] {
        for label in labels {
            let asked = field(label, Control::Text, true);
            assert_eq!(
                says(&me, &asked, &[]),
                format!("writes {answer}"),
                "{label}"
            );
        }
    }
}

#[test]
fn r11_4_the_answer_to_a_field_named_only_date_goes_to_no_other_employer() {
    for (within, label, shown) in [
        ("", "Date", "Date (Kelpie Pay)"),
        ("Date", "Date", "Date (Kelpie Pay)"),
        ("Date", "Month", "Date: Month (Kelpie Pay)"),
    ] {
        let asked = Field {
            within: within.to_owned(),
            ..field(label, Control::Text, true)
        };
        let old = told(&known_well(), &asked, &[], "24");
        assert_eq!(old.asking.label, shown);
        for (company, expected) in [
            ("Kelpie Pay", "writes 24"),
            ("Tideline Systems", "asks a model"),
        ] {
            let me = Me {
                company: company.to_owned(),
                learned: vec![told(&known_well(), &asked, &[], "24")],
                ..known_well()
            };
            assert_eq!(says(&me, &asked, &[]), expected, "{shown}");
        }
    }
}

#[test]
fn r11_4_the_phone_of_an_employer_that_no_resume_names_never_becomes_the_candidates_own() {
    let mut me = known_well();
    let theirs = under("Employment History", "", "Phone Number");
    let typed = told(&me, &theirs, &[], "+91 22 4000 1234");
    assert_eq!(typed.asking.label, "Employment History: Phone Number");
    me.learned = vec![typed];
    assert_eq!(says(&me, &theirs, &[]), "writes +91 22 4000 1234");
    for section in ["", "Employment Application", "Personal Information"] {
        let own = under(section, "", "Phone Number");
        assert_eq!(says(&me, &own, &[]), "writes +91 9876543210", "{section}");
    }
}

#[test]
fn r11_4_each_person_and_each_job_under_1_heading_keeps_an_answer_of_its_own() {
    let mut me = known_well();
    me.about.jobs = vec!["Engineer, Brightwater, 2021 - Present".to_owned()];
    for (section, within, label, shown) in [
        ("References:", "", "Phone", "References: Phone"),
        (
            "Employment Experience",
            "From",
            "Date",
            "Employment Experience From: Date",
        ),
    ] {
        let field = under(section, within, label);
        let nth = |nth| {
            let key = FieldKey {
                nth,
                ..key_of(&field)
            };
            me.asking(&key, &field, &[])
        };
        let [second, third] = [1, 2].map(nth);
        assert_eq!(second.label, format!("{shown} (2)"));
        assert_eq!(third.label, format!("{shown} (3)"));
        let learned = vec![answered(second.clone(), "Theirs")];
        let me = Me {
            learned,
            ..known_well()
        };
        assert!(me.told(&second).is_some());
        assert!(me.told(&third).is_none(), "{shown}");
    }
    let mut me = known_well();
    let jobs = [
        "Engineer, Brightwater, 2021 - Present",
        "Intern, Acme, 2019",
    ];
    me.about.jobs = jobs.map(str::to_owned).to_vec();
    let field = under("Employment Experience", "", "Phone number");
    let key = FieldKey {
        nth: 1,
        ..key_of(&field)
    };
    let second = me.asking(&key, &field, &[]).label;
    assert_eq!(second, format!("Phone number ({})", jobs[1]));
}

#[test]
fn r11_4_a_heading_is_over_a_job_of_the_resume_only_when_it_is_about_past_work() {
    for heading in [
        "Employment",
        "Employment History",
        "Previous Employment:",
        "Current/Previous Employment",
        "Experience 1",
        "Employer 3",
    ] {
        let part = Part::of(&key(heading, "Phone Number"));
        assert_eq!(part.map(|(part, _)| part), Some(Part::Jobs), "{heading}");
    }
    for heading in [
        "Reddit U.S. Equal Employment Information",
        "Equal Employment Opportunity Survey for Coupa (Global)",
        "EQUAL EMPLOYMENT OPPORTUNITY QUESTIONAIRE",
        "Employment Application",
        "COOK\u{2019}S EMPLOYMENT APPLICATION",
        "APPLICATION FOR EMPLOYMENT",
        "Employment Auth - Director +",
        "Employment Desired:",
        "Employment Position",
        "Employment Questions",
        "Employment Sponsorship: USA",
        "Employment Status",
        "US Employment",
        "Experience Summary",
        "Experience - Azure",
    ] {
        let part = Part::of(&key(heading, "Phone Number"));
        assert_eq!(part, None, "{heading}");
    }
}

#[test]
fn r11_4_the_candidates_own_contacts_are_those_of_the_details_and_of_the_resume() {
    let mut me = known_well();
    me.facts.street = "7 Palm Road".to_owned();
    me.about.phone = Some("+91 22 5555 0101".to_owned());
    me.about.email = Some("asha@resume.example.com".to_owned());
    let own = me.own_contacts();
    for text in [
        "+91 9876543210",
        "asha@example.com",
        "7 Palm Road",
        "411001",
        "+91 22 5555 0101",
        "asha@resume.example.com",
    ] {
        assert!(own.are_in(text), "{text}");
    }
    me.facts.street = String::new();
    assert!(!me.own_contacts().are_in("7 Palm Road"));
}

/// Greenhouse's own menu, which it shows on each form with an education block.
const DEGREES: [&str; 10] = [
    "Associate's Degree",
    "Bachelor's Degree",
    "Doctor of Medicine (M.D.)",
    "Doctor of Philosophy (Ph.D.)",
    "Engineer's Degree",
    "High School",
    "Juris Doctor (J.D.)",
    "Master of Business Administration (M.B.A.)",
    "Master's Degree",
    "Other",
];
const BE: &str =
    "**BE Civil Engineering** · **Jul 2008 – Apr 2012**\n\nUniversity of Riverbend, IN\n";
const MS: &str = "**MS Statistics** · **Sep 2014 – May 2016**\n\nUniversity of Harbourtown, Harbourtown, US\n\n\
    [Probability, Sampling, Survey Design]\n";
const PHD: &str = "**PhD Statistics** · **Oct 2016 – Mar 2021**\n\nUniversity of Harbourtown, US\n";

/// What the app says to Degree, Start date year and End date year in education block `nth` of a Greenhouse
/// form, for a resume whose education part holds `degrees`, 1 paragraph for each line.
fn educated(degrees: &[&str], nth: usize) -> [String; 3] {
    let resume = degrees.join("\n");
    let mut me = known_well();
    me.about.degrees = about(&format!("# Asha Verma\n\n## EDUCATION\n\n{resume}")).degrees;
    let asked = |label: &str, control, kind: &str, options: &[&str]| {
        let asked = Field {
            section: "Education".to_owned(),
            kind: kind.to_owned(),
            ..field(label, control, true)
        };
        let key = FieldKey {
            nth,
            ..key_of(&asked)
        };
        says_at(&me, &key, &asked, options)
    };
    [
        asked("Degree", Control::Combobox, "text", &DEGREES),
        asked("Start date year", Control::Text, "number", &[]),
        asked("End date year", Control::Text, "number", &[]),
    ]
}

#[test]
fn r11_29_each_field_of_an_education_block_comes_from_1_degree() {
    let master = ["picks Master's Degree", "writes 2014", "writes 2016"];
    let doctor = [
        "picks Doctor of Philosophy (Ph.D.)",
        "writes 2016",
        "writes 2021",
    ];
    let engineer = ["picks Bachelor's Degree", "writes 2008", "writes 2012"];
    let cases = [
        (&[MS][..], 0, master),
        (&[MS, BE], 0, master),
        (&[MS, BE], 1, engineer),
        (&[BE, MS], 0, engineer),
        (&[BE, MS], 1, master),
        (&[PHD, MS, BE], 0, doctor),
        (&[PHD, MS, BE], 1, master),
        (&[PHD, MS, BE], 2, engineer),
    ];
    let wrong = cases.iter().filter_map(|(degrees, nth, answers)| {
        let said = educated(degrees, *nth);
        (said != *answers).then(|| format!("block {nth} of {}: {said:?}", degrees.len()))
    });
    assert_eq!(wrong.collect::<Vec<_>>(), [""; 0]);
}
