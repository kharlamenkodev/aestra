//! The companion-specific runtime lease and its boot association.
//!
//! One companion per runtime presents the shared server's boot. The lease is
//! a locked file whose content records the boot identity it presents, kept
//! distinct from the server's `startup.lock` and `service.lock`. A redundant
//! launch for the boot already presented exits without a second icon; a
//! replacement boot waits for the stopped companion within a bounded handoff.
//! The lock file is never unlinked: existence alone is not ownership, the
//! held lock is.

use sls_server::Failure;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The bounded wait for a replaced boot's companion to release the lease.
const HANDOFF: Duration = Duration::from_secs(10);
/// The pause between acquisition attempts during a handoff.
const ATTEMPT_PAUSE: Duration = Duration::from_millis(50);
/// The bound on re-reading a held lease whose content is not yet written.
const RECORD_WAIT: Duration = Duration::from_millis(500);
/// The pause between content re-reads while awaiting the owner's write.
const RECORD_PAUSE: Duration = Duration::from_millis(10);

/// The outcome of claiming the companion lease for one expected boot.
pub enum Activation {
    /// This companion owns the desktop presence until the lease is released.
    Owned(Lease),
    /// Another companion already presents this boot; exit without an icon.
    Redundant,
}

/// The held companion lease, released deterministically when dropped.
pub struct Lease {
    file: File,
}

impl Drop for Lease {
    fn drop(&mut self) {
        // Deliberate: a failed advisory unlock cannot be acted on during
        // drop; the lock file is never unlinked, so existence stays honest.
        let _ = self.file.unlock();
    }
}

/// The companion lease of one runtime, bound to the expected boot identity.
pub struct CompanionLease<'a> {
    runtime: &'a Path,
    expected: Uuid,
}

impl<'a> CompanionLease<'a> {
    /// Bind the runtime location and expected boot identity without locking.
    pub fn new(runtime: &'a Path, expected: Uuid) -> Self {
        Self { runtime, expected }
    }

    /// Acquire the lease before any desktop resource is activated.
    pub fn acquire(&self) -> Result<Activation, Failure> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.runtime.join("tray.lock"))?;
        match file.try_lock() {
            Ok(()) => self.owned(file),
            Err(TryLockError::Error(cause)) => Err(cause.into()),
            Err(TryLockError::WouldBlock) => {
                // A same-boot duplicate may read the file after the owner's
                // `try_lock` but before `owned` writes the UUID: re-read the
                // held lease within a short bound before deciding a handoff.
                match self.recorded_within(&file)? {
                    Some(recorded) if recorded == self.expected => Ok(Activation::Redundant),
                    _ => self.handoff(file),
                }
            }
        }
    }

    /// Record the presented boot in the held lease and keep it owned.
    fn owned(&self, file: File) -> Result<Activation, Failure> {
        let mut channel = &file;
        channel.seek(SeekFrom::Start(0))?;
        channel.set_len(0)?;
        channel.write_all(self.expected.to_string().as_bytes())?;
        Ok(Activation::Owned(Lease { file }))
    }

    /// The boot identity the current holder recorded, when readable.
    fn recorded(&self, file: &File) -> Option<Uuid> {
        let mut channel = file;
        let mut text = String::new();
        channel.seek(SeekFrom::Start(0)).ok()?;
        channel.read_to_string(&mut text).ok()?;
        Uuid::parse_str(text.trim()).ok()
    }

    /// The recorded boot identity of a held lease, re-read within a short
    /// bound: the owner's content write follows its `try_lock`, so a
    /// same-boot duplicate racing that window must wait for the record (or
    /// the bound) instead of falling into a replacement handoff.
    fn recorded_within(&self, file: &File) -> Result<Option<Uuid>, Failure> {
        let deadline = Instant::now() + RECORD_WAIT;
        loop {
            if let Some(recorded) = self.recorded(file) {
                return Ok(Some(recorded));
            }
            if Instant::now() >= deadline {
                return Ok(None);
            }
            std::thread::sleep(RECORD_PAUSE);
        }
    }

    /// Await the replaced boot's companion within the bounded handoff.
    fn handoff(&self, file: File) -> Result<Activation, Failure> {
        let deadline = Instant::now() + HANDOFF;
        loop {
            match file.try_lock() {
                Ok(()) => return self.owned(file),
                Err(TryLockError::Error(cause)) => return Err(cause.into()),
                Err(TryLockError::WouldBlock) => {
                    if Instant::now() >= deadline {
                        return Err(
                            "the previous tray companion did not release its lease in time".into(),
                        );
                    }
                    std::thread::sleep(ATTEMPT_PAUSE);
                }
            }
        }
    }
}
