use anyhow::{Context, Result};
use fd_lock::RwLock;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

/// An exclusive switch lock backed by fd-lock.
/// Released automatically when dropped (RAII).
pub struct SwitchLock {
    /// Keep the guard alive for the duration of the lock.
    _guard: fd_lock::RwLockWriteGuard<'static, fs::File>,
    /// Keep the RwLock alive (pinned on the heap so guard lifetime is valid).
    _lock: Box<RwLock<fs::File>>,
}

impl SwitchLock {
    /// Acquire the exclusive switch lock.
    /// Blocks if another process holds it.
    pub fn acquire(backup_dir: &Path) -> Result<Self> {
        let path = lock_path(backup_dir);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&path)
            .with_context(|| format!("Failed to open lock file {}", path.display()))?;

        // Box the RwLock so it has a stable address we can take a reference to.
        let mut lock = Box::new(RwLock::new(file));

        // SAFETY: the guard borrows from `lock`, and both live inside `SwitchLock`.
        // We never move `lock` after this point (it stays in the Box).
        let guard = {
            let lock_ref: &mut RwLock<fs::File> =
                unsafe { &mut *(lock.as_mut() as *mut RwLock<fs::File>) };
            lock_ref
                .write()
                .with_context(|| format!("Failed to acquire lock on {}", path.display()))?
        };

        // Extend the lifetime so the guard can live alongside the box.
        // SAFETY: `guard` borrows `*lock`, which is owned by `SwitchLock` and
        // never moved or dropped before `guard`.
        let guard: fd_lock::RwLockWriteGuard<'static, fs::File> =
            unsafe { std::mem::transmute(guard) };

        Ok(Self {
            _guard: guard,
            _lock: lock,
        })
    }
}

pub fn lock_path(backup_dir: &Path) -> PathBuf {
    backup_dir.join(".switch.lock")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn acquire_and_release() {
        let dir = TempDir::new().unwrap();
        let lock = SwitchLock::acquire(dir.path()).unwrap();
        drop(lock);
        // Should be able to acquire again after release
        let _lock2 = SwitchLock::acquire(dir.path()).unwrap();
    }
}
