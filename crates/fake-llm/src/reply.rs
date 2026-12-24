use tokio::sync::oneshot;

/// 1 reply of the fake server, written to the socket step by step.
pub struct Reply {
    pub(crate) steps: Vec<Step>,
    ending: &'static [u8],
}

pub(crate) enum Step {
    Write(Vec<u8>),
    Hold {
        reached: oneshot::Sender<()>,
        open: oneshot::Receiver<()>,
    },
}

const LAST_CHUNK: &[u8] = b"0\r\n\r\n";

impl Reply {
    /// No reply: the server reads the request and closes the connection.
    pub fn nothing() -> Self {
        Self {
            steps: Vec::new(),
            ending: b"",
        }
    }

    pub fn new(status: u16, headers: &[(&str, &str)]) -> Self {
        Self::nothing().head(status, headers)
    }

    /// A reply with status 200 and a stream of events for its body.
    pub fn stream() -> Self {
        Self::nothing().stream_head()
    }

    /// The status line and the headers.
    pub fn head(mut self, status: u16, headers: &[(&str, &str)]) -> Self {
        let mut head =
            format!("HTTP/1.1 {status} \r\nconnection: close\r\ntransfer-encoding: chunked\r\n");
        for (name, value) in headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        self.steps.push(Step::Write(head.into_bytes()));
        self.ending = LAST_CHUNK;
        self
    }

    pub fn stream_head(self) -> Self {
        self.head(200, &[("content-type", "text/event-stream")])
    }

    /// 1 more piece of the body, sent as 1 HTTP chunk.
    pub fn chunk(mut self, bytes: impl AsRef<[u8]>) -> Self {
        let bytes = bytes.as_ref();
        let mut chunk = format!("{:x}\r\n", bytes.len()).into_bytes();
        chunk.extend_from_slice(bytes);
        chunk.extend_from_slice(b"\r\n");
        self.steps.push(Step::Write(chunk));
        self
    }

    /// Stops here. The first channel says that the server sent all the steps before it, and the
    /// second lets it go on. Without that word it waits until the client leaves.
    pub fn hold(mut self) -> (Self, oneshot::Receiver<()>, oneshot::Sender<()>) {
        let (reached, was_reached) = oneshot::channel();
        let (let_go, open) = oneshot::channel();
        self.steps.push(Step::Hold { reached, open });
        (self, was_reached, let_go)
    }

    /// Closes the connection after the last step, with no end of the body.
    pub fn cut(mut self) -> Self {
        self.ending = b"";
        self
    }

    pub(crate) fn into_steps(mut self) -> Vec<Step> {
        self.steps.push(Step::Write(self.ending.to_vec()));
        self.steps
    }
}
