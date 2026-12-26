//! Opt-in `LARP_SUBMIT_PRIORITY=1`: the thread that holds the submission lock
//! runs at `THREAD_PRIORITY_HIGHEST` until it lets go. The title's threads are
//! capped at `THREAD_PRIORITY_ABOVE_NORMAL` on 12 or fewer frame processors,
//! the level the recording and translating threads run at.
//!
//! One level is not enough by itself: Windows lifts a thread that wakes from
//! a wait by one or more, back to the same level or above. So the title's
//! threads give up that lift with this option (`larp-hle`, `placement`).

use std::sync::OnceLock;

use windows::Win32::System::Threading::{
    GetCurrentThread, GetThreadPriority, SetThreadPriority, THREAD_PRIORITY, THREAD_PRIORITY_HIGHEST,
};

pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("LARP_SUBMIT_PRIORITY").is_ok_and(|v| v.trim() == "1");
        if on {
            tracing::info!("submissions run at the highest normal thread priority (LARP_SUBMIT_PRIORITY=1)");
        }
        on
    })
}

/// The priority to go back to. Not `Send`: it is the raised thread's own.
pub(super) struct Raised {
    before: Option<i32>,
    _thread: std::marker::PhantomData<*const ()>,
}

impl Raised {
    pub(super) fn begin() -> Self {
        Self::when(enabled())
    }

    fn when(on: bool) -> Self {
        let before = on.then(priority).filter(|&before| before < THREAD_PRIORITY_HIGHEST.0 && set(THREAD_PRIORITY_HIGHEST.0));
        Self { before, _thread: std::marker::PhantomData }
    }
}

impl Drop for Raised {
    fn drop(&mut self) {
        // A change made meanwhile by someone else stays.
        if let Some(before) = self.before
            && priority() == THREAD_PRIORITY_HIGHEST.0
        {
            set(before);
        }
    }
}

/// `i32::MAX` on failure, which is never below the raised level.
fn priority() -> i32 {
    // SAFETY: a query on the calling thread.
    unsafe { GetThreadPriority(GetCurrentThread()) }
}

fn set(level: i32) -> bool {
    // SAFETY: the calling thread's own priority.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY(level)) }.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_submission_gives_back_the_priority_it_found() {
        assert!(set(1));
        let outer = Raised::when(true);
        assert_eq!(priority(), 2);
        drop(Raised::when(true));
        assert_eq!(priority(), 2);
        drop(outer);
        assert_eq!(priority(), 1);
        drop(Raised::when(false));
        assert_eq!(priority(), 1);
        set(0);
    }

    #[test]
    fn a_priority_changed_during_the_submission_stays() {
        let raised = Raised::when(true);
        assert!(set(-1));
        drop(raised);
        assert_eq!(priority(), -1);
        set(0);
    }

    #[test]
    fn a_time_critical_thread_is_left_alone() {
        assert!(set(15));
        drop(Raised::when(true));
        assert_eq!(priority(), 15);
        set(0);
    }
}
