/// A stream may start with this mark. Left on its line, it would hide the first event.
const BYTE_ORDER_MARK: &[u8] = "\u{feff}".as_bytes();

/// Reads server-sent events from a body that arrives in pieces, split anywhere.
#[derive(Default)]
pub(super) struct Events {
    line: Vec<u8>,
    data: Vec<u8>,
}

impl Events {
    /// The data of each event that `piece` completes. An event with no data is a keep-alive.
    pub fn completed_by(&mut self, piece: &[u8]) -> Vec<Vec<u8>> {
        let mut completed = Vec::new();
        for part in piece.split_inclusive(|byte| *byte == b'\n') {
            self.line.extend_from_slice(part);
            let Some(line) = self.line.strip_suffix(b"\n") else {
                break;
            };
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            let line = line.strip_prefix(BYTE_ORDER_MARK).unwrap_or(line);
            if let Some(value) = line.strip_prefix(b"data:") {
                if !self.data.is_empty() {
                    self.data.push(b'\n');
                }
                self.data
                    .extend_from_slice(value.strip_prefix(b" ").unwrap_or(value));
            } else if line.is_empty() && !self.data.is_empty() {
                completed.push(std::mem::take(&mut self.data));
            }
            self.line.clear();
        }
        completed
    }
}
