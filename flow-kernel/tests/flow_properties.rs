//! What must hold for every graph, not only for the ones in `fixtures/`: nothing stops the kernel, the check does not
//! depend on the order things are listed in, a tried flow ends, and what goes in comes out, is lost on the way or stops
//! at a loop's limit.
//!
//! `PROPTEST_CASES` sets how many inputs each property tries. A failing one is kept in
//! `flow_properties.proptest-regressions` next to this file and tried first from then on.

use std::collections::{BTreeSet, HashMap};

use flowmat_flow_kernel::decimal::Decimal;
use flowmat_flow_kernel::routing::MAX_PASSES;
use flowmat_flow_kernel::{DateTime, Graph, RunGraph, Units, published, try_flow, validate, walk};
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;
use serde_json::{Map, Value as Json, json};

#[path = "java_cases/flows.rs"]
mod java_cases;

fn config() -> ProptestConfig {
    ProptestConfig {
        failure_persistence: Some(Box::new(FileFailurePersistence::WithSource("proptest-regressions"))),
        ..ProptestConfig::default()
    }
}

fn number(text: &str) -> Json {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("{text}: {error}"))
}

fn decimal(json: &Json) -> Decimal {
    Decimal::parse(&json.to_string()).unwrap_or_else(|| panic!("{json} is a number"))
}

fn units() -> Units {
    Units::from_json(&json!({"kg": "mass", "g": "mass", "ea": "count"}))
}

// ---------------------------------------------------------------------------------------------------------------------
// Any graph at all

fn any_json() -> impl Strategy<Value = Json> {
    let leaf = prop_oneof![
        Just(Json::Null),
        any::<bool>().prop_map(Json::from),
        any_number(),
        any::<String>().prop_map(Json::from),
    ];
    leaf.prop_recursive(3, 16, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Json::from),
            prop::collection::vec((any::<String>(), inner), 0..4)
                .prop_map(|entries| Json::Object(entries.into_iter().collect::<Map<_, _>>())),
        ]
    })
}

fn any_number() -> impl Strategy<Value = Json> {
    prop_oneof![
        4 => prop::sample::select(vec!["0", "1", "0.1", "0.9999", "-0.05", "2.50", "50", "100", "33.3333", "1E+2", "-3"])
            .prop_map(number),
        1 => "-?(0|[1-9][0-9]{0,20})(\\.[0-9]{1,20})?(e-?[1-9][0-9]?)?".prop_map(|text| number(&text)),
        // More places than memory holds, up to the last scale of a Java int and past it.
        1 => prop::sample::select(vec!["1e999999999", "-1e999999999", "3e-999999999", "0e999999999", "1e2147483648",
            "1e-2147483648", "1e2147483649", "0.5e-9223372036854775808"]).prop_map(number),
    ]
}

/// One of the usual values, else nothing, else anything.
fn field(usual: BoxedStrategy<Json>) -> impl Strategy<Value = Option<Json>> {
    prop_oneof![
        12 => usual.prop_map(Some),
        4 => Just(None),
        1 => Just(Some(Json::Null)),
        1 => any_json().prop_map(Some),
    ]
}

fn words(words: &[&str]) -> BoxedStrategy<Json> {
    prop::sample::select(words.iter().map(|word| json!(word)).collect::<Vec<_>>()).boxed()
}

