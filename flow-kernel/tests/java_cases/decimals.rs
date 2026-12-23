//! Pairs of numbers for the comparison with Java.

use serde_json::{Map, json};

use super::*;

#[path = "../../../condition-expression/tests/java_cases/writer.rs"]
mod writer;

#[test]
#[ignore = "writes files for the comparison with Java: scripts/java-cases.sh"]
fn write_java_cases() {
    let text = || {
        prop_oneof![
            3 => exact().prop_map(|(unscaled, scale)| format!("{unscaled}e{}", -scale)),
            3 => "-?(0|[1-9][0-9]{0,40})(\\.[0-9]{1,40})?([eE][-+]?[0-9]{1,2})?",
            1 => "[-+.0-9]{0,12}([eE][-+]?[0-9]{0,3})?",
            1 => ("-?[0-9]{1,5}", -300i32..300).prop_map(|(digits, exponent)| format!("{digits}e{exponent}")),
            1 => ("-?[0-9]{1,5}", any::<i32>()).prop_map(|(digits, exponent)| format!("{digits}e{exponent}")),
        ]
    };
    writer::write("decimals", (text(), text(), -6i64..12), |_, (left, right, scale)| {
        let numbers = (Decimal::parse(&left), Decimal::parse(&right));
        let mut answer = Map::new();
        if let Some(number) = &numbers.0 {
            answer.insert("scale".into(), json!(number.scale()));
            answer.insert("toString".into(), json!(number.to_java_string()));
        }
        if let (Some(one), Some(other)) = &numbers {
            answer.insert("compare".into(), json!(one.compare(other) as i32));
            if one.is_computable() && other.is_computable() {
                let rounded = one.set_scale_half_up(scale);
                for (name, number) in [
                    ("add", one.add(other)),
                    ("subtract", one.subtract(other)),
                    ("multiply", one.multiply(other)),
                    ("negate", one.negate()),
                    ("setScale", rounded),
                    ("percentOf", one.percent_of(scale)),
                    ("movePointLeft", one.move_point_left(2)),
                    ("strip", one.strip_trailing_zeros()),
                ] {
                    answer.insert(name.into(), json!([number.to_plain_string(), number.scale()]));
                }
                answer.insert("nanos".into(), json!(one.whole_after_moving_right(9).to_string()));
            }
        }
        Some(json!({"left": left, "right": right, "scale": scale, "answer": answer}))
    });
}
