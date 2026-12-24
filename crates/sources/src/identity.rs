use blake2::Blake2b;
use blake2::digest::consts::U8;
use sha2::{Digest, Sha256};

use crate::words::words;

const RUN: usize = 3;
const MOST_DIFFERENT_BITS: u32 = 6;

/// What 2 postings must share to be the same job on 2 sites.
#[derive(Clone, Copy, Debug)]
pub struct JobKey<'a> {
    pub company: &'a str,
    pub title: &'a str,
    pub fingerprint: Option<i64>,
}

/// The key of a posting that has no link: the SHA-256 of its words.
pub fn content_hash(text: &str) -> Option<String> {
    let text = words(text, &[]).join(" ");
    let digest = Sha256::digest(&text);
    (!text.is_empty()).then(|| digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// A 64-bit SimHash of the text's 3-word runs. 2 near-identical texts agree on most bits.
pub fn fingerprint(text: &str) -> Option<i64> {
    let words = words(text, &[]);
    let runs: Vec<u64> = words.windows(RUN).map(|run| hash(&run.join(" "))).collect();
    let majority =
        |bit: &u32| runs.iter().filter(|run| *run >> bit & 1 == 1).count() * 2 > runs.len();
    let bits: u64 = (0..u64::BITS).filter(majority).map(|bit| 1 << bit).sum();
    (!runs.is_empty()).then_some(bits.cast_signed())
}

fn hash(run: &str) -> u64 {
    u64::from_be_bytes(Blake2b::<U8>::digest(run).into())
}

/// True for the same company, the same title and texts that agree on 90% of their fingerprint.
///
/// Similar text alone is not enough: 2 jobs of 1 employer share most of their words.
pub fn is_duplicate(first: &JobKey, second: &JobKey) -> bool {
    let (Some(one), Some(other)) = (first.fingerprint, second.fingerprint) else {
        return false;
    };
    let company = words(first.company, &[]);
    (one ^ other).count_ones() <= MOST_DIFFERENT_BITS
        && !company.is_empty()
        && company == words(second.company, &[])
        && words(first.title, &[]) == words(second.title, &[])
}
