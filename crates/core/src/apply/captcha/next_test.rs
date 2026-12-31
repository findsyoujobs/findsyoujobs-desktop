use super::*;

#[test]
fn r11_20_a_captcha_goes_to_the_candidate_only_with_a_human_in_the_loop() {
    assert_eq!(at_captcha(true), Next::Candidate);
    assert_eq!(at_captcha(false), Next::Run);
}
