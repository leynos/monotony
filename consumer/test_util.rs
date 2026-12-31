//! Fresh-consumer canary for `test-util`: drive a clock by hand.

use std::time::{Duration, Instant};

use monotony::{MonotonicClockExt, test_util::ManualMonotonicClock};

fn main() {
    let started_at = Instant::now();
    let clock = ManualMonotonicClock::new(started_at);
    clock.advance(Duration::from_secs(2));
    assert_eq!(clock.elapsed_since(started_at), Duration::from_secs(2));
}