type Fields = Vec<(&'static str, BoxedStrategy<Json>)>;

/// An object with each field usual, missing or wrong.
fn object(fields: Fields) -> impl Strategy<Value = Json> {
    let (names, values): (Vec<_>, Vec<_>) = fields.into_iter().map(|(name, usual)| (name, field(usual))).unzip();
    values.prop_map(move |values| {
        let present = names
            .iter()
            .zip(values)
            .filter_map(|(name, value)| Some((name.to_string(), value?)));
        Json::Object(present.collect())
    })
}

const NODES: [&str; 6] = ["n0", "n1", "n2", "n3", "n4", "nowhere"];
const PORTS: [&str; 6] = ["p0", "p1", "p2", "p3", "p4", "gone"];
const CONDITIONS: [&str; 6] = [
    "quantity > 5",
    "unit = 'kg' or attrs.ok = true",
    "attrs.count >= 1",
    "not (item = 'a')",
    "quantity >",
    "",
];

fn process_fields() -> Fields {
    let kinds = [
        "process",
        "exclusive",
        "join",
        "split",
        "input",
        "output",
        "storage",
        "decision",
        " Split ",
        "",
    ];
    vec![
        ("processName", words(&["Mix", " ", "검사"])),
        ("nodeType", words(&kinds)),
    ]
}

fn port_fields() -> Fields {
    let schemas = [
        json!({"type": "object", "properties": {"ok": {"type": "boolean"}, "count": {"type": "number"}}, "required": ["ok"]}),
        json!({"type": "object", "properties": {"count": {"type": "array", "items": {"type": "number"}}}}),
        json!({"type": "object"}),
        json!({"type": "object", "required": ["ok"]}),
        json!({"type": "list"}),
    ];
    vec![
        ("processId", words(&NODES)),
        ("direction", words(&["input", "output", " Output ", "sideways"])),
        ("ioName", words(&["in", ""])),
        ("ioType", words(&["material", "data"])),
        ("itemId", words(&["i1", "i2"])),
        ("quantity", any_number().boxed()),
        ("unit", words(&["kg", "g", "ea", " kg ", "parsec"])),
        ("requiredYn", words(&["Y", "N", "y", "maybe"])),
        ("allowShortageYn", words(&["Y", "N"])),
        ("resourceType", words(&["material", "Data", "plasma"])),
        ("schemaJson", prop::sample::select(schemas.to_vec()).boxed()),
        ("validationRule", words(&CONDITIONS)),
    ]
}

fn connection_fields() -> Fields {
    vec![
        ("fromProcessId", words(&NODES)),
        ("toProcessId", words(&NODES)),
        ("fromIoId", words(&PORTS)),
        ("toIoId", words(&PORTS)),
        ("itemId", words(&["i1", "i2"])),
        ("conditionExpr", words(&CONDITIONS)),
        ("unit", words(&["kg", "g", "ea", "parsec"])),
        ("delayTimeSec", any_number().boxed()),
        ("delayBasis", words(&["working", "all"])),
        ("lossRate", any_number().boxed()),
        ("priority", (-2i64..3).prop_map(Json::from).boxed()),
        ("defaultRoute", any::<bool>().prop_map(Json::from).boxed()),
        ("splitKind", words(&["share", "fixed", "rest", "half"])),
        ("splitValue", any_number().boxed()),
        ("capacity", any_number().boxed()),
    ]
}

fn with_ids(items: Vec<Json>, field: &str, prefix: &str) -> Vec<Json> {
    let named = items.into_iter().enumerate().map(|(index, mut item)| {
        item[field] = json!(format!("{prefix}{index}"));
        item
    });
    named.collect()
}

/// Ids are unique; what a connection or port points at may be missing, wrong or itself.
fn drawn_graph() -> impl Strategy<Value = Json> {
    let items = |fields: Fields, most: usize| prop::collection::vec(object(fields), 0..=most);
    (
        items(process_fields(), 5),
        items(port_fields(), 5),
        items(connection_fields(), 7),
    )
        .prop_map(|(processes, ports, connections)| {
            json!({
                "processes": with_ids(processes, "processId", "n"),
                "ports": with_ids(ports, "processIoId", "p"),
                "connections": with_ids(connections, "connectionId", "c"),
            })
        })
}

/// What runs some of the processes, one that is not drawn among them.
fn executors() -> impl Strategy<Value = Vec<Json>> {
    let effects = words(&["EXTERNAL", "NONE"]);
    prop::collection::vec(
        object(vec![("processId", words(&NODES)), ("sideEffects", effects)]),
        0..4,
    )
}

/// A graph that usually reads as a revision: every connection joins two drawn nodes, through their ports or not, with
/// numbers in range. Gateways, loops, schemas, rules and capacities still refuse some outputs on the way.
fn loose_graph() -> impl Strategy<Value = Json> {
    let node = (
        prop::sample::select(vec!["process", "process", "exclusive", "split", "join"]),
        0usize..4,
    );
    let share = prop::sample::select(vec![
        ("share", "50"),
        ("share", "33.3333"),
        ("fixed", "2.5"),
        ("rest", "0"),
    ]);
    let connection = (
        (
            any::<prop::sample::Index>(),
            any::<prop::sample::Index>(),
            prop::bool::weighted(0.8),
            any::<bool>(),
        ),
        prop::sample::select(vec!["0", "0", "0.1", "0.9999", "0.00001"]),
        prop::sample::select(vec!["0", "0.5", "3600", "99999999.99"]),
        prop::option::weighted(0.3, prop::sample::select(CONDITIONS[..4].to_vec())),
        (
            share,
            0i64..2,
            prop::bool::weighted(0.3),
            any::<bool>(),
            prop::option::weighted(0.1, 1i64..60),
        ),
    );
    let passes = prop::option::weighted(0.3, 1i64..13);
    (prop::collection::vec(node, 1..6), prop::collection::vec(connection, 0..8), passes, executors()).prop_map(|(nodes, drawn, passes, executors)| {
        let schemas = [
            Json::Null,
            json!({"type": "object"}),
            json!({"type": "object", "properties": {"ok": {"type": "boolean"}}, "required": ["ok"]}),
            json!({"type": "object", "properties": {"count": {"type": "array", "items": {"type": "number"}}}}),
        ];
        let mut processes = vec![json!({"processId": "n0", "nodeType": "process"})];
        let mut ports = Vec::new();
        for (index, (kind, schema)) in nodes.iter().enumerate() {
            processes.push(json!({"processId": format!("n{}", index + 1), "nodeType": kind}));
            for (prefix, direction) in [("i", "input"), ("o", "output")] {
                ports.push(json!({"processIoId": format!("{prefix}{}", index + 1), "processId": format!("n{}", index + 1),
                    "direction": direction, "resourceType": "data", "schemaJson": schemas[*schema],
                    "validationRule": if *schema == 1 { json!("not quantity > 90") } else { Json::Null }}));
            }
        }
        let count = processes.len();
        let mut connections = vec![json!({"connectionId": "c0", "fromProcessId": "n0", "toProcessId": "n1"})];
        for ((from, to, forward, through_ports), loss, delay, condition, (share, priority, default, working, capacity)) in drawn {
            let (mut from, mut to) = (from.index(count), to.index(count));
            if forward && from > to {
                (from, to) = (to, from);
            }
            let through_ports = through_ports && from > 0 && to > 0;
            let split = processes[from]["nodeType"] == "split";
            connections.push(json!({
                "connectionId": format!("c{}", connections.len()),
                "fromProcessId": format!("n{from}"), "toProcessId": format!("n{to}"),
                "fromIoId": through_ports.then(|| format!("o{from}")), "toIoId": through_ports.then(|| format!("i{to}")),
                "lossRate": number(loss), "delayTimeSec": number(delay),
                "delayBasis": if working { "working" } else { "all" },
                "conditionExpr": condition, "priority": priority, "defaultRoute": default, "capacity": capacity,
                "splitKind": split.then_some(share.0), "splitValue": split.then(|| number(share.1)),
            }));
        }
        json!({"processes": processes, "ports": ports, "connections": connections, "loopPasses": passes,
            "nodeExecutors": executors})
    })
}

/// Also with ids repeated, missing or of another type, and with parts that are not lists.
fn any_graph() -> impl Strategy<Value = Json> {
    let items = |mut fields: Fields, id: &'static str, ids: &[&str]| {
        fields.push((id, words(ids)));
        prop::collection::vec(prop_oneof![20 => object(fields).boxed(), 1 => any_json().boxed()], 0..6)
    };
    let messy = (
        items(process_fields(), "processId", &NODES),
        items(port_fields(), "processIoId", &PORTS),
        items(connection_fields(), "connectionId", &["c0", "c1", "c2", "c3", "c4", "c5"]),
    )
        .prop_map(|(processes, ports, connections)| {
            json!({"processes": processes, "ports": ports, "connections": connections})
        });
    let broken = (
        drawn_graph(),
        prop::sample::select(vec!["processes", "ports", "connections"]),
        any_json(),
    )
        .prop_map(|(mut graph, part, value)| {
            graph[part] = value;
            graph
        });
    prop_oneof![6 => drawn_graph().boxed(), 6 => messy.boxed(), 1 => broken.boxed(), 1 => any_json().boxed()]
}

