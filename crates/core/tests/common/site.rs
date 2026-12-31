use std::sync::Arc;

use findsyoujobs_core::people::Module;

/// A module for a site that no test of this file asks anything.
pub fn a_site() -> Module {
    Module {
        name: "Peoplesite",
        origin: "https://people.example".to_owned(),
        sent: "/sent/",
        serve: Arc::new(|_, _| Box::pin(async {})),
    }
}
