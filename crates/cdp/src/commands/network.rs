use serde::{Deserialize, Serialize};

use crate::client::Command;
use crate::commands::browser::Done;

/// The cookies that Chrome sends to these addresses.
#[derive(Serialize)]
pub struct GetCookies {
    pub urls: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Cookies {
    pub cookies: Vec<Cookie>,
}

/// Which cookie it is. Its value stays in Chrome.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cookie {
    pub name: String,
    pub domain: String,
    pub path: String,
}

impl Command for GetCookies {
    const METHOD: &'static str = "Network.getCookies";
    type Reply = Cookies;
}

/// Removes 1 cookie.
#[derive(Serialize)]
pub struct DeleteCookies(pub Cookie);

impl Command for DeleteCookies {
    const METHOD: &'static str = "Network.deleteCookies";
    type Reply = Done;
}

/// Removes everything a site keeps in the profile, such as its local storage.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearDataForOrigin {
    pub origin: String,
    pub storage_types: &'static str,
}

impl Command for ClearDataForOrigin {
    const METHOD: &'static str = "Storage.clearDataForOrigin";
    type Reply = Done;
}
