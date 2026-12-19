//! Responsibilities: tell when this computer last woke from sleep or started, whichever is
//! later, so a schedule check can tell a scheduler that stopped from one that has not caught up
//! after a night asleep (`vault_core::overdue_issue`).
//! Not responsible for: deciding what counts as caught up, or watching for sleep and wake.
//! Failure modes: a computer that never slept since it started has a wake time of zero,
//! which must not be taken for a wake a moment ago; the time cannot be read.

use chrono::{DateTime, Utc};

/// When this computer last woke or started, whichever is later; `None` when it can't be read.
pub fn awake_since() -> Option<DateTime<Utc>> {
    use windows_sys::Win32::System::{
        Power::{CallNtPowerInformation, LastWakeTime},
        WindowsProgramming::QueryInterruptTime,
    };
    // Interrupt time counts 100 ns ticks since the computer started, asleep or not.
    let mut now_ticks = 0_u64;
    // SAFETY: `now_ticks` is a writable u64.
    unsafe { QueryInterruptTime(&mut now_ticks) };
    // The interrupt time at the last wake; zero if it has not slept since it started.
    let mut wake_ticks = 0_u64;
    // SAFETY: the output buffer is a writable u64 of the size given, as `LastWakeTime` returns.
    let status = unsafe {
        CallNtPowerInformation(
            LastWakeTime,
            std::ptr::null(),
            0,
            (&raw mut wake_ticks).cast(),
            std::mem::size_of::<u64>() as u32,
        )
    };
    if status != 0 || wake_ticks > now_ticks {
        return None;
    }
    let awake_for = i64::try_from((now_ticks - wake_ticks) / 10).ok()?;
    Some(Utc::now() - chrono::Duration::microseconds(awake_for))
}
