//! Inputs on which the kernel and Java once differed, made as small as they go, with what Java answers. The backend's own
//! router and graph gave these answers (FlowMat 641933aa) with its storage kept in memory.

use flowmat_flow_kernel::{RunGraph, published, walk};
use serde_json::{Value as Json, json};

fn unit_after_a_join(units: &str) -> Json {
    let graph = json!({
        "processes": [{"processId": "a"}, {"processId": "j", "nodeType": "join"}],
        "ports": [],
        "connections": [{"connectionId": "c", "fromProcessId": "a", "toProcessId": "j"}],
    });
    let input: Json = serde_json::from_str(&format!(r#"{{"quantity": 1, "unit": {units}}}"#)).expect("JSON");
    let answer = walk(
        &RunGraph::read(&published(&graph, 3)).expect("a line into a Join reads"),
        &input,
    );
    answer["steps"][1]["output"]["unit"].clone()
}

/// A Join's unit is text (ADR-007 decision 7), and Java takes it with `asText`.
#[test]
fn a_joins_unit_is_what_java_calls_its_text() {
    for (unit, text) in [
        (r#""kg""#, "kg"),
        ("[]", ""),
        (r#"["kg"]"#, ""),
        (r#"{"name": "kg"}"#, ""),
        ("true", "true"),
        ("7", "7"),
        ("2.50", "2.50"),
        ("1e2", "1E+2"),
        ("0.0000001", "1E-7"),
    ] {
        assert_eq!(unit_after_a_join(unit), json!(text), "{unit}");
    }
    assert_eq!(unit_after_a_join("null"), Json::Null);
}
