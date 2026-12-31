use serde::{Deserialize, Serialize};

use crate::client::{Command, EventKind};
use crate::commands::browser::Done;
use crate::commands::page::LoaderId;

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

/// 1 request of a page, through all of its redirects.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct RequestId(pub String);

/// Turns the events of a page's requests on.
#[derive(Serialize)]
pub struct Enable {}

impl Command for Enable {
    const METHOD: &'static str = "Network.enable";
    type Reply = Done;
}

/// What a request is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ResourceType {
    Fetch,
    #[serde(rename = "XHR")]
    Xhr,
    #[serde(other)]
    Other,
}

/// The page begins a request.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestWillBeSent {
    pub request_id: RequestId,
    pub loader_id: LoaderId,
    #[serde(rename = "type")]
    pub kind: ResourceType,
}

impl EventKind for RequestWillBeSent {
    const METHOD: &'static str = "Network.requestWillBeSent";
}

/// The page has the whole answer to a request.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadingFinished {
    pub request_id: RequestId,
}

impl EventKind for LoadingFinished {
    const METHOD: &'static str = "Network.loadingFinished";
}

/// A request ended with no answer, or the page gave it up.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadingFailed {
    pub request_id: RequestId,
}

impl EventKind for LoadingFailed {
    const METHOD: &'static str = "Network.loadingFailed";
}
