//! Only a newly elected launcher waits for a previous session to release
//! its handle. Probes, IPC forwarding and ordinary Play stay immediate.
use super::InstallBusy;
use anyhow::Result;
use std::time::Duration;

pub(super) fn wait_for_session(
    mut acquire: impl FnMut() -> Result<()>,
    elapsed: impl Fn() -> Duration,
    mut sleep: impl FnMut(Duration),
) -> Result<()> {
    loop {
        match acquire() {
            Err(error) if error.is::<InstallBusy>() => {
                let left = Duration::from_secs(2).saturating_sub(elapsed());
                if left.is_zero() {
                    return Err(error);
                }
                sleep(left.min(Duration::from_millis(50)));
            }
            result => return result,
        }
    }
}

// The startup error goes straight to a native dialog, before the webview loads.
pub(super) const BUSY: &str = "The Octumbra session is already in use. Close the game and any other launcher windows, then try again. If they are already closed, restart your PC.";

#[test]
fn session_wait_only_retries_contention_and_stops_at_two_seconds() {
    use std::cell::Cell;
    let time = Cell::new(Duration::ZERO);
    let sleep = |delay| time.set(time.get() + delay);
    let busy = || Err(InstallBusy("busy".into()).into());
    wait_for_session(
        || if time.get().is_zero() { busy() } else { Ok(()) },
        || time.get(),
        sleep,
    ).unwrap();
    assert_eq!(time.get(), Duration::from_millis(50));
    time.set(Duration::ZERO);
    assert!(wait_for_session(busy, || time.get(), sleep).unwrap_err().is::<InstallBusy>());
    assert_eq!(time.get(), Duration::from_secs(2));
    assert!(wait_for_session(|| anyhow::bail!("permission"), || Duration::ZERO, |_| panic!()).is_err());
}
