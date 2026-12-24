pub mod app;
pub mod clock;
pub mod dispatch;
pub mod error;
pub mod event;
pub mod link;
pub mod llm;
pub mod resume;
pub mod settings;

pub struct Identity {
    pub name: &'static str,
    pub identifier: &'static str,
    pub data_folder: &'static str,
    pub version: &'static str,
}

pub fn identity() -> Identity {
    Identity {
        name: "Finds you jobs",
        identifier: "com.findsyoujobs.app",
        data_folder: "findsyoujobs",
        version: env!("CARGO_PKG_VERSION"),
    }
}