fn any_output() -> impl Strategy<Value = Json> {
    let attrs = object(vec![
        ("ok", any::<bool>().prop_map(Json::from).boxed()),
        ("count", any_number().boxed()),
    ]);
    let usual = object(vec![
        ("quantity", any_number().boxed()),
        ("unit", words(&["kg", "ea"])),
        ("item", words(&["a", "b"])),
        ("attrs", attrs.boxed()),
    ]);
    prop_oneof![12 => usual.boxed(), 1 => any_json().boxed()]
}

fn instant() -> impl Strategy<Value = DateTime> {
    // 1900 to 2200, to the nanosecond, in every offset Java allows.
    (
        -2_208_988_800i64..7_258_118_400,
        0i128..1_000_000_000,
        -64_800i32..=64_800,
    )
        .prop_map(|(second, nano, offset)| DateTime::from_instant(i128::from(second) * 1_000_000_000 + nano, offset))
}

/// A start, and stretches of working time after or around it, earliest first and apart.
fn any_time() -> impl Strategy<Value = (DateTime, Json)> {
    (
        instant(),
        prop::collection::vec((0i128..200_000, 1i128..200_000), 0..6),
        -100_000i128..100_000,
    )
        .prop_map(|(start, gaps, first)| {
            let mut at = start.plus_nanos(first * 1_000_000_000);
            let mut stretches = Vec::new();
            for (gap, length) in gaps {
                let from = at.plus_nanos(gap * 1_000_000_000);
                at = from.plus_nanos(length * 1_000_000_000);
                stretches.push(json!([from.format(), at.format()]));
            }
            (
                start,
                json!({"start": start.format(), "stretches": stretches, "equipmentId": "press", "crew": ["kim"]}),
            )
        })
}

