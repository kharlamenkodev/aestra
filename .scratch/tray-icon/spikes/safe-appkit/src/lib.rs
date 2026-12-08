//! Ticket 06 disposable spike: the complete SLS tray interaction expressed
//! with safe objc2/objc2-app-kit code under `forbid(unsafe_code)`.
//!
//! The findings, delivery strategy, and remaining macOS-run blockers are
//! recorded in `.scratch/tray-icon/research/02-native-feasibility.md`.
#![forbid(unsafe_code)]

#[cfg(target_os = "macos")]
mod delivery;
mod observation;
#[cfg(target_os = "macos")]
mod presentation;
mod readiness;
#[cfg(target_os = "macos")]
mod watchdog;

#[cfg(target_os = "macos")]
pub use delivery::{Deliver, MainQueueDelivery};
pub use observation::{LoopbackObservation, Observe, Probe};
#[cfg(target_os = "macos")]
pub use presentation::{Present, Presentation};
pub use readiness::{Announce, ReadinessRelay};
#[cfg(target_os = "macos")]
pub use watchdog::{Observation, Watch, Watchdog};
