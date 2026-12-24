//! P20: the app opens an outside link exactly when its scheme is `http`, `https` or `mailto`.
//!
//! Domain: every sequence of 0 to 64 bytes, as `opens_in_browser` gets it: the link the `url` crate
//! wrote back, whose scheme is in lower case and ends at the first colon.
//! Bound: 64 bytes. The proof assumes `len <= MAX_BYTES`. It takes any bytes, because Kani 0.69.0
//! did not finish in 10 minutes when it first had to find which of them are text.
//!
//! The proof calls the real `opens_in_browser`. `ExternalLink::parse` is the only way to a link the
//! browser can get, and it asks `opens_in_browser` about the very text it keeps. The R1.9 tests hold
//! that call, and they cover links up to 100,000 characters.
//!
//! The resume half of P20, which adds `tel`, comes with R4.7 in step 4.

use findsyoujobs_core::link::opens_in_browser;

const MAX_BYTES: usize = 64;

fn scheme(link: &[u8]) -> Option<&[u8]> {
    let mut end = 0;
    while end < link.len() {
        if link[end] == b':' {
            return Some(&link[..end]);
        }
        end += 1;
    }
    None
}

#[kani::proof]
#[kani::unwind(66)]
fn p20_a_link_opens_exactly_when_its_scheme_is_http_https_or_mailto() {
    let bytes: [u8; MAX_BYTES] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= MAX_BYTES);
    let link = &bytes[..len];

    let allowed = matches!(scheme(link), Some(b"http" | b"https" | b"mailto"));
    if opens_in_browser(link) {
        assert!(
            allowed,
            "P20: a link that opens has the scheme http, https or mailto"
        );
    } else {
        assert!(
            !allowed,
            "P20: a link with the scheme http, https or mailto opens"
        );
    }
}
