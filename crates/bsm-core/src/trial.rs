//! A faster clock for the tests of the real programs, which would wait for
//! minutes otherwise.

use std::time::Duration;

/// `BSM_HURRY=10` makes this time ten times shorter. Only in debug builds: a
/// released program takes its time, whatever is set.
pub(crate) fn time(real: Duration) -> Duration {
    if !cfg!(debug_assertions) {
        return real;
    }
    let times = std::env::var("BSM_HURRY").ok().and_then(|times| times.parse().ok());
    real / times.filter(|times| *times > 0).unwrap_or(1)
}
