//! Public companion-session behavior against owned local HTTP fixtures and a
//! recording presentation adapter.

mod support;

use sls_tray::{Cause, Observation};
use support::{
    EVENT, FRESH, Fixture, FixtureScript, HealthScript, InfoScript, LeaseExercise,
    LeaseFileObservation, LeaseObservation, LeaseRetention, SHORT_FRESH,
};
use uuid::Uuid;

#[test]
fn presents_the_verified_servers_version() {
    let boot = Uuid::new_v4();
    let driven = Fixture::launch(FixtureScript::ready(boot, "9.9.9-remote"))
        .expect("launch the scripted boot")
        .drive(boot, FRESH);
    driven
        .await_presentations(1, EVENT)
        .expect("observe the ready presentation");
    let presentations = driven.finish().expect("finish the session exercise");
    assert_eq!(
        presentations.first(),
        Some(&Observation::Running {
            version: "9.9.9-remote".to_owned(),
        }),
        "the ready presentation must carry the observed server's version, never the build version"
    );
}

#[test]
fn refuses_to_present_a_different_boot_as_running() {
    let expected = Uuid::new_v4();
    let replacement = Uuid::new_v4();
    let driven = Fixture::launch(FixtureScript::ready(replacement, "9.9.9-remote"))
        .expect("launch the replacement boot")
        .drive(expected, FRESH);
    driven
        .await_presentations(1, EVENT)
        .expect("observe the replaced boot decision");
    let presentations = driven.finish().expect("finish the session exercise");
    assert_eq!(
        presentations,
        vec![Observation::Stopped],
        "a boot other than the expected one must never be presented as running"
    );
}

#[test]
fn keeps_an_unverified_server_information_unknown() {
    let boot = Uuid::new_v4();
    let other = Uuid::new_v4();
    let script = FixtureScript {
        info: vec![InfoScript::Ready {
            server_id: other,
            version: "9.9.9-remote",
        }],
        ..FixtureScript::ready(boot, "9.9.9-remote")
    };
    let driven = Fixture::launch(script)
        .expect("launch the inconsistent boot")
        .drive(boot, FRESH);
    driven
        .await_presentations(1, EVENT)
        .expect("observe the unknown presentation");
    let presentations = driven.finish().expect("finish the session exercise");
    assert!(
        matches!(
            presentations.as_slice(),
            [Observation::Unknown {
                cause: Cause::Identity,
                ..
            }]
        ),
        "server information naming another identity must stay unknown while its boot is registered, observed {presentations:?}"
    );
}

