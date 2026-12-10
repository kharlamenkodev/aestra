//! The automatic menu bar companion around real executable lifecycles.
//!
//! The eligibility-dependent observation runs everywhere; the native
//! companion lifecycle checks run only on macOS and only in a genuinely
//! eligible desktop session — a skipped native check is not native
//! acceptance.

#[path = "../support/tray.rs"]
mod space;

use sls_cli::Eligibility;
use sls_tray::Observation;
use space::{
    AutomaticAppearance, HostSession, InstalledServe, InstalledShutdown, SessionDuringJob,
    TrayObservation,
};
#[cfg(target_os = "macos")]
use space::{
    CompanionBeyondClient, CompanionRelease, CompanionRestart, ConcurrentCompanion,
    InstalledAppearance, InstalledLeaseHandoff,
};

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

#[test]
fn keeps_running_while_a_job_executes() {
    let (presentations, state) = SessionDuringJob
        .observed()
        .expect("observe the session during a real job")
        .expect("the portable observation always witnesses");
    let version = env!("CARGO_PKG_VERSION");
    assert!(
        matches!(
            (state.as_str(), presentations.as_slice()),
            (
                "running" | "succeeded",
                [Observation::Running { version: observed }, middle @ .., Observation::Stopped]
            ) if observed == version
                && middle
                    .iter()
                    .all(|item| matches!(item, Observation::Running { .. } | Observation::Unknown { .. }))
        ),
        "readiness must stay verified with the server's version while a job executes and never become a fabricated busy state, observed state {state} presentations {presentations:?}"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn replaces_the_companion_after_a_server_restart() {
    let Some((first, second)) = CompanionRestart
        .observed()
        .expect("observe the companion across a server restart")
    else {
        eprintln!("native companion check skipped: no eligible desktop session");
        return;
    };
    assert_ne!(
        first, second,
        "a restarted server is a replacement boot and its companion must follow the new boot"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn loads_the_tray_from_an_installed_executable_outside_the_checkout() {
    let Some((recorded, server)) = InstalledAppearance
        .observed()
        .expect("observe the companion launched from the installed executable")
    else {
        eprintln!("native companion check skipped: no eligible desktop session");
        return;
    };
    assert_eq!(
        recorded,
        Some(server),
        "the installed executable's companion must activate for the served boot outside the checkout"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn hands_the_tray_lease_to_a_replacement_server() {
    let Some((held, recorded, second)) = InstalledLeaseHandoff
        .observed()
        .expect("observe the contended lease handoff of the installed executable")
    else {
        eprintln!("native companion check skipped: no eligible desktop session");
        return;
    };
    assert_eq!(
        (held, recorded),
        (true, Some(second)),
        "after the predecessor's delayed exit exactly one lease must be held recording the replacement boot"
    );
}

#[test]
fn serves_the_verified_boot_from_the_installed_build() {
    let status = InstalledServe
        .observed()
        .expect("observe the installed executable serving")
        .expect("the installed serve observation always witnesses");
    assert_eq!(
        status, 200,
        "the copied build artifact must serve a boot verifiable through its public health operation"
    );
}

#[test]
fn stops_the_installed_servers_boot_cleanly() {
    let code = InstalledShutdown
        .observed()
        .expect("observe the installed executable shutting down")
        .expect("the installed shutdown observation always witnesses");
    assert_eq!(
        code, 0,
        "the copied build artifact must stop its server cleanly through the public lifecycle command"
    );
}