// ---------------------------------------------------------------------------------------------------------------------
// Flows that can run, with nothing refused on the way

#[derive(Debug, Clone)]
enum Flow {
    End,
    /// A step after which `loss` ten-thousandths are lost and the rest waits `delay` hundredths of a second.
    Step {
        loss: u32,
        delay: u32,
        working: bool,
        next: Box<Flow>,
    },
    /// Percents in hundredths for all branches but the last, which takes the rest.
    Split(Vec<(u32, Flow)>, Box<Flow>),
    /// Two percents that make 100, with no rest: what rounding leaves goes to the last.
    Halves(u32, Box<Flow>, Box<Flow>),
    /// The branches meet again at a Join.
    Meet(Vec<(u32, u32)>, Box<Flow>),
    /// `quantity > above` goes one way, else the default the other.
    Choose {
        above: u32,
        then: Box<Flow>,
        other: Box<Flow>,
    },
    /// `back` hundredths of a percent go round again, less `lost` ten-thousandths on the way; all of it when `always`.
    Loop {
        back: u32,
        lost: u32,
        always: bool,
        next: Box<Flow>,
    },
}

fn flow() -> impl Strategy<Value = Flow> {
    Just(Flow::End).prop_recursive(6, 10, 3, |inner| {
        let next = || inner.clone().prop_map(Box::new);
        prop_oneof![
            3 => (0u32..10_000, 0u32..100_000_000, any::<bool>(), next())
                .prop_map(|(loss, delay, working, next)| Flow::Step { loss, delay, working, next }),
            1 => (prop::collection::vec((0u32..5_000, inner.clone()), 1..3), next())
                .prop_map(|(shares, rest)| Flow::Split(shares, rest)),
            1 => (1u32..10_000, next(), next()).prop_map(|(first, one, other)| Flow::Halves(first, one, other)),
            2 => (prop::collection::vec((0u32..5_000, 0u32..10_000), 1..3), next())
                .prop_map(|(shares, next)| Flow::Meet(shares, next)),
            1 => (0u32..50, next(), next()).prop_map(|(above, then, other)| Flow::Choose { above, then, other }),
            1 => (0u32..10_000, 0u32..10_000, prop::bool::weighted(0.2), next())
                .prop_map(|(back, lost, always, next)| Flow::Loop { back, lost, always, next }),
        ]
    })
}

#[derive(Default)]
struct Drawing {
    processes: Vec<Json>,
    connections: Vec<Json>,
}

impl Drawing {
    fn node(&mut self, kind: &str) -> String {
        let id = format!("n{}", self.processes.len());
        self.processes
            .push(json!({"processId": id, "processName": id, "nodeType": kind}));
        id
    }

    fn connect(&mut self, from: &str, to: &str, fields: Json) {
        let mut connection = json!({"connectionId": format!("c{}", self.connections.len()), "fromProcessId": from,
            "toProcessId": to});
        for (name, value) in fields.as_object().expect("fields") {
            connection[name] = value.clone();
        }
        self.connections.push(connection);
    }

