use findsyoujobs_core::error::{CoreError, ErrorCode};

#[test]
fn the_log_line_of_an_error_names_its_code_and_its_detail() {
    assert_eq!(
        CoreError::new(ErrorCode::InvalidInput, "app.info takes no name").to_string(),
        "InvalidInput: app.info takes no name"
    );
}
