//! Fresh-consumer canary: measure elapsed time through the clock trait.
//!
//! It covers the default feature set and the build without default features: the
//! production clock and the extension trait's elapsed time.
//!
//! The `fresh-consumer` check builds this program in a new workspace, against the
//! packaged crate, at the declared `rust-version` and with freshly resolved
//! dependencies, so it may use only the public API. It needs no network,
//! credential or fixture, and fails by not compiling or by a failed assertion.
//!
//! A canary is a small program that uses the library as a new dependant would.
//! This one is declared in `[package.metadata.df12.consumer]` in `Cargo.toml` and
//! run by `.github/workflows/fresh-consumer.yml`; see "Consumer check" in
//! `docs/developers-guide.md`.

use monotony::{MonotonicClock, MonotonicClockExt, StdMonotonicClock};

fn main() {
    let clock = StdMonotonicClock;
    let started_at = clock.now();
    let first = clock.elapsed_since(started_at);
    assert!(
        clock.elapsed_since(started_at) >= first,
        "elapsed time must not decrease between two observations"
    );
}