    /// Draws the flow after `from`; `fields` go on the connection into it.
    fn draw(&mut self, from: &str, mut fields: Json, flow: &Flow) {
        match flow {
            Flow::End => {
                let end = self.node("process");
                self.connect(from, &end, fields);
            }
            Flow::Step {
                loss,
                delay,
                working,
                next,
            } => {
                let step = self.node("process");
                self.connect(from, &step, fields);
                let mut out = json!({"delayTimeSec": number(&format!("{}.{:02}", delay / 100, delay % 100)),
                    "delayBasis": if *working { "working" } else { "all" }});
                out["lossRate"] = number(&format!("0.{loss:04}"));
                self.draw(&step, out, next);
            }
            Flow::Split(shares, rest) => {
                let split = self.node("split");
                self.connect(from, &split, fields);
                for (percent, branch) in shares {
                    self.draw(&split, share(*percent), branch);
                }
                self.draw(&split, json!({"splitKind": "rest"}), rest);
            }
            Flow::Halves(first, one, other) => {
                let split = self.node("split");
                self.connect(from, &split, fields);
                self.draw(&split, share(*first), one);
                self.draw(&split, share(10_000 - first), other);
            }
            Flow::Meet(shares, next) => {
                let split = self.node("split");
                self.connect(from, &split, fields);
                let join = self.node("join");
                for (percent, loss) in shares {
                    let step = self.node("process");
                    self.connect(&split, &step, share(*percent));
                    self.connect(&step, &join, json!({"lossRate": number(&format!("0.{loss:04}"))}));
                }
                self.connect(&split, &join, json!({"splitKind": "rest"}));
                self.draw(&join, json!({}), next);
            }
            Flow::Choose { above, then, other } => {
                let choose = self.node("exclusive");
                self.connect(from, &choose, fields);
                self.draw(&choose, json!({"conditionExpr": format!("quantity > {above}")}), then);
                self.draw(&choose, json!({"defaultRoute": true}), other);
            }
            Flow::Loop {
                back,
                lost,
                always,
                next,
            } => {
                let lost = number(&format!("0.{lost:04}"));
                let work = self.node("process");
                fields["priority"] = json!(0);
                self.connect(from, &work, fields);
                let gate = self.node(if *always { "exclusive" } else { "split" });
                self.connect(&work, &gate, json!({}));
                if *always {
                    self.connect(
                        &gate,
                        &work,
                        json!({"conditionExpr": "quantity >= 0", "lossRate": lost}),
                    );
                    self.draw(&gate, json!({"defaultRoute": true}), next);
                } else {
                    let mut again = share(*back);
                    again["lossRate"] = lost;
                    self.connect(&gate, &work, again);
                    self.draw(&gate, json!({"splitKind": "rest"}), next);
                }
            }
        }
    }

    fn of(flow: &Flow) -> Json {
        let mut drawing = Drawing::default();
        let start = drawing.node("process");
        drawing.draw(&start, json!({}), flow);
        json!({"processes": drawing.processes, "ports": [], "connections": drawing.connections})
    }
}

fn share(hundredths: u32) -> Json {
    json!({"splitKind": "share", "splitValue": number(&format!("{}.{:02}", hundredths / 100, hundredths % 100))})
}

/// How many steps a process on a loop may have when this graph runs.
fn pass_limit(graph: &Json) -> usize {
    graph["loopPasses"]
        .as_u64()
        .map_or(MAX_PASSES, |passes| passes as usize)
}

/// Every step's place, the statuses and the pass limit of a tried flow.
fn well_formed(graph: &Json, runtime: &RunGraph, answer: &Json) -> Result<(), TestCaseError> {
    let steps = answer["steps"].as_array().expect("steps");
    let mut passes: HashMap<&str, usize> = HashMap::new();
    for (index, step) in steps.iter().enumerate() {
        let node = step["nodeId"].as_str().expect("a node");
        *passes.entry(node).or_default() += 1;
        match step.get("source") {
            None => prop_assert!(runtime.roots().iter().any(|root| root == node)),
            Some(source) => prop_assert!((source.as_u64().expect("a place") as usize) < index),
        }
        prop_assert_eq!(step["status"] == "completed", step.get("output").is_some());
    }
    for (node, count) in passes {
        let limit = if runtime.is_join(node) {
            1
        } else if runtime.on_loop(node) {
            pass_limit(graph)
        } else {
            usize::MAX
        };
        prop_assert!(count <= limit, "{} has {} steps", node, count);
    }
    let done = steps.iter().all(|step| step["status"] == "completed");
    let status = answer["status"].as_str().expect("a status");
    prop_assert_eq!(status == "failed", answer.get("failure").is_some());
    prop_assert_eq!(status == "finished", done);
    prop_assert!(["finished", "failed", "running"].contains(&status));
    Ok(())
}

