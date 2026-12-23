use findsyoujobs_core::identity;

fn context() -> tauri::Context<tauri::Wry> {
    tauri::generate_context!()
}

#[test]
fn the_bundle_takes_its_name_and_identifier_from_core() {
    let context = context();
    assert_eq!(
        context.config().product_name.as_deref(),
        Some(identity().name)
    );
    assert_eq!(context.config().identifier, identity().identifier);
}

#[test]
fn the_bundle_version_is_the_core_version() {
    assert_eq!(
        context().package_info().version.to_string(),
        identity().version
    );
}

#[test]
fn one_window_named_like_the_app_opening_at_1280_by_800_and_at_least_1024_by_680() {
    let context = context();
    let windows: Vec<_> = context
        .config()
        .app
        .windows
        .iter()
        .map(|window| {
            (
                window.title.as_str(),
                window.width,
                window.height,
                window.min_width,
                window.min_height,
            )
        })
        .collect();
    assert_eq!(
        windows,
        [(identity().name, 1280.0, 800.0, Some(1024.0), Some(680.0))]
    );
}
