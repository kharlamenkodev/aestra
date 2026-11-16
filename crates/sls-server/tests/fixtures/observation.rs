use super::support::endpoints::{EndpointCase, EndpointObservation};
use serde_json::Value;
use sls_server::{Failure, RunRecord, RunValidity};
use std::error::Error;

pub enum Damage {
    Replace(Value),
    DropLast,
}
pub struct DamagedObservation<'a> {
    case: EndpointCase,
    pointer: &'a str,
    damage: Damage,
}
impl<'a> DamagedObservation<'a> {
    pub fn new(case: EndpointCase, pointer: &'a str, damage: Damage) -> Self {
        Self {
            case,
            pointer,
            damage,
        }
    }
}
pub trait PersistedObservation {
    fn rejection(&self) -> Result<String, Failure>;
}
impl PersistedObservation for DamagedObservation<'_> {
    fn rejection(&self) -> Result<String, Failure> {
        let mut record = self.case.terminal()?;
        let field = record
            .pointer_mut(self.pointer)
            .ok_or("damage pointer missing")?;
        match &self.damage {
            Damage::Replace(value) => *field = value.clone(),
            Damage::DropLast => {
                field
                    .as_array_mut()
                    .ok_or("damage requires array")?
                    .pop()
                    .ok_or("damage requires nonempty array")?;
            }
        }
        match RunRecord::new(&serde_json::to_vec(&record)?).validated() {
            Ok(record) => Ok(format!("unexpectedly accepted: {record}")),
            Err(cause) => Ok(cause.source().ok_or("validity source missing")?.to_string()),
        }
    }
}
