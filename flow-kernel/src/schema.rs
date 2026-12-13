//! A port's `schemaJson`: the small subset the backend's `PortSchema` reads, with the same messages. Names are kept in
//! name order, as Java now keeps them, so the first mismatch named is always the same.
//!
//! A property is a scalar (`string`, `number`, `boolean`) or a list of one scalar,
//! `{"type":"array","items":{"type":"number"}}`, kept as the kind `number[]` (FlowMat ADR-085). A list is not a
//! condition attribute: conditions compare scalars.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde_json::Value as Json;

use crate::graph;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortSchema {
    pub properties: BTreeMap<String, String>,
    pub required: BTreeSet<String>,
}

const TYPES: [&str; 3] = ["string", "number", "boolean"];
const LIST: &str = "[]";

impl PortSchema {
    /// `PortSchema.parse`: `None` for no schema, else the schema or why it is not one.
    pub fn parse(json: Option<&Json>) -> Result<Option<PortSchema>, String> {
        let Some(json) = json.filter(|json| !json.is_null()) else {
            return Ok(None);
        };
        if json.get("type").and_then(Json::as_str) != Some("object") || !json.is_object() {
            return Err("schemaJson.type must be object.".into());
        }
        if !storable(json) {
            return Err("schemaJson contains a character PostgreSQL cannot store.".into());
        }
        let mut properties = BTreeMap::new();
        match json.get("properties") {
            None => {}
            Some(Json::Object(nodes)) => {
                for (name, property) in nodes {
                    if !valid_name(name) {
                        return Err(format!("schemaJson.properties has invalid name '{name}'."));
                    }
                    properties.insert(name.clone(), kind(name, property)?);
                }
            }
            Some(_) => return Err("schemaJson.properties must be an object.".into()),
        }
        let mut required = BTreeSet::new();
        match json.get("required") {
            None => {}
            Some(Json::Array(names)) => {
                for name in names {
                    match name.as_str() {
                        Some(name) if properties.contains_key(name) => {
                            required.insert(name.to_string());
                        }
                        _ => return Err("schemaJson.required must name a property in schemaJson.properties.".into()),
                    }
                }
            }
            Some(_) => return Err("schemaJson.required must be an array.".into()),
        }
        Ok(Some(PortSchema { properties, required }))
    }

    /// The scalar names, for a condition's `requireDeclaredAttributes` (`conditionNames`); a list is not compared.
    pub fn names(&self) -> HashSet<String> {
        self.condition_names().into_iter().collect()
    }

    /// The scalar names in name order.
    pub fn condition_names(&self) -> Vec<String> {
        self.properties
            .iter()
            .filter(|(_, kind)| !is_list(kind))
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// `PortSchema.requireCompatible`: an input's required properties must have the same type in the output.
    pub fn require_compatible(output: Option<&PortSchema>, input: Option<&PortSchema>) -> Result<(), String> {
        let (Some(output), Some(input)) = (output, input) else {
            return Ok(());
        };
        for name in &input.required {
            let target = &input.properties[name];
            if output.properties.get(name) != Some(target) {
                return Err(format!("Target port needs {name} ({target})."));
            }
        }
        Ok(())
    }
}

/// A property's kind: its scalar type, or `type[]` for a list of that type.
fn kind(name: &str, property: &Json) -> Result<String, String> {
    let kind = type_of(Some(property));
    if TYPES.contains(&kind) {
        return Ok(kind.to_string());
    }
    if kind != "array" {
        return Err(format!(
            "schemaJson.properties.{name}.type must be string, number, boolean, or array."
        ));
    }
    let item = type_of(property.get("items"));
    if !TYPES.contains(&item) {
        return Err(format!(
            "schemaJson.properties.{name}.items.type must be string, number, or boolean."
        ));
    }
    Ok(format!("{item}{LIST}"))
}

fn type_of(node: Option<&Json>) -> &str {
    node.filter(|node| node.is_object())
        .and_then(|node| node.get("type"))
        .and_then(Json::as_str)
        .unwrap_or("")
}

/// Whether a kind is a list (`number[]`).
pub fn is_list(kind: &str) -> bool {
    kind.ends_with(LIST)
}

/// `PortSchema.matches`: a scalar of the kind's type, or a list whose every item has the list's type.
pub fn matches(kind: &str, value: &Json) -> bool {
    if let Some(item) = kind.strip_suffix(LIST) {
        return value
            .as_array()
            .is_some_and(|items| items.iter().all(|element| matches(item, element)));
    }
    match kind {
        "string" => value.is_string(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        _ => false,
    }
}

/// `[A-Za-z_][A-Za-z0-9_]*`.
fn valid_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

/// Every key and text in the schema can be stored in jsonb.
fn storable(json: &Json) -> bool {
    match json {
        Json::String(text) => graph::storable(text),
        Json::Array(items) => items.iter().all(storable),
        Json::Object(entries) => entries
            .iter()
            .all(|(key, value)| graph::storable(key) && storable(value)),
        _ => true,
    }
}
