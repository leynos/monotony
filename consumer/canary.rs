//! Fresh-consumer canary: measure elapsed time through the clock trait.

use monotony::{MonotonicClock, MonotonicClockExt, StdMonotonicClock};

fn main() {
    let clock = StdMonotonicClock;
    let started_at = clock.now();
    let first = clock.elapsed_since(started_at);
    assert!(clock.elapsed_since(started_at) >= first);
}