#[test]
fn removes_the_presentation_after_normal_server_stop() {
    let boot = Uuid::new_v4();
    let script = FixtureScript {
        close_after: 2,
        ..FixtureScript::ready(boot, "9.9.9-remote")
    };
    let driven = Fixture::launch(script)
        .expect("launch the stopping boot")
        .drive(boot, FRESH);
    driven
        .await_presentations(2, EVENT)
        .expect("observe the server stop");
    let presentations = driven.finish().expect("finish the session exercise");
    assert_eq!(
        presentations,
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
fn invalidates_running_after_a_probe_timeout() {
    let boot = Uuid::new_v4();
    let script = FixtureScript {
        info: vec![
            InfoScript::Ready {
                server_id: boot,
                version: "9.9.9-remote",
            },
            InfoScript::Hold,
        ],
        ..FixtureScript::ready(boot, "9.9.9-remote")
    };
    let driven = Fixture::launch(script)
        .expect("launch the withholding boot")
        .drive(boot, FRESH);
    driven
        .await_presentations(2, EVENT)
        .expect("observe the timeout invalidation");
    let presentations = driven.finish().expect("finish the session exercise");
    assert!(
        matches!(
            presentations.as_slice(),
            [
                Observation::Running { version },
                Observation::Unknown {
                    cause: Cause::Information,
                    ..
                }
            ] if version == "9.9.9-remote"
        ),
        "a probe timeout must present neutral unknown while the server stays unresolved, observed {presentations:?}"
    );
}

#[test]
fn invalidates_running_when_observations_become_stale() {
    let boot = Uuid::new_v4();
    let script = FixtureScript {
        info: vec![
            InfoScript::Ready {
                server_id: boot,
                version: "9.9.9-remote",
            },
            InfoScript::Hold,
        ],
        ..FixtureScript::ready(boot, "9.9.9-remote")
    };
    let driven = Fixture::launch(script)
        .expect("launch the delaying boot")
        .drive(boot, SHORT_FRESH);
    driven
        .await_presentations(2, EVENT)
        .expect("observe the freshness invalidation");
    let presentations = driven.finish().expect("finish the session exercise");
    assert!(
        matches!(
            presentations.as_slice(),
            [
                Observation::Running { version },
                Observation::Unknown {
                    cause: Cause::Freshness,
                    ..
                },
                ..
            ] if version == "9.9.9-remote"
        ),
        "green must be invalidated when no verified observation arrives within the freshness window, observed {presentations:?}"
    );
}

#[test]
fn recovers_running_after_the_same_boot_recovers() {
    let boot = Uuid::new_v4();
    let script = FixtureScript {
        info: vec![
            InfoScript::Ready {
                server_id: boot,
                version: "9.9.9-remote",
            },
            InfoScript::Hold,
        ],
        ..FixtureScript::ready(boot, "9.9.9-remote")
    };
    let driven = Fixture::launch(script)
        .expect("launch the recovering boot")
        .drive(boot, SHORT_FRESH);
    driven
        .await_presentations(2, EVENT)
        .expect("observe the freshness invalidation");
    driven.release_info();
    driven
        .await_presentations(3, EVENT)
        .expect("observe the recovery presentation");
    let presentations = driven.finish().expect("finish the session exercise");
    assert!(
        matches!(
            presentations.as_slice(),
            [
                Observation::Running {
                    version: before_recovery
                },
                Observation::Unknown {
                    cause: Cause::Freshness,
                    ..
                },
                Observation::Running {
                    version: after_recovery
                }
            ] if before_recovery == "9.9.9-remote" && after_recovery == "9.9.9-remote"
        ),
        "a complete valid observation of the same boot must restore the verified presentation"
    );
}

#[test]
fn rejects_a_boot_change_between_health_and_server_information() {
    let boot = Uuid::new_v4();
    let other = Uuid::new_v4();
    let script = FixtureScript {
        info: vec![InfoScript::Ready {
            server_id: other,
            version: "9.9.9-remote",
        }],
        ..FixtureScript::ready(boot, "9.9.9-remote")
    };
    let driven = Fixture::launch(script)
        .expect("launch the racing boot")
        .drive(boot, FRESH);
    driven
        .await_presentations(1, EVENT)
        .expect("observe the mixed observation rejection");
    driven
        .publish_replacement(Uuid::new_v4(), EVENT)
        .expect("publish the replacement registration");
    driven
        .await_presentations(2, EVENT)
        .expect("observe the replacement decision");
    let presentations = driven.finish().expect("finish the session exercise");
    assert!(
        matches!(
            presentations.as_slice(),
            [
                Observation::Unknown {
                    cause: Cause::Identity,
                    ..
                },
                Observation::Stopped
            ]
        ),
        "a boot change between health and server information must never be presented as ready, observed {presentations:?}"
    );
}

#[test]
fn ignores_a_stale_response_after_server_replacement() {
    let boot = Uuid::new_v4();
    let script = FixtureScript {
        info: vec![
            InfoScript::Ready {
                server_id: boot,
                version: "9.9.9-remote",
            },
            InfoScript::Hold,
        ],
        ..FixtureScript::ready(boot, "9.9.9-remote")
    };
    let driven = Fixture::launch(script)
        .expect("launch the replaced boot")
        .drive(boot, FRESH);
    driven
        .await_presentations(2, EVENT)
        .expect("observe the stale probe failure");
    driven
        .publish_replacement(Uuid::new_v4(), EVENT)
        .expect("publish the replacement registration");
    driven.release_info();
    driven
        .await_presentations(3, EVENT)
        .expect("observe the replacement decision");
    let presentations = driven.finish().expect("finish the session exercise");
    assert!(
        matches!(
            presentations.as_slice(),
            [
                Observation::Running { version },
                Observation::Unknown {
                    cause: Cause::Information,
                    ..
                },
                Observation::Stopped
            ] if version == "9.9.9-remote"
        ),
        "a delayed response from the replaced boot must never revive the old session, observed {presentations:?}"
    );
}

#[test]
fn preserves_unknown_for_malformed_or_incompatible_responses() {
    let scenarios = [
        ProtocolFailure::new(HealthKind::Malformed, InfoKind::Ready, Cause::Health),
        ProtocolFailure::new(HealthKind::Http(503), InfoKind::Ready, Cause::Health),
        ProtocolFailure::new(HealthKind::Starting, InfoKind::Ready, Cause::Health),
        ProtocolFailure::new(HealthKind::Ready, InfoKind::Malformed, Cause::Information),
        ProtocolFailure::new(HealthKind::Ready, InfoKind::Http(503), Cause::Information),
        ProtocolFailure::new(
            HealthKind::Ready,
            InfoKind::Incompatible,
            Cause::Information,
        ),
        ProtocolFailure::new(HealthKind::Ready, InfoKind::NotReady, Cause::Information),
        ProtocolFailure::new(HealthKind::Ready, InfoKind::Versionless, Cause::Information),
    ];
    let witnessed = scenarios
        .into_iter()
        .map(|failure| failure.observed())
        .collect::<Result<Vec<(Cause, Cause)>, _>>()
        .expect("observe every protocol failure");
    assert_eq!(
        witnessed
            .iter()
            .map(|(observed, _)| observed)
            .collect::<Vec<_>>(),
        witnessed
            .iter()
            .map(|(_, expected)| expected)
            .collect::<Vec<_>>(),
        "each protocol failure must retain its semantic cause category, observed {witnessed:?}"
    );
}

/// The identity-free health reply of one protocol-failure scenario.
enum HealthKind {
    Ready,
    Starting,
    Malformed,
    Http(u16),
}

/// The identity-free server-information reply of one protocol-failure
/// scenario.
enum InfoKind {
    Ready,
    Incompatible,
    NotReady,
    Versionless,
    Malformed,
    Http(u16),
}

/// One scripted protocol failure and the cause category it must retain.
struct ProtocolFailure {
    health: HealthKind,
    info: InfoKind,
    expected: Cause,
}

impl ProtocolFailure {
    /// Bind one health/information failure pair and its expected category.
    fn new(health: HealthKind, info: InfoKind, expected: Cause) -> Self {
        Self {
            health,
            info,
            expected,
        }
    }

    /// Run one session against the scripted failure and report the observed
    /// cause category paired with the expected one.
    fn observed(&self) -> Result<(Cause, Cause), sls_server::Failure> {
        let boot = Uuid::new_v4();
        let version = "9.9.9-remote";
        let health = match &self.health {
            HealthKind::Ready => HealthScript::Ready { server_id: boot },
            HealthKind::Starting => HealthScript::Starting { server_id: boot },
            HealthKind::Malformed => HealthScript::Malformed,
            HealthKind::Http(status) => HealthScript::Http(*status),
        };
        let info = match &self.info {
            InfoKind::Ready => InfoScript::Ready {
                server_id: boot,
                version,
            },
            InfoKind::Incompatible => InfoScript::Incompatible {
                server_id: boot,
                version,
            },
            InfoKind::NotReady => InfoScript::NotReady {
                server_id: boot,
                version,
            },
            InfoKind::Versionless => InfoScript::Versionless { server_id: boot },
            InfoKind::Malformed => InfoScript::Malformed,
            InfoKind::Http(status) => InfoScript::Http(*status),
        };
        let script = FixtureScript {
            registration: boot,
            boot,
            version,
            health,
            info: vec![info],
            close_after: usize::MAX,
        };
        let driven = Fixture::launch(script)?.drive(boot, FRESH);
        driven.await_presentations(1, EVENT)?;
        let presentations = driven.finish()?;
        match presentations.first() {
            Some(Observation::Unknown { cause, .. }) => Ok((cause.clone(), self.expected.clone())),
            other => Err(format!("expected an unknown presentation, observed {other:?}").into()),
        }
    }
}

#[test]
fn leaves_an_absent_server_stopped() {
    let driven = Fixture::absent()
        .expect("launch the absent runtime")
        .drive(Uuid::new_v4(), FRESH);
    driven
        .await_presentations(1, EVENT)
        .expect("observe the absent server decision");
    let presentations = driven.finish().expect("finish the session exercise");
    assert_eq!(
        presentations,
        vec![Observation::Stopped],
        "observing an absent server must present stopped and end the session"
    );
}

#[test]
fn creates_no_registration_for_an_absent_server() {
    let driven = Fixture::absent()
        .expect("launch the absent runtime")
        .drive(Uuid::new_v4(), FRESH);
    driven
        .await_presentations(1, EVENT)
        .expect("observe the absent server decision");
    assert!(
        !driven
            .registration_exists()
            .expect("observe the runtime after the session"),
        "observing an absent server must never create a registration or start a service"
    );
    driven.finish().expect("finish the session exercise");
}

#[test]
fn keeps_a_malformed_registration_unknown_until_it_recovers() {
    let boot = Uuid::new_v4();
    let script = FixtureScript::ready(boot, "9.9.9-remote");
    let driven = Fixture::corrupt(script, b"{".to_vec())
        .expect("launch the corrupt registration")
        .drive(boot, FRESH);
    driven
        .await_presentations(1, EVENT)
        .expect("observe the malformed registration");
    driven
        .publish_replacement(boot, EVENT)
        .expect("publish the repaired registration");
    driven
        .await_presentations(2, EVENT)
        .expect("observe the recovered presentation");
    let presentations = driven.finish().expect("finish the session exercise");
    assert!(
        matches!(
            presentations.as_slice(),
            [
                Observation::Unknown {
                    cause: Cause::Registration,
                    ..
                },
                Observation::Running { version }
            ] if version == "9.9.9-remote"
        ),
        "a malformed registration must stay unknown, keep observing, and recover, observed {presentations:?}"
    );
}

#[test]
fn keeps_an_incompatible_registration_unknown() {
    let scenarios = [json_record(2, 12345), json_record(1, 0)];
    let witnessed = scenarios
        .into_iter()
        .map(|record| incompatible_cause(record))
        .collect::<Result<Vec<Cause>, _>>()
        .expect("observe every incompatible record");
    assert!(
        witnessed
            .iter()
            .all(|cause| matches!(cause, Cause::Registration)),
        "an incompatible registration record must stay unknown with its registration cause, observed {witnessed:?}"
    );
}

fn json_record(api_major: u8, port: u16) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "api_major": api_major,
        "port": port,
        "server_id": Uuid::new_v4(),
    }))
    .expect("serialize the incompatible record")
}

fn incompatible_cause(record: Vec<u8>) -> Result<Cause, sls_server::Failure> {
    let boot = Uuid::new_v4();
    let driven =
        Fixture::corrupt(FixtureScript::ready(boot, "9.9.9-remote"), record)?.drive(boot, FRESH);
    driven.await_presentations(1, EVENT)?;
    let presentations = driven.finish()?;
    match presentations.first() {
        Some(Observation::Unknown { cause, .. }) => Ok(cause.clone()),
        other => Err(format!("expected an unknown presentation, observed {other:?}").into()),
    }
}

#[test]
fn leaves_the_server_stopped_after_observation_ends() {
    let boot = Uuid::new_v4();
    let driven = Fixture::refusing(boot)
        .expect("launch the refusing boot")
        .drive(boot, FRESH);
    driven
        .await_presentations(1, EVENT)
        .expect("observe the absence decision");
    let presentations = driven.finish().expect("finish the session exercise");
    assert_eq!(
        presentations,
        vec![Observation::Stopped],
        "a refused listener must end the session as stopped without any service-start effect"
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
