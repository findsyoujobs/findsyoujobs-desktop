use std::fs::File;
use std::io::{self, BufReader, ErrorKind, Read};
use std::ops::RangeInclusive;
use std::path::Path;

use crate::{StoreError, beside, database};

const MAGIC: &[u8] = b"SQLite format 3\0";
const HEADER: u64 = 100;
const VERSION_AT: usize = 60;

const WAL_HEADER: usize = 32;
const WAL_FORMAT: u32 = 3_007_000;
const LITTLE_ENDIAN_WAL: u32 = 0x377f_0682;
const BIG_ENDIAN_WAL: u32 = 0x377f_0683;
const FRAME_HEADER: usize = 24;
const PAGE_SIZES: RangeInclusive<u32> = 512..=65_536;
const BUFFER: usize = 1_048_576;

type Pair = (u32, u32);

/// Reads the `user_version` that SQLite would read, from the bytes of the main file and its `-wal`,
/// because opening a database that a crash left makes SQLite change the folder.
/// Both formats are at <https://www.sqlite.org/fileformat2.html>.
pub(crate) fn read(folder: &Path) -> Result<u32, StoreError> {
    let newest = || match (in_main_file(folder)?, in_wal(folder)?) {
        (None, Some(_)) => Err(io::Error::other(
            "the main file is empty and the -wal beside it holds a database",
        )),
        (main, wal) => Ok(wal.or(main).unwrap_or(0)),
    };
    newest().map_err(|error| StoreError::Unreadable {
        path: database(folder),
        reason: error.to_string(),
    })
}

fn in_main_file(folder: &Path) -> io::Result<Option<u32>> {
    let mut header = Vec::new();
    if let Some(file) = open(&database(folder))? {
        file.take(HEADER).read_to_end(&mut header)?;
    }
    if header.is_empty() {
        return Ok(None);
    }
    if header.len() as u64 != HEADER || !header.starts_with(MAGIC) {
        return Err(io::Error::other(
            "the main file does not start with a whole SQLite header",
        ));
    }
    Ok(Some(number(&header, VERSION_AT)))
}

fn in_wal(folder: &Path) -> io::Result<Option<u32>> {
    let Some(file) = open(&beside(folder, "-wal"))? else {
        return Ok(None);
    };
    let mut wal = BufReader::with_capacity(BUFFER, file);
    let mut header = [0; WAL_HEADER];
    if !fill(&mut wal, &mut header)? {
        return Ok(None);
    }
    let word: fn([u8; 4]) -> u32 = match number(&header, 0) {
        LITTLE_ENDIAN_WAL => u32::from_le_bytes,
        BIG_ENDIAN_WAL => u32::from_be_bytes,
        _ => return Ok(None),
    };
    let mut sum = checksum(word, &header[..24], (0, 0));
    if pair(&header, 24) != sum {
        return Ok(None);
    }
    let page_size = number(&header, 8);
    if !(PAGE_SIZES.contains(&page_size) && page_size.is_power_of_two()) {
        return Ok(None);
    }
    if number(&header, 4) != WAL_FORMAT {
        return Err(io::Error::other("the -wal is in a later format"));
    }
    let salts = pair(&header, 16);
    let mut frame = vec![0; FRAME_HEADER + page_size as usize];
    let mut newest = None;
    let mut committed = None;
    while fill(&mut wal, &mut frame)? {
        let (header, page) = frame.split_at(FRAME_HEADER);
        sum = checksum(word, page, checksum(word, &header[..8], sum));
        if pair(header, 8) != salts || pair(header, 16) != sum {
            break;
        }
        if number(header, 0) == 1 {
            newest = Some(number(page, VERSION_AT));
        }
        if number(header, 4) != 0 {
            committed = newest;
        }
    }
    Ok(committed)
}

fn open(path: &Path) -> io::Result<Option<File>> {
    match File::open(path) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn fill(file: &mut impl Read, buffer: &mut [u8]) -> io::Result<bool> {
    match file.read_exact(buffer) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(error),
    }
}

fn number(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn pair(bytes: &[u8], at: usize) -> Pair {
    (number(bytes, at), number(bytes, at + 4))
}

fn checksum(word: fn([u8; 4]) -> u32, bytes: &[u8], start: Pair) -> Pair {
    let (words, _) = bytes.as_chunks::<4>();
    let (pairs, _) = words.as_chunks::<2>();
    pairs.iter().fold(start, |(first, second), pair| {
        let first = first.wrapping_add(word(pair[0])).wrapping_add(second);
        (
            first,
            second.wrapping_add(word(pair[1])).wrapping_add(first),
        )
    })
}
