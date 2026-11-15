use serde_json::{Value, json};

pub trait ConfigurationInput {
    fn configuration(&self) -> Value;
}
pub struct OrientedInput {
    direction: [f64; 2],
    rotations: [[f64; 3]; 2],
}
impl OrientedInput {
    pub fn new(direction: [f64; 2], rotations: [[f64; 3]; 2]) -> Self {
        Self {
            direction,
            rotations,
        }
    }
}
impl ConfigurationInput for OrientedInput {
    fn configuration(&self) -> Value {
        let [[a, b, c], [d, e, f]] = self.rotations;
        json!({"schema_version":1,"kind":"antenna.endpoints.evaluate","model":{"id":"3gpp-element"},
            "direction":{"zenith_deg":self.direction[0],"azimuth_deg":self.direction[1]},
            "gnb":{"orientation":{"bearing_deg":a,"downtilt_deg":b,"slant_deg":c}},
            "ue":{"orientation":{"bearing_deg":d,"downtilt_deg":e,"slant_deg":f}}})
    }
}
