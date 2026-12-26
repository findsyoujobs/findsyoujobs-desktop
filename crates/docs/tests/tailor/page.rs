use findsyoujobs_docs::{html, page};

use crate::{Outcome, fixtures};

#[test]
fn each_kind_of_block_has_its_tag() {
    let drawn = html(
        "# Asha\n\n**Lead**, *now* `x`\n\n- a\n- b\n  c\n\n1. d\n\n> q\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\n---\n\n##### Deep",
    );
    assert_eq!(
        drawn,
        "<h1 dir=\"auto\">Asha</h1><p dir=\"auto\"><strong>Lead</strong>, <em>now</em> <code>x</code></p><ul><li dir=\"auto\">a</li><li dir=\"auto\">b c</li></ul><ol><li dir=\"auto\">d</li></ol><blockquote><p dir=\"auto\">q</p></blockquote><table><tbody><tr><td dir=\"auto\">A</td><td dir=\"auto\">B</td></tr><tr><td dir=\"auto\">1</td><td dir=\"auto\">2</td></tr></tbody></table><hr><h4 dir=\"auto\">Deep</h4>"
    );
}

#[test]
fn a_tag_or_a_bad_link_in_the_text_stays_text() {
    let hostile = "<script>alert(1)</script>\n\n- <img src=x onerror=alert(1)>\n\n[a](javascript:alert(1))\n\n[b](https://x.example/\"onclick=\"y)\n\n[c](data:text/html,x)\n\n# </title><script>\n\n**<b>**";
    for drawn in [html(hostile), page(hostile, "</title><script>x</script>")] {
        for bad in [
            "<script",
            "<img",
            "<b>",
            "href=\"javascript",
            "href=\"data",
            "\"onclick",
        ] {
            assert!(!drawn.contains(bad), "{bad} in {drawn}");
        }
    }
    assert!(html("[me](https://a.example)").contains("<a href=\"https://a.example\">me</a>"));
    assert!(html("[me](MAILTO:a@b.example)").contains("<a href=\"MAILTO:"));
}

#[test]
fn an_unclosed_mark_is_text_and_a_long_line_of_them_ends() {
    assert_eq!(html("2 * 3 ** 4 `"), "<p dir=\"auto\">2 * 3 ** 4 `</p>");
    assert_eq!(html("a \\* b \\"), "<p dir=\"auto\">a * b \\</p>");
    for mark in ["*", "**a", "[", "[a](", "`", "\\", "*a **b "] {
        let long = mark.repeat(10_000);
        assert!(!html(&long).is_empty());
    }
}

#[test]
fn every_fixture_keeps_its_words() -> Outcome {
    for (path, text) in fixtures()? {
        let drawn = html(&text);
        let mut words = String::new();
        let mut is_tag = false;
        for c in drawn.replace("</", " </").chars() {
            match c {
                '<' => is_tag = true,
                '>' => is_tag = false,
                _ if !is_tag => words.push(c),
                _ => {}
            }
        }
        let words = words
            .replace("&amp;", "&")
            .replace("&quot;", "\"")
            .replace("&lt;", "<");
        let plain = |text: &str| -> String {
            text.chars()
                .filter(|c| c.is_alphanumeric() || *c == '&')
                .collect()
        };
        let no_marks: Vec<&str> = text
            .lines()
            .map(|line| line.trim_start_matches(['#', '-', ' ']))
            .collect();
        assert_eq!(plain(&words), plain(&no_marks.join("\n")), "{path:?}");
    }
    Ok(())
}
