//! The flow check's timing, kept per version in `BENCHMARKS.md` (FlowMat `docs/operations/performance-baseline.md` §8).
//! The same work as the Java line of FlowMat's `FlowKernelChicoryBenchmarkTest`: every graph of
//! `fixtures/validation.json`, read once, then `validate()` timed one check at a time, 20 rounds to warm up and 30
//! measured. Each check's answer must still be Java's. Prints the median and p95 (nearest rank) of one check as JSON.
//! Run with `cargo run --release --example bench`.

use std::time::Instant;

use flowmat_flow_kernel::{Graph, Units, validate};
use serde_json::Value as Json;

const WARM_UP_ROUNDS: usize = 20;
const MEASURED_ROUNDS: usize = 30;

/// The value at `percent` by nearest rank, as the Java benchmark takes it.
fn percentile(sorted: &[u128], percent: usize) -> u128 {
    let rank = (percent * sorted.len()).div_ceil(100).max(1);
    sorted[rank.min(sorted.len()) - 1]
}

fn main() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/validation.json");
    let file: Json = serde_json::from_str(&std::fs::read_to_string(path).expect("validation.json")).expect("JSON");
    let units = Units::from_json(&file["context"]["knownUnits"]);
    let cases = file["cases"].as_array().expect("cases");
    let graphs: Vec<Graph> = cases.iter().map(|case| Graph::from_json(&case["graph"])).collect();
    for (graph, case) in graphs.iter().zip(cases) {
        assert_eq!(
            validate(graph, &units),
            case["expected"],
            "{} differs from Java",
            case["id"]
        );
    }

    for _ in 0..WARM_UP_ROUNDS {
        for graph in &graphs {
            std::hint::black_box(validate(std::hint::black_box(graph), &units));
        }
    }
    let mut sample = Vec::with_capacity(graphs.len() * MEASURED_ROUNDS);
    for _ in 0..MEASURED_ROUNDS {
        for graph in &graphs {
            let started = Instant::now();
            std::hint::black_box(validate(std::hint::black_box(graph), &units));
            sample.push(started.elapsed().as_nanos());
        }
    }
    sample.sort_unstable();

    let report = serde_json::json!({
        "implementation": concat!("rust ", env!("CARGO_PKG_RUST_VERSION"), ", release build"),
        "graphs": graphs.len(),
        "checks": sample.len(),
        "medianNanos": percentile(&sample, 50) as u64,
        "p95Nanos": percentile(&sample, 95) as u64,
    });
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
}
