//! Fresh-consumer canary for `test-util`: drive a clock by hand.
//!
//! It covers the `test-util` feature set: a manual clock is advanced and the
//! elapsed time must be exactly what was added.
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

use std::time::{Duration, Instant};

use monotony::{MonotonicClockExt, test_util::ManualMonotonicClock};

fn main() {
    let started_at = Instant::now();
    let clock = ManualMonotonicClock::new(started_at);
    clock.advance(Duration::from_secs(2));
    assert_eq!(
        clock.elapsed_since(started_at),
        Duration::from_secs(2),
        "advancing the manual clock by two seconds must read as exactly two seconds"
    );
}
