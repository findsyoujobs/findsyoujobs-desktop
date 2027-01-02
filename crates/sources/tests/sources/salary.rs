use findsyoujobs_sources::salary::{Period, Salary};

fn pay(min: impl Into<Option<i64>>, max: impl Into<Option<i64>>, currency: &str) -> Option<Salary> {
    Some(Salary {
        min: min.into(),
        max: max.into(),
        currency: Some(currency.to_string()).filter(|code| !code.is_empty()),
    })
}

#[test]
fn stated_pay_becomes_whole_units_a_year() {
    for (text, expected) in [
        ("$120k–$150k", pay(120_000, 150_000, "USD")),
        ("$120,000 - $150,000 per year", pay(120_000, 150_000, "USD")),
        (
            "Annual Salary: $222,800—$290,000 USD",
            pay(222_800, 290_000, "USD"),
        ),
        ("$150,000.00 - $180,000.25", pay(150_000, 180_000, "USD")),
        ("120000-150000 USD", pay(120_000, 150_000, "USD")),
        ("120-150k usd", pay(120_000, 150_000, "USD")),
        ("$120 to $150K", pay(120_000, 150_000, "USD")),
        ("$120k - 150", pay(120_000, 150_000, "USD")),
        ("$403k", pay(403_000, 403_000, "USD")),
        ("between $90,000 and $120k", pay(90_000, 120_000, "USD")),
        ("$150k - $120k", pay(120_000, 150_000, "USD")),
        ("€60,000", pay(60_000, 60_000, "EUR")),
        ("€60.000 - €75.000", pay(60_000, 75_000, "EUR")),
        ("62.500,50 € p.a.", pay(62_501, 62_501, "EUR")),
        ("120 000 € - 140\u{202f}000 €", pay(120_000, 140_000, "EUR")),
        ("CHF 120'000", pay(120_000, 120_000, "CHF")),
        ("£85k", pay(85_000, 85_000, "GBP")),
        ("150k", pay(150_000, 150_000, "")),
        ("$1.2M", pay(1_200_000, 1_200_000, "USD")),
        ("$1.234M", pay(1_234_000, 1_234_000, "USD")),
        ("$1,234k", pay(1_234_000, 1_234_000, "USD")),
        ("$1.234.567", pay(1_234_567, 1_234_567, "USD")),
    ] {
        assert_eq!(Salary::from_text(text), expected, "{text}");
    }
}

#[test]
fn indian_amounts_read_in_lakhs_and_crores() {
    for (text, expected) in [
        ("₹12L – ₹18L per annum", pay(1_200_000, 1_800_000, "INR")),
        ("12 to 18 lakhs INR", pay(1_200_000, 1_800_000, "INR")),
        (
            "₹20,00,000 - ₹35,00,000 a year",
            pay(2_000_000, 3_500_000, "INR"),
        ),
        ("₹ 25-40 LPA", pay(2_500_000, 4_000_000, "INR")),
        ("12.5 LPA", pay(1_250_000, 1_250_000, "INR")),
        ("Rs. 15 lacs", pay(1_500_000, 1_500_000, "INR")),
        ("Rs 15,00,000", pay(1_500_000, 1_500_000, "INR")),
        ("₹1.2 Cr", pay(12_000_000, 12_000_000, "INR")),
        ("12L - 18L", pay(1_200_000, 1_800_000, "")),
        ("1.5 crore", pay(15_000_000, 15_000_000, "")),
        ("₹50,000 per month", pay(600_000, 600_000, "INR")),
        ("₹50,000", None),
        ("INR 90,000", None),
    ] {
        assert_eq!(Salary::from_text(text), expected, "{text}");
    }
}

/// Glassdoor shows a reader in India "$1L" for a job whose text says $117,000 to $142,000.
#[test]
fn r5_11_a_foreign_pay_in_whole_lakhs_is_the_widest_pay_its_words_can_mean() {
    for (text, expected) in [
        ("$1L (Employer provided)", pay(100_000, 150_000, "USD")),
        ("$2L (Employer provided)", pay(150_000, 250_000, "USD")),
        ("$1L - $2L (Glassdoor Est.)", pay(100_000, 250_000, "USD")),
        ("$87K - $1L", pay(87_000, 150_000, "USD")),
        ("£2L – £3L", pay(150_000, 350_000, "GBP")),
        ("$87K - $95K", pay(87_000, 95_000, "USD")),
        ("$142,000", pay(142_000, 142_000, "USD")),
    ] {
        assert_eq!(Salary::from_text(text), expected, "{text}");
    }
}

