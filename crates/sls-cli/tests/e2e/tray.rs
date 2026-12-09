//! The automatic menu bar companion around real executable lifecycles.
//!
//! The eligibility-dependent observation runs everywhere; the native
//! companion lifecycle checks run only on macOS and only in a genuinely
//! eligible desktop session — a skipped native check is not native
//! acceptance.

#[path = "../support/tray.rs"]
mod space;

use sls_cli::Eligibility;
use space::{AutomaticAppearance, HostSession, TrayObservation};
#[cfg(target_os = "macos")]
use space::{CompanionBeyondClient, CompanionRelease, ConcurrentCompanion};

#[test]
fn initializes_a_desktop_companion_only_in_an_eligible_session() {
    assert_eq!(
        AutomaticAppearance
            .observed()
            .expect("observe the companion lease after startup"),
        Some(HostSession.eligible().expect("query the host session")),
        "a desktop companion must appear exactly when the session is eligible",
    );
}

#[cfg(target_os = "macos")]
#[test]
fn keeps_one_companion_for_concurrent_client_startup() {
    let Some((recorded, server)) = ConcurrentCompanion
        .observed()
        .expect("observe concurrent client startup")
    else {
        eprintln!("native companion check skipped: no eligible desktop session");
        return;
    };
    assert_eq!(
        recorded,
        Some(server),
        "one companion lease must record the live boot after concurrent client startup",
    );
}

#[cfg(target_os = "macos")]
#[test]
fn keeps_the_companion_after_the_starting_client_exits() {
    let Some(held) = CompanionBeyondClient
        .observed()
        .expect("observe the companion after the client exit")
    else {
        eprintln!("native companion check skipped: no eligible desktop session");
        return;
    };
    assert!(
        held,
        "the companion must outlive the client that started the server",
    );
}

#[cfg(target_os = "macos")]
#[test]
fn releases_the_companion_after_server_shutdown() {
    let Some(released) = CompanionRelease
        .observed()
        .expect("observe the companion lease after shutdown")
    else {
        eprintln!("native companion check skipped: no eligible desktop session");
        return;
    };
    assert!(
        released,
        "the companion must release its lease after the normal server stop",
    );
}
