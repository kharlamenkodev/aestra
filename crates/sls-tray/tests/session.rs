//! Public companion-session behavior against owned local HTTP fixtures and a
//! recording presentation adapter.

mod support;

use sls_tray::Observation;
use support::{
    AbsentRuntime, CompanionRun, Exercise, LeaseExercise, LeaseFileObservation, LeaseObservation,
    LeaseRetention, ScriptedBoot,
};

#[test]
fn presents_the_verified_servers_version() {
    let boot = uuid::Uuid::new_v4();
    assert_eq!(
        CompanionRun::new(ScriptedBoot::ready(boot, "9.9.9-remote", 2), boot)
            .observed()
            .expect("observe a verified boot")
            .presentations
            .first(),
        Some(&Observation::Running {
            version: "9.9.9-remote".to_owned(),
        }),
        "the ready presentation must carry the observed server's version, never the build version"
    );
}

#[test]
fn refuses_to_present_a_different_boot_as_running() {
    let expected = uuid::Uuid::new_v4();
    let replacement = uuid::Uuid::new_v4();
    assert_eq!(
        CompanionRun::new(
            ScriptedBoot::ready(replacement, "9.9.9-remote", 1),
            expected
        )
        .observed()
        .expect("observe a replaced boot")
        .presentations,
        vec![Observation::Stopped],
        "a boot other than the expected one must never be presented as running"
    );
}

#[test]
fn keeps_an_unverified_server_information_unknown() {
    let boot = uuid::Uuid::new_v4();
    let witnessed = CompanionRun::new(
        ScriptedBoot::mismatched_info(boot, uuid::Uuid::new_v4(), "9.9.9-remote", 2),
        boot,
    )
    .observed()
    .expect("observe inconsistent server information");
    assert!(
        matches!(
            witnessed.presentations.as_slice(),
            [Observation::Unknown { .. }, Observation::Stopped]
        ),
        "server information naming another identity must stay unknown until the boot stops, observed {:?}",
        witnessed.presentations
    );
}

#[test]
fn leaves_an_absent_server_stopped() {
    assert_eq!(
        CompanionRun::new(AbsentRuntime, uuid::Uuid::new_v4())
            .observed()
            .expect("observe an absent server")
            .presentations,
        vec![Observation::Stopped],
        "observing an absent server must present stopped and end the session"
    );
}

#[test]
fn creates_no_registration_for_an_absent_server() {
    assert!(
        !CompanionRun::new(AbsentRuntime, uuid::Uuid::new_v4())
            .observed()
            .expect("observe an absent server")
            .registration_created,
        "observing an absent server must never create a registration"
    );
}

#[test]
fn removes_the_presentation_after_normal_server_stop() {
    let boot = uuid::Uuid::new_v4();
    assert_eq!(
        CompanionRun::new(ScriptedBoot::ready(boot, "9.9.9-remote", 2), boot)
            .observed()
            .expect("observe a server that stops")
            .presentations,
        vec![
            Observation::Running {
                version: "9.9.9-remote".to_owned(),
            },
            Observation::Stopped,
        ],
        "a normal server stop must remove the ready presentation and end the session"
    );
}

#[test]
fn refuses_a_duplicate_activation_for_the_same_boot() {
    assert_eq!(
        LeaseExercise::new("duplicate")
            .observed()
            .expect("observe a duplicate activation"),
        vec!["owned", "redundant"],
        "a second launch for the boot already presented must exit without a second icon",
    );
}

#[test]
fn reacquires_the_lease_after_a_normal_release() {
    assert_eq!(
        LeaseExercise::new("reacquire")
            .observed()
            .expect("observe a reacquisition")
            .as_slice(),
        ["owned"],
        "a released lease must be acquirable by the next companion",
    );
}

#[test]
fn hands_the_lease_to_a_replacement_boot_within_the_bound() {
    assert_eq!(
        LeaseExercise::new("handoff")
            .observed()
            .expect("observe a replacement handoff")
            .as_slice(),
        ["owned"],
        "a replacement boot must acquire the lease once the stopped companion releases it",
    );
}

#[test]
fn keeps_the_lease_file_after_release() {
    assert!(
        LeaseRetention
            .kept()
            .expect("observe the lease file after release"),
        "releasing the lease must never unlink the lock file",
    );
}
