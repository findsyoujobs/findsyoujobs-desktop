use findsyoujobs_sources::text::{moment, plain};

#[test]
fn html_becomes_lines_a_person_can_read() {
    for (html, text) in [
        (
            "<p>You build agents.</p><p>With customers.</p>",
            "You build agents.\nWith customers.",
        ),
        (
            "<h2>About</h2>\n\n<div><p>We <b>ship</b> <i>daily</i>.</p></div>",
            "About\nWe ship daily.",
        ),
        (
            "<ul><li>Python</li><li><p>Rust</p></li></ul>Apply",
            "- Python\n- Rust\nApply",
        ),
        ("<ul><li></li><li>Keep</li></ul>", "- Keep"),
        ("<ul><li>Keep</li><li></li></ul>End", "- Keep\nEnd"),
        ("<ul><li></li></ul>", ""),
        ("<ul><li><p>-5 degrees</p></li></ul>", "- -5 degrees"),
        ("<ul><li>&nbsp;<b>Bold</b> text</li></ul>", "- Bold text"),
        ("<ul><li>< 5 years</li><li></ul>End", "- < 5 years\nEnd"),
        ("<ol><li>A<ul><li>B</li></ul></li></ol>", "- A\n- B"),
        ("<li>- dash", "- - dash"),
        ("One<br>Two<br/>Three<BR />Four", "One\nTwo\nThree\nFour"),
        ("Fast&nbsp;&nbsp;pace  and\ttabs", "Fast pace and tabs"),
        (
            "R&amp;D, AT&T, caf&eacute;, &#8217;s, &#x2014;, &#X2014;, &euro;5",
            "R&D, AT&T, café, ’s, —, —, €5",
        ),
        (
            "&bogus; &#0; &#xD800; &#99999999999;",
            "&bogus; &#0; &#xD800; &#99999999999;",
        ),
        ("Teams of 5 < 10 and 7 > 3", "Teams of 5 < 10 and 7 > 3"),
        (
            "<a href=\"https://x.example/?a>b\" title='>'>Apply</a> now",
            "Apply now",
        ),
        (
            "<style>p { color: red }</style><script>if (a < b) { x() }</script>Text",
            "Text",
        ),
        ("<!-- hidden <b>note</b> -->Text<!---->", "Text"),
        ("<SCRIPT type=\"x\">\n1\n</SCRIPT >Text", "Text"),
        ("<script>x</scriptx>hidden</script>Text", "Text"),
        ("<script>x</script/>Text", "Text"),
        ("<style>x</style", ""),
        ("<title>Job 1</title>Text", "Text"),
        ("<TITLE>a <b>b</b></Title>Text", "Text"),
        (
            "<table><tr><td>Pay</td><td>High</td></tr></table>",
            "Pay High",
        ),
        ("<o:p>Word</o:p> <h1-custom>x</h1-custom>", "Word x"),
        ("A<b>B</b>C", "ABC"),
        ("a\n\n\n\n<p></p><p></p>b", "a\nb"),
        ("&lt;b&gt;", "<b>"),
        ("", ""),
        ("<p> </p>", ""),
        ("Unclosed <b", "Unclosed"),
        ("Text<!-- open <p>note</p>", "Text"),
        ("Text<script>x()", "Text"),
        ("<!DOCTYPE html><?xml ?>Text", "Text"),
        ("<p>One\ntwo</p>", "One two"),
    ] {
        assert_eq!(plain(html), text, "{html}");
    }
}

#[test]
fn a_large_or_hostile_text_is_read_in_a_moment() {
    for (html, length) in [
        ("<".repeat(200_000), 200_000),
        ("<a \"".repeat(50_000), 0),
        ("<!--".repeat(50_000), 0),
        ("<p>word</p>".repeat(20_000), 99_999),
        ("<script></script>".repeat(50_000), 0),
        (format!("<script>{}", "</scrip>".repeat(50_000)), 0),
        ("&amp".repeat(50_000), 200_000),
    ] {
        let started = std::time::Instant::now();
        assert_eq!(plain(&html).len(), length);
        assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
    }
}

#[test]
fn every_date_form_a_source_sends_becomes_1_moment() {
    for (text, expected) in [
        ("2026-12-23T00:00:00Z", Some(1_797_984_000_000)),
        ("2026-12-22T19:00:00-05:00", Some(1_797_984_000_000)),
        ("2026-12-23T00:00:00.155+00:00", Some(1_797_984_000_155)),
        ("2026-12-23", Some(1_797_984_000_000)),
        ("2026-12-23T00:00:00", Some(1_797_984_000_000)),
        ("2026-12-23 00:00:00 UTC", Some(1_797_984_000_000)),
        ("Wed, 23 Dec 2026 00:00:00 +0000", Some(1_797_984_000_000)),
        (" 2026-12-23 ", Some(1_797_984_000_000)),
        ("Posted Today", None),
        ("2026-13-01", None),
        ("23/12/2026", None),
        ("", None),
    ] {
        assert_eq!(moment(text), expected, "{text}");
    }
}