/// Each time is no earlier than the start, but for the part of a microsecond Java cuts. A delay can also lead past the
/// year 9999, which is written with more digits than are read.
fn times_go_forward(answer: &Json, start: DateTime) -> Result<(), TestCaseError> {
    let earliest = start.truncated_to_micros().instant();
    let steps = answer["steps"].as_array().expect("steps");
    let times = answer["times"].as_array().expect("times");
    prop_assert_eq!(steps.len(), times.len());
    let read = |time: &Json, name: &str| {
        time.get(name).map(|text| {
            let text = text.as_str().expect("text");
            let year = text.find('-').expect("a year");
            DateTime::parse(text).map_or_else(
                || {
                    if year > 4 {
                        i128::MAX
                    } else {
                        panic!("{text} is a time")
                    }
                },
                |time| time.instant(),
            )
        })
    };
    for time in times {
        let (ready, scheduled) = (read(time, "readyAt"), read(time, "scheduledAt"));
        for at in [ready, scheduled, read(time, "endedAt")].into_iter().flatten() {
            prop_assert!(at >= earliest, "{} before {}", time, start.format());
        }
        if let (Some(ready), Some(scheduled)) = (ready, scheduled) {
            prop_assert!(scheduled >= ready, "{}", time);
        }
    }
    Ok(())
}

/// The issues without their order: what each says, with the ids its evidence lists sorted. Which error hides a warning
/// follows the order drawn, as Java's does (the first broken connection), so what is hidden is taken for the whole check.
fn unordered(answer: &Json) -> (Vec<String>, BTreeSet<String>) {
    let mut hidden = BTreeSet::new();
    let mut issues = Vec::new();
    for issue in answer["issues"].as_array().expect("issues") {
        let mut issue = issue.clone();
        for code in issue["suppresses"].as_array().expect("codes") {
            hidden.insert(code.to_string());
        }
        issue["suppresses"] = Json::Null;
        for value in issue["evidence"].as_object_mut().expect("evidence").values_mut() {
            if let Some(items) = value.as_array_mut() {
                items.sort_by_key(Json::to_string);
            }
        }
        issues.push(issue.to_string());
    }
    issues.sort();
    (issues, hidden)
}