/// What Glassdoor showed of 12 jobs on 2027-01-01: the pay on the card, and what the text says of pay.
#[test]
fn r5_11_the_text_of_a_job_states_the_pay_that_a_site_rounded_to_lakhs() {
    for (field, text, expected) in [
        (
            "$87K - $2L (Employer provided)",
            "A reasonable estimate of the current range is $86,700 to $170,900.",
            pay(86_700, 170_900, "USD"),
        ),
        (
            "$50K - $1L (Employer provided)",
            "The compensation for this role is USD $50,100.00 - USD $99,800.00 / Year*",
            pay(50_100, 99_800, "USD"),
        ),
        (
            "$1L - $2L (Employer provided)",
            "USD $102,100 - $202,200 per year. In those locations, USD $133,800 - $219,200 per year.",
            pay(102_100, 219_200, "USD"),
        ),
        (
            "$2L - $4L (Employer provided)",
            "165,000 USD – 312,000 USD for Level 4; and 202,500 USD – 383,500 USD for Level 5.",
            pay(165_000, 383_500, "USD"),
        ),
        (
            "$2L (Employer provided)",
            "USA, NY, New York - 158,100.00 - 213,800.00 USD annually",
            pay(158_100, 213_800, "USD"),
        ),
        (
            "$3L - $5L (Employer provided)",
            "Salary range: $250,000 to $500,000 annually.",
            pay(250_000, 500_000, "USD"),
        ),
        (
            "$1L (Employer provided)",
            "$125,000 annual base salary and $150,000 OTE (on-target earnings)",
            pay(125_000, 125_000, "USD"),
        ),
        (
            "$1L - $2L (Employer provided)",
            "Job ID: 111452 The expected base pay range for this position is $138,000 to $160,000 per year.",
            pay(138_000, 160_000, "USD"),
        ),
        (
            "$1L - $2L (Glassdoor Est.)",
            "$169,300.00 to $237,200.00. New York City Metro Area: $194,600.00 - $328,600.00",
            None,
        ),
        (
            "$76K - $1L (Employer provided)",
            "We empower our 99,000+ associates to bring their skills.",
            None,
        ),
        (
            "$63K - $95K (Employer provided)",
            "Pay Details: $63, 440 - $94,640 USD",
            None,
        ),
        ("₹12L – ₹18L", "₹12,50,000 to ₹18,20,000 a year", None),
    ] {
        assert_eq!(Salary::in_text(text, field), expected, "{field}");
    }
}

#[test]
fn an_hour_a_day_a_week_and_a_month_become_a_year() {
    for (text, expected) in [
        ("$50/hr", pay(104_000, 104_000, "USD")),
        ("$45.50 - $65 per hour", pay(94_640, 135_200, "USD")),
        ("Hourly: $50 to $65", pay(104_000, 135_200, "USD")),
        ("$50/hr - $65/hr", pay(104_000, 135_200, "USD")),
        ("£450 per day", pay(117_000, 117_000, "GBP")),
        ("£450 a day", pay(117_000, 117_000, "GBP")),
        ("$1,200 weekly", pay(62_400, 62_400, "USD")),
        ("8000 EUR monthly", pay(96_000, 96_000, "EUR")),
        ("SEK 45 000/month", pay(540_000, 540_000, "SEK")),
        (
            "$50 per hour ($104,000 per year)",
            pay(104_000, 104_000, "USD"),
        ),
        (
            "40 hours per week, $25 per hour",
            pay(52_000, 52_000, "USD"),
        ),
        ("¥8,000,000 per year", pay(8_000_000, 8_000_000, "JPY")),
        ("$1,000 - $2k per week", pay(52_000, 104_000, "USD")),
        ("¥500,000", None),
        ("KRW 60,000,000", pay(60_000_000, 60_000_000, "KRW")),
        ("KRW 5,000,000", None),
        ("$4,500", None),
    ] {
        assert_eq!(Salary::from_text(text), expected, "{text}");
    }
}

#[test]
fn a_code_beats_a_symbol_and_a_dollar_sign_with_a_country_is_not_us() {
    for (text, currency) in [
        ("$100k CAD", "CAD"),
        ("CA$100k", "CAD"),
        ("C$100k", "CAD"),
        ("A$100k", "AUD"),
        ("AU$100k", "AUD"),
        ("S$100k", "SGD"),
        ("HK$100k", "HKD"),
        ("NZ$100k", "NZD"),
        ("US$100k", "USD"),
        ("R$100k", "BRL"),
        ("MX$100k", "MXN"),
        ("100k AUD", "AUD"),
        ("100k zł", "PLN"),
        ("₪100k", "ILS"),
        ("100k kr", ""),
        ("100k", ""),
        ("100k Causd", ""),
    ] {
        assert_eq!(
            Salary::from_text(text),
            pay(100_000, 100_000, currency),
            "{text}"
        );
    }
}

