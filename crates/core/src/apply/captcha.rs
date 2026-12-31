//! What a run does when the page shows a CAPTCHA.

/// The flag of [`at_captcha`]. `true` gives the candidate the page to solve a CAPTCHA by hand.
pub(super) const HUMAN_IN_THE_LOOP: bool = false;

/// Who goes on after a CAPTCHA came up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Next {
    /// The run waits, and the candidate can solve it in the live view and hand back.
    Candidate,
    /// The run goes on at once and asks nobody.
    Run,
}

/// The 1 place that both CAPTCHA stops of a run call: before the click on Submit and after it. It does
/// not solve the CAPTCHA and does not touch the page. It hands the control back.
pub(super) fn at_captcha(human_in_the_loop: bool) -> Next {
    match human_in_the_loop {
        true => Next::Candidate,
        false => Next::Run,
    }
}

#[cfg(test)]
mod next_test;
