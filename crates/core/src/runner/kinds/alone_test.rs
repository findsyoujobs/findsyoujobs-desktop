use super::*;

impl OpCtx {
    /// A run that no queue started.
    pub(crate) fn alone(core: Ctx) -> Self {
        Self {
            id: "an-operation".to_owned(),
            kind: "apply",
            cancel: CancellationToken::new(),
            parking: Parking::default(),
            place: Weak::default(),
            core,
        }
    }
}