#[test]
fn an_open_range_states_1_end() {
    for (text, expected) in [
        ("from $120,000", pay(120_000, None, "USD")),
        ("Starting at $120k", pay(120_000, None, "USD")),
        ("$120,000+", pay(120_000, None, "USD")),
        ("Up to $150k", pay(None, 150_000, "USD")),
        ("max. €90.000", pay(None, 90_000, "EUR")),
        ("$150k base, from $200k OTE", pay(150_000, None, "USD")),
        ("$150k+ to $180k", pay(150_000, 180_000, "USD")),
        ("from $120k to $150k", pay(120_000, 150_000, "USD")),
    ] {
        assert_eq!(Salary::from_text(text), expected, "{text}");
    }
}

#[test]
fn a_minimum_and_a_maximum_stated_apart_are_1_range() {
    for (text, expected) in [
        (
            "from $120,000, up to $150,000",
            pay(120_000, 150_000, "USD"),
        ),
        (
            "Pay range from $120k up to $150k",
            pay(120_000, 150_000, "USD"),
        ),
        ("min $120k max $150k", pay(120_000, 150_000, "USD")),
        ("up to $150k, from $120k", pay(120_000, 150_000, "USD")),
        ("from $150k, up to $150k", pay(150_000, 150_000, "USD")),
        ("from $150k, up to $20k bonus", pay(150_000, None, "USD")),
        ("up to $20k bonus, from $150k", None),
        ("up to $150k, $130k base, $200k+", None),
    ] {
        assert_eq!(Salary::from_text(text), expected, "{text}");
    }
}

#[test]
fn every_amount_in_a_pay_field_is_pay_and_the_maximum_is_the_largest() {
    for (text, expected) in [
        (
            "$150k - $180k base, $200k - $250k OTE",
            pay(150_000, 250_000, "USD"),
        ),
        ("$180k base + $20k bonus", pay(180_000, 180_000, "USD")),
        ("$25,000 relocation package", pay(25_000, 25_000, "USD")),
        (
            "San Francisco: $200,000 - $240,000. Austin: $170,000 - $210,000",
            pay(200_000, 240_000, "USD"),
        ),
    ] {
        assert_eq!(Salary::from_text(text), expected, "{text}");
    }
}

#[test]
fn words_and_numbers_that_are_not_pay_give_no_salary() {
    for text in [
        "",
        "Competitive",
        "DOE",
        "Great benefits and 401k match",
        "401(k) and 403b",
        "5 days a week, 8 hours",
        "10% bonus and 0.5% equity",
        "$0 - $0",
        "Founded in 2019, 5,000 people",
        "999999999999999999999999999999999999999999k",
    ] {
        assert_eq!(Salary::from_text(text), None, "{text}");
    }
}

#[test]
fn a_sources_own_pay_fields_become_a_year() {
    for (min, max, currency, period, expected) in [
        (
            Some(189_000.0),
            Some(283_000.0),
            Some("USD"),
            Period::Year,
            pay(189_000, 283_000, "USD"),
        ),
        (
            Some(50.0),
            Some(65.0),
            Some("usd"),
            Period::Hour,
            pay(104_000, 135_200, "USD"),
        ),
        (
            Some(4_000.0),
            None,
            Some("EUR"),
            Period::Month,
            pay(48_000, None, "EUR"),
        ),
        (
            None,
            Some(300.0),
            Some("GBP"),
            Period::Day,
            pay(None, 78_000, "GBP"),
        ),
        (
            Some(1_000.0),
            Some(1_000.0),
            None,
            Period::Week,
            pay(52_000, 52_000, ""),
        ),
        (
            Some(60_000.0),
            None,
            Some(" "),
            Period::Year,
            pay(60_000, None, ""),
        ),
        (
            Some(0.0),
            Some(120_000.0),
            Some("USD"),
            Period::Year,
            pay(None, 120_000, "USD"),
        ),
        (
            Some(150_000.0),
            Some(120_000.0),
            Some("USD"),
            Period::Year,
            pay(120_000, 150_000, "USD"),
        ),
        (Some(120.0), Some(150.0), Some("USD"), Period::Year, None),
        (Some(0.0), Some(0.0), Some("USD"), Period::Year, None),
        (None, None, Some("USD"), Period::Year, None),
        (
            Some(f64::NAN),
            Some(f64::INFINITY),
            Some("USD"),
            Period::Year,
            None,
        ),
        (Some(-120_000.0), None, Some("USD"), Period::Year, None),
        (
            Some(999_999_999_999.0),
            Some(1e12),
            Some("USD"),
            Period::Year,
            pay(999_999_999_999, None, "USD"),
        ),
    ] {
        assert_eq!(
            Salary::yearly(min, max, currency, period),
            expected,
            "{min:?} {max:?} {currency:?} {period:?}"
        );
    }
}

#[test]
fn a_currency_that_is_no_3_letter_code_is_left_out() {
    let stated = |code| Salary::yearly(Some(60_000.0), None, Some(code), Period::Year);
    assert_eq!(stated(" eur "), pay(60_000, None, "EUR"));
    for code in ["€", "US Dollar", "U$D", "EURO"] {
        assert_eq!(stated(code), pay(60_000, None, ""), "{code}");
    }
}
