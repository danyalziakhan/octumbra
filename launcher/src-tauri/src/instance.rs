//! The plugin forwards through a Windows message. A file lock
//! also enforces ownership when the session bus is absent. No settings migrate
//! until both the owner and the forwarding endpoint are established.
use std::{
    fs::{self, File, TryLockError},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

use anyhow::{Result, bail, ensure};
use tauri::{AppHandle, Manager, async_runtime};

use crate::quick_play;

const TIMEOUT: Duration = Duration::from_secs(30);

// Release an acquired lock explicitly on normal completion. A process crash
// still relies on the kernel closing the last handle.
#[derive(Debug)]
pub(crate) struct Held {
    file: File,
    unlock_on_drop: bool,
}

impl Held {
    fn new(file: File) -> Self {
        Self { file, unlock_on_drop: true }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if self.unlock_on_drop {
            let _ = self.file.unlock();
        }
    }
}

struct Owner {
    _lock: Held,
    dir: PathBuf,
}

mod forward;
mod lease;
mod startup;
pub use lease::{InstallBusy, Installation, lock_install, lock_install_pair};

pub fn lock_runner(app: &AppHandle, root: &Path, launcher: &Path) -> Result<Installation> {
    lock_after_probe(root, launcher)?.for_runner(&app.state::<Owner>().dir)
}

/// The launcher's own driver checks that hold an installation now.
static PROBES: AtomicUsize = AtomicUsize::new(0);

// A driver check of this launcher ends soon. Only a game or an installation is worth a message.
fn lock_after_probe(root: &Path, launcher: &Path) -> Result<Installation> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let probing = PROBES.load(Ordering::Acquire) > 0;
        match lock_install_pair(root, launcher) {
            Err(error) if probing && error.is::<InstallBusy>() && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(50));
            }
            result => return result,
        }
    }
}

// A background driver check is optional. It must never queue behind a game
// or run the executable while another user is replacing it.
#[cfg(any(windows, test))]
pub fn probe<T>(root: &Path, check: impl FnOnce() -> T) -> Result<T> {
    struct Probe;
    impl Drop for Probe {
        fn drop(&mut self) {
            PROBES.fetch_sub(1, Ordering::Release);
        }
    }
    PROBES.fetch_add(1, Ordering::AcqRel);
    // Dropped last, after the lock is free.
    let _probe = Probe;
    let _guard = lock_install(root)?;
    Ok(check())
}

pub fn lock_setup(id: &str, root: &Path, config: &crate::Config) -> Result<Option<Installation>> {
    if !matches!(id, "nvprofile" | "gpupref" | "shaders" | "dxr") {
        return Ok(None);
    }
    // The executable can be missing for a moment. In that case the
    // ordinary runtime lookup falls back to the settings folder.
    let exe = &config.paths.larp_exe;
    let selected = exe
        .parent()
        .filter(|p| p.is_absolute() && p.join(lease::LOCK).is_file())
        .unwrap_or(root);
    let shaders = &config.paths.shader_replace;
    // An explicit override may point at another installation's bundled pack.
    let target = shaders.parent().filter(|p| {
        id == "shaders"
            && p.is_absolute()
            && p.is_dir()
            && shaders
                .file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("shader-replace"))
    });
    lease::lock_roots(selected, target.unwrap_or(root)).map(Some)
}

fn lock_file(path: &Path) -> Result<File> {
    Ok(File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?)
}

fn wait_for(lock: &File) -> Result<()> {
    let start = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(()),
            Err(TryLockError::WouldBlock) if start.elapsed() < TIMEOUT => {
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(TryLockError::WouldBlock) => {
                bail!("Octumbra did not finish starting. Try again.")
            }
            Err(TryLockError::Error(error)) => return Err(error.into()),
        }
    }
}

fn register(dir: &Path, plugin: impl FnOnce(bool) -> Result<()>) -> Result<Owner> {
    fs::create_dir_all(dir)?;
    // Serialize registration, including simultaneous first launches.
    let gate = lock_file(&dir.join("registration.lock"))?;
    wait_for(&gate)?;
    let lock = lock_file(&dir.join("owner.lock"))?;
    let owner = match lock.try_lock() {
        Ok(()) => true,
        Err(TryLockError::WouldBlock) => false,
        Err(TryLockError::Error(error)) => return Err(error.into()),
    };
    // An orphaned child can still own this user's session after the launcher
    // has crashed. Check only on election so a live owner can still receive IPC.
    if owner {
        let start = Instant::now();
        startup::wait_for_session(
            || lease::user_session(dir).map(drop),
            || start.elapsed(),
            std::thread::sleep,
        )?;
    }
    // A secondary exits inside the plugin after forwarding. If transport is
    // unavailable it can return instead, but may never become a second owner.
    plugin(owner)?;
    ensure!(
        owner,
        "Octumbra is already running. Open its existing window to continue."
    );
    Ok(Owner {
        _lock: Held::new(lock),
        dir: dir.to_owned(),
    })
}

