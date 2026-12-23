//! Conditions and snapshots for the comparison with Java.

use super::*;

#[path = "writer.rs"]
mod writer;

#[test]
#[ignore = "writes files for the comparison with Java: scripts/java-cases.sh"]
fn write_java_cases() {
    let gap = prop::sample::select(vec![" ", "\u{1c}", "\u{3000}\n"]);
    let source = prop_oneof![
        2 => any_source(),
        3 => (expr(), gap).prop_map(|(expr, gap)| expr.write(gap)),
    ];
    let snapshot = || fields().prop_map(|fields| fields.snapshot());
    let strategy = (source, snapshot(), snapshot(), any_json());
    writer::write("conditions", strategy, |_, (source, one, two, any)| {
        let snapshots = [one, two, any];
        let answer = match Condition::compile(&source) {
            Err(error) => json!({"error": error.to_string()}),
            Ok(condition) => json!({
                "attributes": condition.attribute_references(),
                "undeclared": condition
                    .require_declared_attributes(&["a".to_string()].into())
                    .err()
                    .map(|error| error.to_string()),
                "results": snapshots
                    .iter()
                    .map(|snapshot| condition.evaluate(&Values::from_snapshot(snapshot)))
                    .collect::<Vec<_>>(),
            }),
        };
        Some(json!({"source": source, "snapshots": snapshots, "answer": answer}))
    });
}
