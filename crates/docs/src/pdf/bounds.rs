//! hayro-syntax inflates a stream whole and has no limit, so a small file could fill the memory.
//! These checks measure the streams first.

use std::io::Read;

use flate2::bufread::DeflateDecoder;
use hayro_syntax::object::Object;
use hayro_syntax::{Filter, Pdf};

use crate::ImportError;
use crate::limits::{Deadline, MAX_PART_BYTES, at_most};

const MAX_INFLATED_BYTES: usize = 256 << 20;
const MAX_UNMEASURED_BYTES: usize = 128 << 10;
/// Flate packs at most 1,032 bytes into 1, so fewer bytes than this can't unpack to a full part.
const MIN_PACKED_PART: usize = 40_000;
const MAX_LAYERS: usize = 16;
const MAX_OPEN_STREAMS: usize = 64;
const MAX_LINE_END: usize = 4;
const WINDOW: usize = 32_768;

/// Checks the streams that stand in the file as they are.
///
/// hayro-syntax unpacks the streams that hold objects while it opens the file. One of those that is
/// encrypted, or packed in another way than Flate, can't be measured here, so all of them together
/// get a small limit.
pub(crate) fn check_file(bytes: &[u8], deadline: &Deadline) -> Result<(), ImportError> {
    let mut left = MAX_INFLATED_BYTES;
    let mut unmeasured = 0;
    let mut open = 0_usize;
    let mut last = 0;
    for at in find_all(bytes, b"stream") {
        deadline.check()?;
        let before = &bytes[last..at];
        last = at;
        if before.ends_with(b"end") {
            open = open.saturating_sub(1);
            continue;
        }
        open += 1;
        at_most(MAX_OPEN_STREAMS, open, ImportError::DocUnreadable)?;
        let data = bytes[at..].strip_prefix(b"stream").unwrap_or_default();
        let line_end = data
            .iter()
            .take_while(|byte| byte.is_ascii_whitespace())
            .count();
        let mut measured = 0;
        for skip in 0..=line_end.min(MAX_LINE_END) {
            measured = measured.max(check_inflated(&data[skip..], &mut left)?);
        }
        if holds_objects(before) {
            let length = find_all(data, b"endstream").next().unwrap_or(data.len());
            unmeasured += length.saturating_sub(measured);
        }
        at_most(MAX_UNMEASURED_BYTES, unmeasured, ImportError::DocUnsafe)?;
    }
    Ok(())
}

fn holds_objects(before: &[u8]) -> bool {
    let start = find_all(before, b"obj").last().unwrap_or(0);
    let dict = without_escapes(&before[start..]);
    let has = |key: &[u8]| {
        dict.split(|byte| *byte == b'/').any(|name| {
            let rest = name.strip_prefix(key);
            rest.is_some_and(|rest| !rest.first().is_some_and(u8::is_ascii_alphanumeric))
        })
    };
    has(b"Filter") && (has(b"First") || has(b"W"))
}

/// A name in a PDF can hide a letter behind its code, such as "/#46irst" for "/First".
fn without_escapes(dict: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(dict.len());
    let mut rest = dict;
    while let Some((byte, after)) = rest.split_first() {
        let letter = after
            .split_first_chunk::<2>()
            .filter(|_| *byte == b'#')
            .and_then(|(code, after)| {
                let code = str::from_utf8(code).ok()?;
                Some((u8::from_str_radix(code, 16).ok()?, after))
            });
        let (letter, after) = letter.unwrap_or((*byte, after));
        out.push(letter);
        rest = after;
    }
    out
}

pub(crate) fn check_streams(pdf: &Pdf, deadline: &Deadline) -> Result<(), ImportError> {
    let mut left = MAX_INFLATED_BYTES;
    for object in pdf.objects() {
        deadline.check()?;
        let Object::Stream(stream) = object else {
            continue;
        };
        let filters = stream.filters();
        let image = |filter: &Filter| {
            matches!(
                filter,
                Filter::DctDecode
                    | Filter::JpxDecode
                    | Filter::Jbig2Decode
                    | Filter::CcittFaxDecode
            )
        };
        if filters.iter().any(image) {
            continue;
        }
        let data = stream.raw_data();
        if filters
            .iter()
            .all(|filter| matches!(filter, Filter::FlateDecode | Filter::Crypt))
        {
            check_inflated(&data, &mut left)?;
        } else {
            at_most(MAX_UNMEASURED_BYTES, data.len(), ImportError::DocUnsafe)?;
        }
    }
    Ok(())
}

fn find_all<'b>(bytes: &'b [u8], needle: &'b [u8]) -> impl DoubleEndedIterator<Item = usize> + 'b {
    bytes
        .windows(needle.len())
        .enumerate()
        .filter(move |(_, window)| *window == needle)
        .map(|(at, _)| at)
}

/// Counts what the data inflates to, and what that inflates to in turn, because a stream may be
/// packed more than once. Returns how many bytes of the data are 1 whole Flate stream.
fn check_inflated(data: &[u8], left: &mut usize) -> Result<usize, ImportError> {
    let (mut inflated, measured) = inflate(data, left)?;
    for _ in 0..MAX_LAYERS {
        if (..MIN_PACKED_PART).contains(&inflated.len()) {
            return Ok(measured);
        }
        (inflated, _) = inflate(&inflated, left)?;
    }
    Err(ImportError::DocUnsafe)
}

/// Gives the inflated bytes up to the first broken one, and how many bytes they took if none is
/// broken, else 0. hayro-syntax skips a zlib header by the same rule, and reads any other data as
/// Flate from its first byte.
fn inflate(data: &[u8], left: &mut usize) -> Result<(Vec<u8>, usize), ImportError> {
    let data = match data {
        [head, flags, body @ ..]
            if head & 0x0f == 8
                && flags & 0x20 == 0
                && u16::from_be_bytes([*head, *flags]).is_multiple_of(31) =>
        {
            body
        }
        _ => data,
    };
    let limit = MAX_PART_BYTES.min(*left);
    let mut decoder = DeflateDecoder::new(data);
    let mut window = vec![0; WINDOW];
    let mut out = Vec::new();
    let used = loop {
        match decoder.read(&mut window) {
            Ok(0) => break usize::try_from(decoder.total_in()).unwrap_or(0),
            Ok(count) => out.extend_from_slice(&window[..count]),
            Err(_broken) => break 0,
        }
        at_most(limit, out.len(), ImportError::DocUnsafe)?;
    };
    *left -= out.len();
    Ok((out, used))
}
