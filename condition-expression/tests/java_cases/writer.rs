//! Where the comparison with Java gets its inputs: made by the property tests' own strategies from a fixed seed, one JSON
//! object a line with this side's answer. `scripts/java-cases.sh` runs it; FlowMat's tests read the files.

use std::env;
use std::fs;

use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use serde_json::Value as Json;

fn setting(name: &str) -> Option<u64> {
    let text = env::var(name).ok()?;
    Some(text.parse().unwrap_or_else(|_| panic!("{name}={text} is not a number")))
}

/// Writes `JAVA_CASES_COUNT` cases to `<JAVA_CASES_DIR>/<name>.jsonl`. `case` answers one input, or `None` to try another.
///
/// Numbers such as `1e999999999` are left out unless `JAVA_CASES_FAR` is 1: most of them stop Java's reader, and what is
/// left differs in the ways `flow-kernel/README.md` lists.
pub fn write<S: Strategy>(name: &str, strategy: S, mut case: impl FnMut(u64, S::Value) -> Option<Json>) {
    let directory = env::var("JAVA_CASES_DIR").expect("run scripts/java-cases.sh");
    let (seed, count) = (
        setting("JAVA_CASES_SEED").unwrap_or(1),
        setting("JAVA_CASES_COUNT").unwrap_or(5_000),
    );
    let far = setting("JAVA_CASES_FAR") == Some(1);
    // Each file has its own stream, so adding one leaves the others' cases as they were.
    let mut bytes = [0; 32];
    bytes[..8].copy_from_slice(&seed.to_le_bytes());
    for (at, byte) in name.bytes().enumerate() {
        bytes[8 + at % 24] ^= byte;
    }
    let mut runner = TestRunner::new_with_rng(Config::default(), TestRng::from_seed(RngAlgorithm::ChaCha, &bytes));
    let mut lines = String::new();
    let mut written = 0;
    while written < count {
        let input = strategy.new_tree(&mut runner).expect("an input").current();
        let Some(line) = case(written, input).map(|case| case.to_string()) else {
            continue;
        };
        if !far && has_far_number(&line) {
            continue;
        }
        lines.push_str(&line);
        lines.push('\n');
        written += 1;
    }
    fs::write(format!("{directory}/{name}.jsonl"), lines).expect("the file can be written");
}

/// An exponent of five digits or more after a digit, in a number or in text that is read as one.
fn has_far_number(line: &str) -> bool {
    let bytes = line.as_bytes();
    (1..bytes.len()).any(|at| {
        let exponent = bytes[at..]
            .strip_prefix(b"e")
            .or_else(|| bytes[at..].strip_prefix(b"E"));
        exponent.is_some_and(|rest| {
            let digits = match rest {
                [b'+' | b'-', digits @ ..] => digits,
                digits => digits,
            };
            bytes[at - 1].is_ascii_digit() && digits.iter().take_while(|byte| byte.is_ascii_digit()).count() >= 5
        })
    })
}
