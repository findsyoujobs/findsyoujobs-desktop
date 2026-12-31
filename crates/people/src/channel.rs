use tokio::sync::mpsc;

use crate::message::{FromModule, ToModule};

/// The app's end of 1 request.
pub struct AppEnd {
    pub from_module: mpsc::Receiver<FromModule>,
    pub to_module: mpsc::Sender<ToModule>,
}

/// The module's end of 1 request.
pub struct ModuleEnd {
    pub to_app: mpsc::Sender<FromModule>,
    pub from_app: mpsc::Receiver<ToModule>,
}

/// The 2 ends that 1 request runs over.
pub fn channel() -> (AppEnd, ModuleEnd) {
    let (to_app, from_module) = mpsc::channel(1);
    let (to_module, from_app) = mpsc::channel(1);
    let app = AppEnd {
        from_module,
        to_module,
    };
    (app, ModuleEnd { to_app, from_app })
}
