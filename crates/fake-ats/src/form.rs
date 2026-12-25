/// A file inside a form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentFile {
    pub field: String,
    pub name: String,
    pub kind: String,
    pub bytes: Vec<u8>,
}

/// A form as the server received it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sent {
    pub path: String,
    pub fields: Vec<(String, String)>,
    pub files: Vec<SentFile>,
}

impl Sent {
    /// Every value of a field, in the order they came.
    pub fn all(&self, field: &str) -> Vec<&str> {
        let of = self.fields.iter().filter(|(name, _)| name == field);
        of.map(|(_, value)| value.as_str()).collect()
    }

    /// The first value of a field, or `None` when the form has no such field.
    pub fn value(&self, field: &str) -> Option<&str> {
        self.all(field).first().copied()
    }

    pub fn file(&self, field: &str) -> Option<&SentFile> {
        self.files.iter().find(|file| file.field == field)
    }

    /// Reads a `multipart/form-data` body.
    pub(crate) fn read(path: &str, content_type: &str, body: &[u8]) -> Self {
        let mut sent = Self {
            path: path.to_owned(),
            ..Self::default()
        };
        let Some((_, boundary)) = content_type.split_once("boundary=") else {
            return sent;
        };
        let mark = format!("--{}", boundary.trim_matches('"'));
        for part in split(body, mark.as_bytes()).into_iter().skip(1) {
            let Some(at) = position(part, b"\r\n\r\n") else {
                continue;
            };
            let head = String::from_utf8_lossy(&part[..at]).into_owned();
            let bytes = &part[at + 4..];
            let bytes = bytes.strip_suffix(b"\r\n").unwrap_or(bytes);
            let named = |name: &str| {
                let (_, rest) = head.split_once(&format!("{name}=\""))?;
                Some(rest.split('"').next()?.to_owned())
            };
            let Some(field) = named("; name") else {
                continue;
            };
            match named("filename") {
                Some(name) if !name.is_empty() => sent.files.push(SentFile {
                    field,
                    name,
                    kind: head
                        .split_once("Content-Type: ")
                        .map(|(_, kind)| kind.trim().to_owned())
                        .unwrap_or_default(),
                    bytes: bytes.to_vec(),
                }),
                Some(_) => {}
                None => {
                    let value = String::from_utf8_lossy(bytes).into_owned();
                    sent.fields.push((field, value));
                }
            }
        }
        sent
    }
}

fn position(bytes: &[u8], wanted: &[u8]) -> Option<usize> {
    bytes.windows(wanted.len()).position(|run| run == wanted)
}

fn split<'b>(mut bytes: &'b [u8], mark: &[u8]) -> Vec<&'b [u8]> {
    let mut parts = Vec::new();
    while let Some(at) = position(bytes, mark) {
        parts.push(&bytes[..at]);
        bytes = &bytes[at + mark.len()..];
    }
    parts.push(bytes);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_keeps_each_field_and_the_bytes_of_its_file() {
        let body = b"--B\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n1\r\n--B\r\n\
            Content-Disposition: form-data; name=\"a\"\r\n\r\n2\r\n--B\r\n\
            Content-Disposition: form-data; name=\"cv\"; filename=\"cv.pdf\"\r\n\
            Content-Type: application/pdf\r\n\r\n%PDF\r\n\xff\r\n--B\r\n\
            Content-Disposition: form-data; name=\"empty\"; filename=\"\"\r\n\
            Content-Type: application/octet-stream\r\n\r\n\r\n--B--\r\n";
        let sent = Sent::read("/x", "multipart/form-data; boundary=B", body);
        assert_eq!(sent.all("a"), ["1", "2"]);
        assert_eq!(sent.files.len(), 1);
        let file = SentFile {
            field: "cv".to_owned(),
            name: "cv.pdf".to_owned(),
            kind: "application/pdf".to_owned(),
            bytes: b"%PDF\r\n\xff".to_vec(),
        };
        assert_eq!(sent.file("cv"), Some(&file));
    }
}
