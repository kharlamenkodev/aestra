use crate::Failure;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub(crate) trait ObservationValidity {
    fn validate(&self, name: &str, value: &Value) -> Result<(), Failure>;
}
#[derive(Deserialize)]
pub(crate) struct ObservationSchemas {
    components: Components,
}
#[derive(Deserialize)]
struct Components {
    schemas: BTreeMap<String, Shape>,
}
impl ObservationValidity for ObservationSchemas {
    fn validate(&self, name: &str, value: &Value) -> Result<(), Failure> {
        let shape = self
            .components
            .schemas
            .get(name)
            .ok_or("unknown schema reference")?;
        if name == "JobError" {
            let code = shape
                .properties
                .get("code")
                .ok_or("missing error contract")?;
            if !code
                .allowed
                .as_ref()
                .ok_or("missing error code contract")?
                .contains(&value["code"])
            {
                return Err("unknown persisted failure code".into());
            }
        }
        shape.validate(value, self)
    }
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Object,
    Array,
    Number,
    Integer,
    String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shape {
    #[serde(rename = "description")]
    _description: Option<String>,
    #[serde(rename = "type")]
    kind: Option<Kind>,
    #[serde(rename = "$ref")]
    reference: Option<String>,
    #[serde(rename = "enum")]
    allowed: Option<Vec<Value>>,
    #[serde(rename = "const")]
    constant: Option<Value>,
    #[serde(default)]
    properties: BTreeMap<String, Shape>,
    #[serde(default)]
    required: Vec<String>,
    #[serde(rename = "additionalProperties")]
    additional: Option<bool>,
    items: Option<Box<Shape>>,
    #[serde(rename = "minItems")]
    minimum_items: Option<u64>,
    #[serde(rename = "maxItems")]
    maximum_items: Option<u64>,
    minimum: Option<f64>,
    maximum: Option<f64>,
    #[serde(rename = "exclusiveMinimum")]
    exclusive_minimum: Option<f64>,
}
impl Shape {
    fn validate(&self, value: &Value, document: &ObservationSchemas) -> Result<(), Failure> {
        if let Some(reference) = &self.reference {
            return document.validate(
                reference
                    .strip_prefix("#/components/schemas/")
                    .ok_or("invalid schema reference")?,
                value,
            );
        }
        if self
            .allowed
            .as_ref()
            .is_some_and(|allowed| !allowed.contains(value))
        {
            return Err("persisted result violates enum".into());
        }
        if self
            .constant
            .as_ref()
            .is_some_and(|expected| value != expected)
        {
            return Err("persisted result violates constant".into());
        }
        match self.kind {
            Some(Kind::Object) => {
                let object = value
                    .as_object()
                    .ok_or("persisted result requires object")?;
                for name in &self.required {
                    if !object.contains_key(name) {
                        return Err(format!("persisted result is missing {name}").into());
                    }
                }
                for (name, value) in object {
                    match self.properties.get(name) {
                        Some(shape) => shape.validate(value, document)?,
                        None if self.additional == Some(false) => {
                            return Err(format!("unknown persisted result field {name}").into());
                        }
                        None => {}
                    }
                }
            }
            Some(Kind::Array) => {
                let items = value.as_array().ok_or("persisted result requires array")?;
                let count = u64::try_from(items.len())?;
                if self.minimum_items.is_some_and(|minimum| count < minimum)
                    || self.maximum_items.is_some_and(|maximum| count > maximum)
                {
                    return Err("persisted result array length violates schema".into());
                }
                let elements = self.items.as_deref().ok_or("missing array schema")?;
                if elements.kind == Some(Kind::Number)
                    && elements.allowed.is_none()
                    && elements.constant.is_none()
                    && elements.reference.is_none()
                {
                    elements.number_values(items)?;
                } else {
                    for item in items {
                        elements.validate(item, document)?;
                    }
                }
            }
            Some(Kind::Number | Kind::Integer) => {
                self.number_values(std::slice::from_ref(value))?
            }
            Some(Kind::String) if !value.is_string() => {
                return Err("persisted result requires string".into());
            }
            _ => {}
        }
        Ok(())
    }
    fn number_values(&self, values: &[Value]) -> Result<(), Failure> {
        let integer = self.kind == Some(Kind::Integer);
        for value in values {
            let number = value.as_f64().ok_or("persisted result requires number")?;
            if !number.is_finite()
                || (integer && value.as_u64().is_none())
                || self.minimum.is_some_and(|bound| number < bound)
                || self.maximum.is_some_and(|bound| number > bound)
                || self.exclusive_minimum.is_some_and(|bound| number <= bound)
            {
                return Err("persisted result number violates schema".into());
            }
        }
        Ok(())
    }
}
