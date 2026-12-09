//! The menu bar companion session of the shared local SLS server.
//!
//! The portable layer observes one expected server boot read-only and hands
//! whole immutable observations to a presentation boundary; the macOS-gated
//! native adapter owns the status item, its C3-branded menu, and the proven
//! main-thread event path. Nothing here starts a server, submits work, or
//! mutates the observed service.

mod lease;
mod presence;
mod session;

#[cfg(target_os = "macos")]
mod native;

pub use lease::{Activation, CompanionLease, Lease};
pub use presence::{Observation, Observe, Presence};
pub use session::{Present, Run, Session};

#[cfg(target_os = "macos")]
pub use native::Companion;
