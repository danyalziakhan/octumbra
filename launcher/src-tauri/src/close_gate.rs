//! Keeps the launcher open while files are being replaced.
use anyhow::{Result, ensure};

// Claim either shutdown or the file transaction under one lock. A separate
// "busy" flag checked only by CloseRequested would race a finishing download.
// The UI thread never waits while files are being replaced or restored.
#[derive(Default)]
struct CloseGate(std::sync::Mutex<bool>);

impl CloseGate {
    fn busy(&self) -> bool {
        matches!(self.0.try_lock(), Err(std::sync::TryLockError::WouldBlock))
    }

    fn begin_close(&self) -> bool {
        match self.0.try_lock() {
            Ok(mut closing) => {
                *closing = true;
                true
            }
            Err(std::sync::TryLockError::WouldBlock) => false,
            Err(std::sync::TryLockError::Poisoned(_)) => true,
        }
    }

    fn begin(&self) -> Result<std::sync::MutexGuard<'_, bool>> {
        let closing = self.0.try_lock().map_err(|_| anyhow::anyhow!("Another file change is in progress"))?;
        ensure!(!*closing, "Octumbra is closing");
        Ok(closing)
    }
}

static CLOSE_GATE: CloseGate = CloseGate(std::sync::Mutex::new(false));

pub(crate) fn begin_file_transaction() -> Result<std::sync::MutexGuard<'static, bool>> {
    CLOSE_GATE.begin()
}

pub fn busy() -> bool {
    CLOSE_GATE.busy()
}

pub fn begin_close() -> bool {
    CLOSE_GATE.begin_close()
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::bail;

    #[test]
    fn closing_prevents_a_late_file_change() {
        let gate = CloseGate::default();
        assert!(gate.begin_close());
        assert!(gate.begin().is_err());
    }

    #[test]
    fn non_latching_busy_check_leaves_file_changes_available_after_cancelled_close() {
        let gate = CloseGate::default();
        assert!(!gate.busy());
        // Simulates a close that JS vetoes after CloseRequested checked busy().
        // Later file changes must still succeed.
        let guard = gate.begin().unwrap();
        assert!(gate.busy());
        drop(guard);
        assert!(!gate.busy());
        assert!(gate.begin_close());
    }

    #[test]
    fn close_is_blocked_through_install_and_restore_but_released_on_error() {
        let gate = CloseGate::default();
        let failed = (|| -> Result<()> {
            let _guard = gate.begin()?;
            assert!(!gate.begin_close());
            assert!(gate.begin().is_err());
            assert!(!gate.begin_close());
            bail!("install failure")
        })();
        assert!(failed.is_err());
        assert!(gate.begin_close());
    }
}
