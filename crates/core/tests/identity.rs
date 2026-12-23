use findsyoujobs_core::identity;

#[test]
fn the_os_shows_the_name_finds_you_jobs() {
    assert_eq!(identity().name, "Finds you jobs");
}

#[test]
fn the_identifier_differs_from_the_old_apps() {
    assert_eq!(identity().identifier, "com.findsyoujobs.app");
}

#[test]
fn the_data_folder_differs_from_the_old_apps() {
    assert_eq!(identity().data_folder, "findsyoujobs");
}

#[test]
fn the_version_is_the_workspace_version() {
    assert_eq!(identity().version, "0.1.0");
}
