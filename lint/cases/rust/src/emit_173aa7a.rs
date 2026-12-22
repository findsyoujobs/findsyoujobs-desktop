pub struct App;

impl App {
    pub fn emit(&self, _event: &str, _payload: u32) -> Result<(), String> {
        Err("the window is closed".into())
    }
}

pub fn report_degraded(app: &App, failures: u32) {
    let _ = app.emit("sidecar-degraded", failures);
}
