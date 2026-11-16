use crate::Failure;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Atomic visibility of a complete local record with file and parent-directory synchronization.
pub trait Publish {
    /// Publish complete bytes by replacing the destination directory entry after a successful write.
    fn publish(&self) -> Result<(), Failure>;
}

/// A local record and the complete bytes that should become visible together.
pub struct LocalRecord<'a> {
    path: &'a Path,
    bytes: &'a [u8],
}
impl<'a> LocalRecord<'a> {
    /// Bind the destination and bytes without acquiring filesystem resources.
    pub fn new(path: &'a Path, bytes: &'a [u8]) -> Self {
        Self { path, bytes }
    }
}
impl Publish for LocalRecord<'_> {
    fn publish(&self) -> Result<(), Failure> {
        let directory = self
            .path
            .parent()
            .ok_or("record destination needs a parent directory")?;
        let pending_path = directory.join(format!("{}.pending", uuid::Uuid::new_v4()));
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&pending_path)?;
        let pending = PendingRecord::new(pending_path);
        file.write_all(self.bytes)?;
        file.flush()?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&pending.path, self.path)?;
        std::fs::File::open(directory)?.sync_all()?;
        Ok(())
    }
}
struct PendingRecord {
    path: PathBuf,
}
impl PendingRecord {
    fn new(path: PathBuf) -> Self {
        Self { path }
    }
}
impl Drop for PendingRecord {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
