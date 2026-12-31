//! Fresh-consumer canary for `test-util`: drive a clock by hand.
//!
//! It covers the `test-util` feature set: a manual clock is advanced and the
//! elapsed time must be exactly what was added.
//!
//! The `fresh-consumer` check builds this program in a new workspace, against the
//! packaged crate, at the declared `rust-version` and with freshly resolved
//! dependencies, so it may use only the public API. It needs no network,
//! credential or fixture, and fails by not compiling or by a failed assertion.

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
