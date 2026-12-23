//! Graphs with outputs, inputs and working time, and times as text, for the comparison with Java.

use super::*;

#[path = "../../../condition-expression/tests/java_cases/writer.rs"]
mod writer;

/// Without the values whose type a row of the server's tables cannot hold, since Java never sees them.
fn storable(mut graph: Json) -> Json {
    for part in ["processes", "ports", "connections"] {
        for item in graph[part].as_array_mut().expect("a list") {
            item.as_object_mut()
                .expect("an object")
                .retain(|name, value| match name.as_str() {
                    "schemaJson" => true,
                    "defaultRoute" => value.is_boolean(),
                    _ if value.is_null() => true,
                    "quantity" | "delayTimeSec" | "lossRate" | "splitValue" | "capacity" => value.is_number(),
                    "priority" => value.as_i64().is_some_and(|value| i32::try_from(value).is_ok()),
                    _ => value.is_string(),
                });
        }
    }
    graph
}

#[test]
#[ignore = "writes files for the comparison with Java: scripts/java-cases.sh"]
fn write_java_cases() {
    let runnable = (flow(), prop::option::of(1i64..13)).prop_map(|(flow, passes)| {
        let mut graph = Drawing::of(&flow);
        if let Some(passes) = passes {
            graph["loopPasses"] = json!(passes);
        }
        graph
    });
    // Units that are not text: a Join takes them as Jackson's asText.
    let odd_unit =
        prop::sample::select(["[]", "[\"kg\"]", "{\"n\":1}", "true", "7", "2.50", "1e2", "0.0000001"].to_vec());
    let strategy = (
        prop_oneof![1 => drawn_graph().boxed(), 3 => loose_graph().boxed(), 2 => runnable.boxed()].prop_map(storable),
        (any_output(), any_output()),
        (
            1u32..10_000_000,
            prop::option::of(any::<bool>()),
            prop::option::weighted(0.1, odd_unit),
        ),
        any_time(),
    );
    writer::write(
        "flows",
        strategy,
        |index, (graph, outputs, (hundredths, ok, odd_unit), (_, time))| {
            let outputs = [outputs.0, outputs.1];
            // Every other input is a plain amount, which goes further than any other.
            let mut input = json!({
                "quantity": number(&format!("{}.{:02}", hundredths / 100, hundredths % 100)),
                "unit": "kg", "item": "a", "attrs": {"ok": ok, "count": [1, 2]},
            });
            if index % 2 == 1 && outputs[0].is_object() {
                input = outputs[0].clone();
            }
            if let Some(unit) = odd_unit {
                input["unit"] = number(unit);
            }
            let answer = match RunGraph::read(&published(&graph, 3)) {
                Err(refusal) => json!({"error": refusal.to_json()}),
                Ok(runtime) => {
                    let walk = try_flow(&runtime, &input, Some(&time));
                    if walk["steps"].as_array().expect("steps").len() > 400 {
                        return None;
                    }
                    let decide = |node: &str, output: &Json| match runtime.preview(node, output) {
                        Ok(decisions) => decisions.iter().map(|decision| decision.to_json()).collect(),
                        Err(refusal) => refusal.to_json(),
                    };
                    let decisions: Vec<Json> = NODES
                        .iter()
                        .map(|node| outputs.iter().map(|output| decide(node, output)).collect())
                        .collect();
                    json!({"roots": runtime.roots(), "decisions": decisions, "walk": walk})
                }
            };
            let check = validate(&Graph::from_json(&graph), &units());
            Some(
                json!({"graph": graph, "nodes": NODES, "outputs": outputs, "input": input, "time": time, "check": check,
            "answer": answer}),
            )
        },
    );

    let written = (
        ("[0-9]{4}", 0u32..14, 0u32..33, 0u32..25, 0u32..61),
        prop_oneof!["", ":[0-5][0-9]", ":[0-6][0-9]\\.[0-9]{0,10}"],
        prop_oneof![
            "Z",
            "[-+][01][0-9]:[0-5][0-9]",
            "[-+][0-9]{2}:[0-9]{2}(:[0-9]{2})?",
            "([-+][0-9]{2,4}|z|)"
        ],
    )
        .prop_map(|((year, month, day, hour, minute), second, offset)| {
            format!("{year}-{month:02}-{day:02}T{hour:02}:{minute:02}{second}{offset}")
        });
    let text = prop_oneof![2 => instant().prop_map(|time| time.format()), 3 => written, 1 => "[-0-9:TZ.+]{0,30}"];
    writer::write("times", text, |_, text| {
        let answer = DateTime::parse(&text).map(|time| [time.format(), time.truncated_to_micros().format()]);
        Some(json!({"text": text, "answer": answer}))
    });
}