pub fn enter(app: &AppHandle) -> Result<()> {
    // One per-user owner even if two portable launchers point at the same
    // data. Only coordination files live here, never portable settings.
    let dir = app.path().app_local_data_dir()?.join("instance");
    let arg = std::env::args_os().nth(1);
    let identity = forward::Identity::current(&crate::platform::instance::launcher_path(app)?)?;
    let owner = register(&dir, |primary| {
        // Keep the sender's payload live until the plugin finishes forwarding.
        let _payload = if !primary && arg.as_deref() == Some(quick_play::ARG.as_ref()) {
            Some(identity.publish(&dir)?)
        } else {
            None
        };
        let ipc = dir.clone();
        app.plugin(tauri_plugin_single_instance::init(
            move |app, args, _cwd| {
                let app = app.clone();
                let play = args.get(1).is_some_and(|a| a == quick_play::ARG);
                // Capture the request synchronously, before the sender exits.
                let same = !play || identity.accepts(&ipc);
                async_runtime::spawn_blocking(move || quick_play::forward(&app, play, same));
            },
        ))?;
        Ok(())
    }).map_err(|error| {
        if error.is::<InstallBusy>() {
            anyhow::anyhow!(startup::BUSY)
        } else {
            error
        }
    })?;
    app.manage(owner);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process;
    use std::sync::{Arc, Barrier};

    #[test]
    fn a_start_waits_for_the_launchers_own_driver_check() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let checking = Barrier::new(2);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                probe(root, || {
                    checking.wait();
                    std::thread::sleep(Duration::from_millis(300));
                })
                .unwrap();
            });
            checking.wait();
            assert!(lock_install(root).is_err());
            lock_after_probe(root, &root.join("octumbra-launcher.exe")).unwrap();
        });
        // Without a check a held installation is refused, as before.
        let _game = lock_install(root).unwrap();
        assert!(lock_after_probe(root, &root.join("octumbra-launcher.exe")).is_err());
    }

    #[test]
    fn automatic_probe_skips_busy_install_and_holds_lock_for_the_whole_command() {
        let install = tempfile::tempdir().unwrap();
        let root = install.path();
        let replacing = lock_install(root).unwrap();
        assert!(probe(root, || panic!("ran probe during replacement"))
            .unwrap_err().is::<InstallBusy>());
        drop(replacing);
        assert_eq!(
            probe(root, || {
                assert!(lock_install(root).is_err());
                2
            }).unwrap(),
            2
        );
        assert!(lock_install(root).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn explicit_fixes_refuse_replacement_even_with_a_missing_runner_or_external_pack() {
        let install = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let root = install.path();
        let mut config = crate::Config::default();
        // The executable is missing while it is being replaced. A missing
        // fixture also makes it impossible for this test to invoke elevation.
        config.paths.larp_exe = root.join("octumbra.exe");
        let pack = other.path().join("shader-replace");
        fs::create_dir(&pack).unwrap();
        let marker = pack.join(".shader-pack-version");
        fs::write(&marker, b"keep").unwrap();
        config.paths.shader_replace = pack;
        let replacing = lock_install(root).unwrap();
        for id in ["nvprofile", "gpupref", "shaders"] {
            let error = crate::pcsetup::apply(id, &config, other.path()).unwrap_err();
            assert!(error.to_string().contains("already in use"), "{error:#}");
        }
        assert_eq!(fs::read(&marker).unwrap(), b"keep");
        drop(replacing);
        let other_replacement = lock_install(other.path()).unwrap();
        let error = crate::pcsetup::apply("shaders", &config, root).unwrap_err();
        assert!(error.to_string().contains("already in use"), "{error:#}");
        assert_eq!(fs::read(&marker).unwrap(), b"keep");
        drop(other_replacement);
        crate::pcsetup::apply("shaders", &config, root).unwrap();
        assert!(!marker.exists());
    }

    #[test]
    fn orphaned_session_prevents_election_but_a_live_launcher_can_still_be_contacted() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let primary = register(root, |owner| {
            assert!(owner);
            Ok(())
        })
        .unwrap();
        let game = lease::user_session(root).unwrap();
        let mut forwarded = false;
        assert!(
            register(root, |owner| {
                assert!(!owner);
                forwarded = true;
                Ok(())
            })
            .is_err()
        );
        assert!(forwarded);
        drop(primary);
        let result = register(root, |_| panic!("re-elected before child exit"));
        assert!(result.err().unwrap().to_string().contains("already in use"));
        drop(game);
        assert!(
            register(root, |owner| {
                assert!(owner);
                Ok(())
            })
            .is_ok()
        );
    }

    #[test]
    fn shared_installation_is_exclusive_across_distinct_user_directories() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let _owner_a = register(a.path(), |_| Ok(())).unwrap();
        let _owner_b = register(b.path(), |_| Ok(())).unwrap();
        let install = tempfile::tempdir().unwrap();
        let exe = install.path().join("launcher.exe");
        let playing = lock_install_pair(install.path(), &exe).unwrap();
        assert!(lock_install(install.path()).is_err());
        assert!(lock_install_pair(b.path(), &exe).is_err());
        assert!(lock_install(b.path()).is_ok());
        drop(playing);
        assert!(lock_install_pair(install.path(), &exe).is_ok());
        assert!(lock_install(&install.path().join("missing")).is_err());
    }

    #[test]
    fn a_second_process_with_its_own_owner_cannot_enter_a_shared_read_only_install() {
        const SHARED: &str = "OCTUMBRA_TEST_SHARED_INSTALL";
        let user = tempfile::tempdir().unwrap();
        let _owner = register(user.path(), |_| Ok(())).unwrap();
        if let Some(path) = std::env::var_os(SHARED) {
            let error = lock_install(Path::new(&path)).unwrap_err();
            assert!(error.to_string().contains("already in use"));
            return;
        }
        let install = tempfile::tempdir().unwrap();
        let path = install.path().join(".octumbra-install.lock");
        fs::write(&path, []).unwrap();
        let initial = path.metadata().unwrap().permissions();
        let mut permissions = initial.clone();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions).unwrap();
        let playing = lock_install(install.path()).unwrap();
        let child = process::command(std::env::current_exe().unwrap())
            .args(["--exact", "instance::tests::a_second_process_with_its_own_owner_cannot_enter_a_shared_read_only_install"])
            .env(SHARED, install.path())
            .output().unwrap();
        drop(playing);
        fs::set_permissions(&path, initial).unwrap();
        assert!(child.status.success(), "{child:?}");
        assert!(lock_install(install.path()).is_ok());
    }

    #[test]
    fn simultaneous_invocations_elect_one_owner_even_without_a_bus() {
        let dir = tempfile::tempdir().unwrap();
        let barrier = Arc::new(Barrier::new(6));
        let owners = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..6)
                .map(|_| {
                    let barrier = barrier.clone();
                    let path = dir.path();
                    scope.spawn(move || {
                        barrier.wait();
                        register(path, |_| Ok(()))
                    })
                })
                .collect();
            workers
                .into_iter()
                .filter_map(|worker| worker.join().unwrap().ok())
                .collect::<Vec<_>>()
        });
        assert_eq!(owners.len(), 1);
        drop(owners);
        assert!(register(dir.path(), |_| Ok(())).is_ok());
    }

    #[test]
    fn separate_processes_cannot_claim_the_running_owner() {
        // Exercise actual OS process locks without a webview, D-Bus or the
        // live launcher. The no-op plugin simulates failed IPC delivery.
        const CHILD_DIR: &str = "OCTUMBRA_TEST_INSTANCE_DIRECTORY";
        if let Some(path) = std::env::var_os(CHILD_DIR) {
            let mut forwarded = false;
            let result = register(Path::new(&path), |_| {
                forwarded = true;
                Ok(())
            });
            assert!(forwarded && result.is_err());
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let _owner = register(dir.path(), |_| Ok(())).unwrap();
        let mut workers: Vec<_> = (0..3)
            .map(|_| {
                process::command(std::env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "instance::tests::separate_processes_cannot_claim_the_running_owner",
                    ])
                    .env(CHILD_DIR, dir.path())
                    .stdout(std::process::Stdio::null())
                    .spawn()
                    .unwrap()
            })
            .collect();
        for worker in &mut workers {
            assert!(worker.wait().unwrap().success());
        }
    }
}
