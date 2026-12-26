//! The single-instance plugin sends only argv and cwd. Use its synchronous
//! callback as a notification for a sender-resolved payload. Registration
//! serializes senders; a shared file lock makes the payload valid only until
//! that sender exits. Never reconstruct an executable from argv[0].
use std::{
    fs::{File, TryLockError},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

const REQUEST: &str = "forward-play.json";

#[derive(Serialize, Deserialize)]
pub(super) struct Identity {
    executable: PathBuf,
    root: PathBuf,
}

impl Identity {
    pub(super) fn current(launcher: &Path) -> Result<Self> {
        Self::resolve(&std::env::current_exe()?, launcher)
    }

    fn resolve(exe: &Path, launcher: &Path) -> Result<Self> {
        Ok(Self {
            executable: exe.canonicalize()?,
            root: launcher
                .parent()
                .context("Missing launcher folder")?
                .canonicalize()?,
        })
    }

    pub(super) fn publish(&self, dir: &Path) -> Result<super::Held> {
        let path = dir.join(REQUEST);
        crate::settings::atomic_write(&path, &serde_json::to_vec(self)?)?;
        let file = File::options().read(true).write(true).open(path)?;
        file.try_lock_shared()?;
        Ok(super::Held::new(file))
    }

    pub(super) fn accepts(&self, dir: &Path) -> bool {
        let Ok(file) = File::options()
            .read(true)
            .write(true)
            .open(dir.join(REQUEST))
        else {
            return false;
        };
        if !matches!(file.try_lock(), Err(TryLockError::WouldBlock)) {
            return false;
        }
        let Ok(sender) = serde_json::from_reader::<_, Identity>(file) else {
            return false;
        };
        sender.executable.is_absolute()
            && sender.root.is_absolute()
            && same_file::is_same_file(&self.root, sender.root).unwrap_or(false)
            && same_file::is_same_file(&self.executable, sender.executable).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_a_live_payload_for_both_the_executable_and_install_root_can_play() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("A");
        let b = dir.path().join("B");
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        let exe = a.join("launcher");
        let other = b.join("launcher");
        fs::write(&exe, []).unwrap();
        fs::hard_link(&exe, &other).unwrap();
        let owner = Identity::resolve(&exe, &exe).unwrap();
        assert!(!owner.accepts(dir.path()));
        let path = dir.path().join(REQUEST);
        fs::write(
            &path,
            serde_json::to_vec(&serde_json::json!({
                "executable": owner.executable,
            }))
            .unwrap(),
        )
        .unwrap();
        let incomplete = File::open(&path).unwrap();
        incomplete.try_lock_shared().unwrap();
        assert!(!owner.accepts(dir.path()));
        drop(incomplete);
        let payload = owner.publish(dir.path()).unwrap();
        assert!(owner.accepts(dir.path()));
        drop(payload);
        assert!(!owner.accepts(dir.path()));
        let different_root = Identity::resolve(&other, &other)
            .unwrap()
            .publish(dir.path())
            .unwrap();
        assert!(!owner.accepts(dir.path()));
        drop(different_root);
        let renamed = a.join("other");
        fs::write(&renamed, []).unwrap();
        let _different_binary = Identity::resolve(&renamed, &renamed)
            .unwrap()
            .publish(dir.path())
            .unwrap();
        assert!(!owner.accepts(dir.path()));
    }

}
