// SPDX-License-Identifier: GPL-3.0

//! The use of the CPU: `dataProviders/cpu.js` of RunCat for GNOME Shell, in Rust.
//!
//! The extension reads the counters with libgtop when it is installed and falls back to `/proc/stat`; both give
//! user + sys + nice as the active time and that plus idle as the total, so only the `/proc/stat` way is kept here
//! (it needs no library).

use std::io;

/// A utilization is at most this (and the least number of ticks a sample is divided by, so that two equal
/// samples give 0 and not NaN).
pub const MAX_CPU_UTILIZATION: f64 = 1.0;

/// The counters of the first line of `/proc/stat`, in clock ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuStats {
    pub active: u64,
    pub total: u64,
}

/// `getCpuStatsFallback` and `parseCpuLine`: the line that starts with `cpu` and has nothing after it (the
/// sum over the CPUs). `user + nice + sys` is the active time, with `idle` it is the total; iowait, irq and the
/// rest are not counted, as in the extension.
#[must_use]
pub fn parse_proc_stat(contents: &str) -> Option<CpuStats> {
    let line = contents
        .lines()
        .filter(|line| line.starts_with("cpu"))
        .find(|line| line.split_whitespace().next() == Some("cpu"))?;
    let mut values = line.split_whitespace().skip(1).map(str::parse::<u64>);
    let (user, nice, sys, idle) = (
        values.next()?.ok()?,
        values.next()?.ok()?,
        values.next()?.ok()?,
        values.next()?.ok()?,
    );
    Some(CpuStats {
        active: user + sys + nice,
        total: user + nice + sys + idle,
    })
}

/// The utilization in [0, 1] between two samples; 0 when the counters did not move (or went backwards).
#[must_use]
pub fn utilization(previous: CpuStats, current: CpuStats) -> f64 {
    let active = ticks(current.active.wrapping_sub(previous.active));
    let total = ticks(current.total.wrapping_sub(previous.total));
    let utilization = active / total.max(MAX_CPU_UTILIZATION);
    if utilization.is_finite() {
        utilization
    } else {
        0.0
    }
}

/// A difference of two counters as a float. Between two samples a few seconds apart it is a few thousand ticks at
/// the most; a difference beyond `u32` is taken as `u32::MAX`.
fn ticks(difference: u64) -> f64 {
    f64::from(u32::try_from(difference).unwrap_or(u32::MAX))
}

/// Reads `/proc/stat`.
///
/// # Errors
///
/// When the file cannot be read, or has no line for the sum of the CPUs.
pub fn read_stats() -> io::Result<CpuStats> {
    let contents = std::fs::read_to_string("/proc/stat")?;
    parse_proc_stat(&contents)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no cpu line in /proc/stat"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROC_STAT: &str = "cpu  4705 150 1120 16250 520 30 45 0 0 0\n\
                             cpu0 1200 40 300 4000 100 10 12 0 0 0\n\
                             cpu1 1100 35 280 4100 130 5 11 0 0 0\n\
                             intr 123456 1 2 3\n";

    #[test]
    fn the_sum_line_is_used_and_user_nice_sys_are_active() {
        let stats = parse_proc_stat(PROC_STAT).unwrap();
        assert_eq!(stats.active, 4705 + 1120 + 150);
        assert_eq!(stats.total, 4705 + 150 + 1120 + 16250);
    }

    #[test]
    fn a_line_of_one_cpu_is_not_the_sum() {
        assert_eq!(parse_proc_stat("cpu0 1 2 3 4\n"), None);
        assert_eq!(parse_proc_stat(""), None);
    }

    #[test]
    fn a_line_with_too_few_or_bad_numbers_is_not_read() {
        assert_eq!(parse_proc_stat("cpu 1 2 3\n"), None);
        assert_eq!(parse_proc_stat("cpu 1 x 3 4\n"), None);
    }

    #[test]
    fn the_utilization_is_the_share_of_the_active_ticks() {
        let a = CpuStats {
            active: 100,
            total: 1000,
        };
        let b = CpuStats {
            active: 150,
            total: 1100,
        };
        assert_eq!(utilization(a, b), 0.5);
    }

    #[test]
    fn counters_that_did_not_move_give_zero() {
        let a = CpuStats {
            active: 100,
            total: 1000,
        };
        assert_eq!(utilization(a, a), 0.0);
    }

    #[test]
    fn this_machine_has_a_readable_proc_stat() {
        if std::path::Path::new("/proc/stat").exists() {
            let stats = read_stats().unwrap();
            assert!(stats.total >= stats.active);
        }
    }
}
