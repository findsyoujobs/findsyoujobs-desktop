use super::super::form::{Control, Field, FieldKey};
use super::super::words::Said;
use super::tests::{field, me, says, told};
use super::{Me, Part};
use crate::applicant::{Facts, Notice, RightToWork};
use crate::prefs::PayFloor;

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
        (
            text(
                "What is your current compensation? Would be great if you can highlight your expected compensation as well.",
            ),
            "writes Current: INR 2,500,000. Expected: INR 5,000,000",
        ),
        (
            text("What is your current salary range?"),
            "writes INR 2,500,000",
        ),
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
    let join = "If selected, how soon can you join us? (in weeks)";
    let months = "Notice period (in months)";
    let with_last_day = "Notice period in weeks (if serving please mention last working day)";
    for (days, label, words, number) in [
        (30, weeks, "writes 4 weeks and 2 days", "asks the candidate"),
        (30, join, "writes 4 weeks and 2 days", "asks the candidate"),
        (
            30,
            with_last_day,
            "writes 4 weeks and 2 days",
            "asks the candidate",
        ),
        (28, weeks, "writes 4 weeks", "writes 4"),
        (8, weeks, "writes 1 week and 1 day", "asks the candidate"),
        (7, join, "writes 1 week", "writes 1"),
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
        (
            of(
                "What is your official notice period and earliest DOJ?",
                "text",
                "",
            ),
            "writes 30 days. Earliest start date: 24 January 2027",
        ),
        (
            of(
                "Expected salary per month, and your notice period?",
                "text",
                "",
            ),
            "writes Expected: INR 416,666. Notice period: 30 days",
        ),
    ] {
        assert_eq!(says(&known_well(), &asked, &[]), answer, "{asked:?}");
    }
    let mut serving = known_well();
    serving.facts.notice = Some(Notice::Serving {
        last_day: Some("2027-01-15".to_owned()),
    });
    let in_days =
        "What is your notice period in days? If serving, please mention your last working day.";
    let asked = of(in_days, "text", "");
    let answer = "writes 21 days. Last working day: 15 January 2027";
    assert_eq!(says(&serving, &asked, &[]), answer);
    let asked = field(with_last_day, Control::Text, true);
    let answer = "writes 3 weeks. Last working day: 15 January 2027";
    assert_eq!(says(&serving, &asked, &[]), answer);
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
    let key = |section: &str, label: &str| FieldKey {
        section: section.to_owned(),
        within: String::new(),
        label: label.to_owned(),
        nth: 0,
    };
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
    let adds_to = |button: &str| Part::named(&Said::new(button));
    assert_eq!(adds_to("Education Add"), Some(Part::Degrees));
    assert_eq!(adds_to("High School Add"), None);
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

#[test]
fn r11_30_a_date_that_is_a_fact_of_the_candidate_never_gets_the_day_of_the_submit() {
    let me = known_well();
    let mut unsaid = known_well();
    unsaid.facts.notice = None;
    let start = ["writes 24 January 2027", "asks the candidate"];
    let private = ["asks the candidate"; 2];
    let unknown = ["asks a model"; 2];
    for (section, within, expected) in [
        ("", "Available start date:", start),
        ("", "Earliest Possible Start Date", start),
        (
            "Available Positions & Job Descriptions",
            "Available Start Date",
            start,
        ),
        (
            "Eligibility and Availability",
            "Available start date",
            start,
        ),
        (
            "General Information",
            "On what date are you available to begin work?",
            start,
        ),
        ("Applicant Information", "Date of Birth", private),
        ("Driver Information", "Date of Birth", private),
        ("Driver's License Request Form", "Date of Birth", private),
        ("Driver Information", "License Expiration", unknown),
        (
            "Driver's License Request Form",
            "Date of Expiration",
            unknown,
        ),
        ("Military Service", "From:", unknown),
        ("Military Service", "To:", unknown),
        ("Experience 1", "Date started", unknown),
        ("Experience 1", "Date ended", unknown),
    ] {
        let asked = Field {
            section: section.to_owned(),
            within: within.to_owned(),
            ..field("Date", Control::Text, true)
        };
        let said = [&me, &unsaid].map(|me| says(me, &asked, &[]));
        assert_eq!(said, expected, "{section} {within}");
        let optional = Field {
            required: false,
            ..asked
        };
        let empty = expected[1].replace("asks the candidate", "leaves it");
        assert_eq!(says(&unsaid, &optional, &[]), empty, "{section} {within}");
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
