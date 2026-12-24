//! The Kani proofs of the P properties in `coding-agent/docs/verify.md` section 4.
//! Run them with `cargo kani -p findsyoujobs-verify`.

#[cfg(kani)]
mod p11_autonomy;

#[cfg(kani)]
mod p20_links;