fn shuffled_graph() -> impl Strategy<Value = (Json, Json)> {
    prop_oneof![drawn_graph().boxed(), loose_graph().boxed()].prop_flat_map(|graph| {
        let part = |name: &str| Just(graph[name].as_array().expect("a list").clone()).prop_shuffle();
        let parts = (part("processes"), part("ports"), part("connections"));
        (Just(graph), parts).prop_map(|(graph, (processes, ports, connections))| {
            let mut shuffled = graph.clone();
            shuffled["processes"] = processes.into();
            shuffled["ports"] = ports.into();
            shuffled["connections"] = connections.into();
            if let Some(executors) = shuffled.get_mut("nodeExecutors").and_then(Json::as_array_mut) {
                executors.reverse();
            }
            (graph, shuffled)
        })
    })
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn any_graph_is_checked(graph in any_graph()) {
        let read = Graph::from_json(&graph);
        let answer = validate(&read, &units());
        let issues = answer["issues"].as_array().expect("issues");
        let errors = issues.iter().take_while(|issue| issue["severity"] == "error").count();
        prop_assert!(issues[errors..].iter().all(|issue| issue["severity"] == "warning"));
        prop_assert_eq!(&answer["errors"], &json!(errors));
        prop_assert_eq!(&answer["warnings"], &json!(issues.len() - errors));
        prop_assert_eq!(validate(&read, &units()), answer);
    }

    #[test]
    fn the_check_does_not_depend_on_the_order_listed((graph, shuffled) in shuffled_graph()) {
        let answers = [&graph, &shuffled].map(|graph| unordered(&validate(&Graph::from_json(graph), &units())));
        prop_assert_eq!(&answers[0], &answers[1]);
    }

    #[test]
    fn any_graph_is_routed_and_tried_to_an_end(
        graph in prop_oneof![1 => any_graph().boxed(), 4 => loose_graph().boxed()],
        version in 1i64..4,
        output in any_output(),
        (start, time) in any_time(),
    ) {
        let Ok(runtime) = RunGraph::read(&published(&graph, version)) else { return Ok(()) };
        for node in NODES {
            let Ok(decisions) = runtime.preview(node, &output) else { continue };
            for decision in &decisions {
                if let Some(loss) = &decision.loss {
                    prop_assert_eq!(loss.arrived.add(&loss.lost).compare(&loss.sent), std::cmp::Ordering::Equal);
                    prop_assert!(loss.arrived.signum() >= 0 && loss.lost.signum() >= 0);
                }
                decision.to_json();
            }
            if runtime.is_split(node) && !decisions.is_empty() {
                // What was sent, before each connection's loss, is what the Split had.
                let given = decisions.iter().fold(Decimal::zero(), |given, decision| {
                    let sent = decision.loss.as_ref().map(|loss| &loss.sent).or(decision.quantity.as_ref());
                    given.add(sent.expect("a share"))
                });
                prop_assert!(given.compare(&decimal(&output["quantity"])).is_eq());
            }
            if runtime.is_exclusive(node) {
                prop_assert!(decisions.iter().filter(|decision| decision.will_route).count() <= 1);
            }
        }
        let answer = try_flow(&runtime, &output, Some(&time));
        well_formed(&graph, &runtime, &answer)?;
        times_go_forward(&answer, start)?;
        prop_assert_eq!(try_flow(&runtime, &output, Some(&time)), answer);
    }

    /// Nothing appears and nothing vanishes: the quantity that starts is what the last steps have, what was lost on the way
    /// and what stopped at a loop's limit.
    #[test]
    fn a_runnable_flow_keeps_its_quantity(
        flow in flow(),
        passes in prop::option::of(1i64..13),
        hundredths in 0u32..10_000_000,
        (start, time) in any_time(),
    ) {
        let mut graph = Drawing::of(&flow);
        if let Some(passes) = passes {
            graph["loopPasses"] = json!(passes);
        }
        let check = validate(&Graph::from_json(&graph), &units());
        prop_assert_eq!(&check["errors"], &json!(0), "{}", check);
        let runtime = match RunGraph::read(&published(&graph, 3)) {
            Ok(runtime) => runtime,
            Err(refusal) => return Err(TestCaseError::fail(refusal.message)),
        };
        let quantity = number(&format!("{}.{:02}", hundredths / 100, hundredths % 100));
        let answer = try_flow(&runtime, &json!({"quantity": quantity, "unit": "kg"}), Some(&time));
        well_formed(&graph, &runtime, &answer)?;
        prop_assert_eq!(&answer["status"], &json!("finished"));
        times_go_forward(&answer, start)?;

        let leads_on: BTreeSet<&str> = graph["connections"].as_array().expect("connections").iter()
            .map(|connection| connection["fromProcessId"].as_str().expect("an id")).collect();
        let mut total = Decimal::zero();
        for step in answer["steps"].as_array().expect("steps") {
            if !leads_on.contains(step["nodeId"].as_str().expect("an id")) {
                total = total.add(&decimal(&step["output"]["quantity"]));
            }
        }
        for event in answer["events"].as_array().expect("events") {
            match event["type"].as_str() {
                Some("transfer_loss") => total = total.add(&decimal(&event["payload"]["lost"])),
                Some("connection_filtered") if event["payload"]["reason"] == "loop_limit" => {
                    total = total.add(&decimal(&event["payload"]["quantity"]));
                }
                _ => {}
            }
        }
        prop_assert!(total.compare(&decimal(&quantity)).is_eq(), "{} of {}", total.plain(), quantity);
    }

    /// Only what has an effect outside and can come round again is warned about, once each, in the order drawn.
    #[test]
    fn external_executors_on_loops_are_warned_about(flow in flow(), external in prop::collection::vec(any::<bool>(), 64)) {
        let mut graph = Drawing::of(&flow);
        let nodes: Vec<String> = graph["processes"].as_array().expect("processes").iter()
            .map(|process| process["processId"].as_str().expect("an id").to_string()).collect();
        let has_effect = |index: usize| external[index % external.len()];
        graph["nodeExecutors"] = nodes.iter().enumerate().rev().map(|(index, node)| {
            json!({"processId": node, "sideEffects": if has_effect(index) { "EXTERNAL" } else { "NONE" }})
        }).collect();
        let runtime = RunGraph::read(&published(&graph, 3)).expect("a runnable flow reads");
        let expected: Vec<&str> = nodes.iter().enumerate()
            .filter(|(index, node)| has_effect(*index) && runtime.on_loop(node))
            .map(|(_, node)| node.as_str()).collect();
        let answer = validate(&Graph::from_json(&graph), &units());
        let warned: Vec<&str> = answer["issues"].as_array().expect("issues").iter()
            .filter(|issue| issue["code"] == "EXTERNAL_ON_LOOP")
            .map(|issue| issue["processId"].as_str().expect("an id")).collect();
        prop_assert_eq!(warned, expected);
    }

    /// The limit is a whole number of at least 1 that fits a Java int, or not there.
    #[test]
    fn a_pass_limit_is_read_or_refused(passes in prop_oneof![
        any_json(), any::<i64>().prop_map(Json::from), (-2i64..20).prop_map(Json::from), Just(json!(i64::from(i32::MAX) + 1)),
    ]) {
        let graph = json!({"processes": [{"processId": "a"}], "connections": [], "loopPasses": passes});
        let wanted = match &passes {
            Json::Null => Some(MAX_PASSES as i64),
            passes => passes.as_i64().filter(|passes| (1..=i64::from(i32::MAX)).contains(passes)),
        };
        let mut revision = published(&graph, 3);
        revision["processIos"] = json!([]);
        match (RunGraph::read(&revision), wanted) {
            (Ok(runtime), Some(wanted)) => prop_assert_eq!(runtime.loop_passes() as i64, wanted),
            (Err(refusal), None) => prop_assert_eq!(refusal.message, "Published revision has an invalid loopPasses."),
            (read, _) => return Err(TestCaseError::fail(format!("{passes}: {:?}", read.map(|runtime| runtime.loop_passes())))),
        }
    }

    #[test]
    fn any_revision_reads_or_is_refused(revision in any_json(), graph in any_graph(), input in any_json(), time in any_json()) {
        prop_assert!(RunGraph::read(&revision).is_err());
        if let Ok(runtime) = RunGraph::read(&published(&graph, 3)) {
            walk(&runtime, &input);
            try_flow(&runtime, &input, Some(&time));
        }
    }

    /// A delay in working time ends when that much of the stretches has passed; where they hold less, all time counts.
    /// The next step then starts in working time, or at once when no stretch is left.
    #[test]
    fn a_working_delay_counts_the_stretches((start, time) in any_time(), hundredths in 1i128..60_000_000) {
        let graph = json!({"processes": [{"processId": "a"}, {"processId": "b"}], "ports": [], "connections": [
            {"connectionId": "c", "fromProcessId": "a", "toProcessId": "b", "delayBasis": "working",
             "delayTimeSec": number(&format!("{}.{:02}", hundredths / 100, hundredths % 100))}]});
        let runtime = RunGraph::read(&published(&graph, 3)).expect("a line reads");
        let answer = try_flow(&runtime, &json!({}), Some(&time));
        let at = |name: &str| DateTime::parse(answer["times"][1][name].as_str().expect("a time")).expect("a time").instant();
        let stretches: Vec<(i128, i128)> = time["stretches"].as_array().expect("a list").iter().map(|pair| {
            let end = |index: usize| DateTime::parse(pair[index].as_str().expect("a time")).expect("a time").instant();
            (end(0), end(1))
        }).collect();
        let worked = |until: i128| -> i128 {
            stretches.iter().map(|(from, to)| ((*to).min(until) - (*from).max(start.instant())).max(0)).sum()
        };
        let delay = hundredths * 10_000_000;
        let ready = at("readyAt");
        if worked(i128::MAX) >= delay {
            // The time is cut to a microsecond, so it may fall short by less than one.
            prop_assert!((0..1_000).contains(&(delay - worked(ready))), "{}", answer["times"]);
        } else {
            prop_assert_eq!(ready, start.plus_nanos(delay).truncated_to_micros().instant());
        }
        let scheduled = at("scheduledAt");
        let next = stretches.iter().find(|(_, to)| *to > ready).map_or(ready, |(from, _)| (*from).max(ready));
        prop_assert_eq!(scheduled, DateTime::from_instant(next, 0).truncated_to_micros().instant());
        prop_assert_eq!(answer["times"][1].get("held").is_some(), next != ready);
    }

    #[test]
    fn times_read_back(time in instant()) {
        prop_assert_eq!(DateTime::parse(&time.format()), Some(time));
        prop_assert!(time.truncated_to_micros().instant() <= time.instant());
        prop_assert!(time.instant() - time.truncated_to_micros().instant() < 1_000);
    }

    #[test]
    fn any_text_is_a_time_or_not(text in prop_oneof![
        any::<String>(),
        "[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}(:[0-9]{2}(\\.[0-9]{0,10})?)?(Z|[-+][0-9]{2}:[0-9]{2}(:[0-9]{2})?)?",
        "[-0-9:TZ.+é]{0,30}",
    ]) {
        if let Some(time) = DateTime::parse(&text) {
            time.format();
        }
    }
}
