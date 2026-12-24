pub async fn never_ends_through_a_re_export() {
    futures::future::pending().await
}
