//! What must hold for every source and snapshot, not only for the ones in `fixtures/`: no input stops the checker, an
//! error points into the source, and a condition written by the grammar means what its tree says.
//!
//! `PROPTEST_CASES` sets how many inputs each property tries. A failing one is kept in `properties.proptest-regressions`
//! next to this file and tried first from then on.

use std::cmp::Ordering;

use flowmat_condition::{Condition, Decimal, MAX_LENGTH, Values};
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;
use serde_json::{Map, Value as Json, json};

#[path = "java_cases/conditions.rs"]
mod java_cases;

fn config() -> ProptestConfig {
    ProptestConfig {
        failure_persistence: Some(Box::new(FileFailurePersistence::WithSource("proptest-regressions"))),
        ..ProptestConfig::default()
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Sources

/// Pieces of the language and its near misses, so that random sources get past the first token.
fn soup() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        8 => prop::sample::select(vec![
            "quantity", "unit", "item", "attrs.a", "attrs.", "attrs", "and", "or", "not", "true", "false", "(", ")", "=",
            "!=", "<", "<=", ">", ">=", "==", "!", "'", "'kg'", "'\\''", "'\\n'", "\\", "-", "1", "-2.50", "3.", ".5",
            "٣", "\u{1c}", "\u{a0}", "😀", "#",
        ]).prop_map(str::to_string),
        1 => any::<char>().prop_map(String::from),
    ];
    (
        prop_oneof![
            prop::collection::vec(piece.clone(), 0..5),
            prop::collection::vec(piece, 0..60)
        ],
        prop::sample::select(vec!["", " "]),
    )
        .prop_map(|(pieces, between)| pieces.join(between))
}

fn any_source() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => soup(),
        1 => any::<String>(),
        1 => (soup(), 1usize..40).prop_map(|(source, times)| source.repeat(times)),
    ]
}

/// Any JSON a host could pass as a snapshot, with the fields a condition reads more likely than others.
fn any_json() -> impl Strategy<Value = Json> {
    let leaf = prop_oneof![
        Just(Json::Null),
        any::<bool>().prop_map(Json::from),
        any::<i64>().prop_map(Json::from),
        number_text().prop_map(|text| serde_json::from_str(&text).expect("a JSON number")),
        any::<String>().prop_map(Json::from),
    ];
    let key = prop_oneof![
        4 => prop::sample::select(vec!["quantity", "unit", "item", "attrs", "a"]).prop_map(str::to_string),
        1 => any::<String>(),
    ];
    leaf.prop_recursive(3, 24, 6, move |inner| {
        prop_oneof![
            1 => prop::collection::vec(inner.clone(), 0..4).prop_map(Json::from),
            3 => prop::collection::vec((key.clone(), inner), 0..6)
                .prop_map(|entries| Json::Object(entries.into_iter().collect::<Map<_, _>>())),
        ]
    })
}

/// A JSON number, up to the largest exponents a Java `int` scale holds and past them.
fn number_text() -> impl Strategy<Value = String> {
    let exponent = prop_oneof![
        4 => Just(None),
        3 => (-400i64..400).prop_map(Some),
        1 => prop::sample::select(vec![i64::MIN, -2_147_483_649, -2_147_483_648, 2_147_483_647, 2_147_483_648, i64::MAX])
            .prop_map(Some),
    ];
    ("-?(0|[1-9][0-9]{0,30})(\\.[0-9]{1,30})?", exponent).prop_map(|(digits, exponent)| match exponent {
        None => digits,
        Some(exponent) => format!("{digits}e{exponent}"),
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// Conditions with a known meaning

#[derive(Debug, Clone)]
enum Expr {
    Or(Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Compare(Operand, &'static str, Operand),
}

#[derive(Debug, Clone)]
enum Operand {
    Literal(Known),
    Quantity,
    Unit,
    Item,
    Attribute(&'static str),
}

/// A number is hundredths, so that comparing is integer comparing.
#[derive(Debug, Clone, PartialEq)]
enum Known {
    Hundredths(i64),
    Text(String),
    Bool(bool),
    Absent,
}

impl Known {
    fn json(&self) -> Json {
        match self {
            Known::Hundredths(value) => serde_json::from_str(&hundredths(*value)).expect("a JSON number"),
            Known::Text(text) => json!(text),
            Known::Bool(flag) => json!(flag),
            Known::Absent => Json::Null,
        }
    }
}

fn hundredths(value: i64) -> String {
    let sign = if value < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", value.unsigned_abs() / 100, value.unsigned_abs() % 100)
}

fn known() -> impl Strategy<Value = Known> {
    prop_oneof![
        3 => (-300i64..300).prop_map(Known::Hundredths),
        // Above U+FFFF Java's order is not the code points' order; a quote and a backslash need escaping.
        3 => prop::sample::select(vec!["", "kg", "'", "a'b\\", "\u{ff5e}", "\u{ff5e}", "😀", "😀"])
            .prop_map(|text| Known::Text(text.into())),
        2 => any::<bool>().prop_map(Known::Bool),
    ]
}

fn operand() -> impl Strategy<Value = Operand> {
    prop_oneof![
        3 => known().prop_map(Operand::Literal),
        2 => Just(Operand::Quantity),
        1 => Just(Operand::Unit),
        1 => Just(Operand::Item),
        2 => prop::sample::select(vec!["a", "b_2", "_c"]).prop_map(Operand::Attribute),
    ]
}

fn expr() -> impl Strategy<Value = Expr> {
    let operator = prop::sample::select(vec!["=", "!=", "<", "<=", ">", ">="]);
    let compare =
        (operand(), operator, operand()).prop_map(|(left, operator, right)| Expr::Compare(left, operator, right));
    compare.prop_recursive(5, 12, 2, |inner| {
        prop_oneof![
            (inner.clone(), inner.clone()).prop_map(|(left, right)| Expr::Or(Box::new(left), Box::new(right))),
            (inner.clone(), inner.clone()).prop_map(|(left, right)| Expr::And(Box::new(left), Box::new(right))),
            inner.prop_map(|child| Expr::Not(Box::new(child))),
        ]
    })
}

#[derive(Debug, Clone)]
struct Fields {
    quantity: Known,
    unit: Known,
    item: Known,
    attrs: Vec<(&'static str, Known)>,
}

fn fields() -> impl Strategy<Value = Fields> {
    let field = || prop_oneof![4 => known(), 1 => Just(Known::Absent)];
    (field(), field(), field(), field(), field()).prop_map(|(quantity, unit, item, a, b)| Fields {
        quantity,
        unit,
        item,
        attrs: vec![("a", a), ("b_2", b)],
    })
}

impl Fields {
    fn snapshot(&self) -> Json {
        let attrs: Map<String, Json> = self
            .attrs
            .iter()
            .map(|(name, value)| (name.to_string(), value.json()))
            .collect();
        json!({"quantity": self.quantity.json(), "unit": self.unit.json(), "item": self.item.json(), "attrs": attrs})
    }
}

impl Operand {
    fn write(&self) -> String {
        match self {
            Operand::Literal(Known::Hundredths(value)) => hundredths(*value),
            Operand::Literal(Known::Text(text)) => format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'")),
            Operand::Literal(Known::Bool(flag)) => flag.to_string(),
            Operand::Literal(Known::Absent) => unreachable!("no literal for a missing value"),
            Operand::Quantity => "quantity".into(),
            Operand::Unit => "unit".into(),
            Operand::Item => "item".into(),
            Operand::Attribute(name) => format!("attrs.{name}"),
        }
    }

    fn value(&self, fields: &Fields) -> Known {
        match self {
            Operand::Literal(value) => value.clone(),
            Operand::Quantity => fields.quantity.clone(),
            Operand::Unit => fields.unit.clone(),
            Operand::Item => fields.item.clone(),
            Operand::Attribute(name) => fields
                .attrs
                .iter()
                .find(|(known, _)| known == name)
                .map_or(Known::Absent, |(_, value)| value.clone()),
        }
    }
}

impl Expr {
    /// With only the parentheses the precedence needs: `or` below `and` below `not`, both joins to the left.
    fn write(&self, gap: &str) -> String {
        let group = |child: &Expr, needed: bool| {
            let text = child.write(gap);
            if needed { format!("({gap}{text}{gap})") } else { text }
        };
        match self {
            Expr::Or(left, right) => {
                let right_group = matches!(**right, Expr::Or(..));
                format!("{}{gap}or{gap}{}", group(left, false), group(right, right_group))
            }
            Expr::And(left, right) => {
                let left_group = matches!(**left, Expr::Or(..));
                let right_group = matches!(**right, Expr::Or(..) | Expr::And(..));
                format!("{}{gap}and{gap}{}", group(left, left_group), group(right, right_group))
            }
            Expr::Not(child) => format!(
                "not{gap}{}",
                group(child, matches!(**child, Expr::Or(..) | Expr::And(..)))
            ),
            Expr::Compare(left, operator, right) => format!("{}{operator}{}", left.write(), right.write()),
        }
    }

    fn holds(&self, fields: &Fields) -> bool {
        match self {
            Expr::Or(left, right) => left.holds(fields) || right.holds(fields),
            Expr::And(left, right) => left.holds(fields) && right.holds(fields),
            Expr::Not(child) => !child.holds(fields),
            Expr::Compare(left, operator, right) => {
                let order = match (left.value(fields), right.value(fields)) {
                    (Known::Hundredths(left), Known::Hundredths(right)) => left.cmp(&right),
                    (Known::Text(left), Known::Text(right)) => left
                        .encode_utf16()
                        .collect::<Vec<_>>()
                        .cmp(&right.encode_utf16().collect()),
                    (Known::Bool(left), Known::Bool(right)) if matches!(*operator, "=" | "!=") => left.cmp(&right),
                    _ => return false,
                };
                match *operator {
                    "=" => order == Ordering::Equal,
                    "!=" => order != Ordering::Equal,
                    "<" => order == Ordering::Less,
                    "<=" => order != Ordering::Greater,
                    ">" => order == Ordering::Greater,
                    _ => order != Ordering::Less,
                }
            }
        }
    }
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn any_source_compiles_or_says_where_it_is_wrong(source in any_source(), snapshot in any_json()) {
        let length = source.encode_utf16().count();
        match Condition::compile(&source) {
            Ok(condition) => {
                prop_assert!(length <= MAX_LENGTH);
                let values = Values::from_snapshot(&snapshot);
                prop_assert_eq!(condition.evaluate(&values), condition.evaluate(&values));
            }
            // One past the end is where something is missing.
            Err(error) => {
                prop_assert!((1..=length + 1).contains(&error.position), "{} in {length} units", error);
                prop_assert!(length <= MAX_LENGTH || error.position == 1 || error.position == MAX_LENGTH + 1);
                prop_assert_eq!(Condition::compile(&source).unwrap_err(), error);
            }
        }
    }

    #[test]
    fn a_condition_means_what_its_tree_says(
        expr in expr(),
        fields in fields(),
        gap in prop::sample::select(vec![" ", "  ", "\t", "\u{1c}", "\u{3000}\n"]),
    ) {
        let source = expr.write(gap);
        prop_assume!(source.encode_utf16().count() <= MAX_LENGTH);
        let condition = match Condition::compile(&source) {
            Ok(condition) => condition,
            Err(error) => return Err(TestCaseError::fail(format!("{source}: {error}"))),
        };
        let values = Values::from_snapshot(&fields.snapshot());
        prop_assert_eq!(condition.evaluate(&values), expr.holds(&fields), "{}", source);
        // The names it reads are the names in it, and all of them declared is enough.
        let names = condition.attribute_references();
        let written = names.iter().all(|name| source.contains(&format!("attrs.{name}")));
        prop_assert!(written);
        prop_assert!(condition.require_declared_attributes(&names.into_iter().collect()).is_ok());
    }

    #[test]
    fn nesting_as_deep_as_a_source_can_be_does_not_overflow(
        opens in prop::collection::vec(prop::sample::select(vec!["(", "not ", "not("]), 0..500),
        close in any::<bool>(),
    ) {
        let source = opens.concat() + "1=1" + &")".repeat(if close { opens.concat().matches('(').count() } else { 0 });
        let nots = opens.iter().filter(|open| open.starts_with("not")).count();
        let balanced = close || !opens.concat().contains('(');
        match Condition::compile(&source) {
            Ok(condition) => {
                prop_assert!(balanced);
                prop_assert_eq!(condition.evaluate(&Values::default()), nots % 2 == 0);
            }
            Err(_) => prop_assert!(!balanced || source.len() > MAX_LENGTH),
        }
    }

    /// Equality and order are by value: against integers, whatever the scale each number is written with.
    #[test]
    fn decimals_order_by_value(left in -10_000i64..10_000, right in -10_000i64..10_000, zeros in 0usize..20, shift in 0i64..300) {
        let plain = |value: i64| Decimal::parse(&hundredths(value)).expect("a number");
        let padded = Decimal::parse(&format!("{}{}", hundredths(right), "0".repeat(zeros))).expect("a number");
        let shifted = Decimal::parse(&format!("{right}{}e-{}", "0".repeat(shift as usize), shift + 2)).expect("a number");
        prop_assert_eq!(plain(left).cmp(&padded), left.cmp(&right));
        prop_assert_eq!(plain(left).cmp(&shifted), left.cmp(&right));
        prop_assert_eq!(plain(left) == shifted, left == right);
    }

    #[test]
    fn any_numbers_have_one_order(first in number_text(), second in number_text(), third in number_text()) {
        let read = [&first, &second, &third].map(|text| Decimal::parse(text));
        if let [Some(first), Some(second), Some(third)] = read {
            prop_assert_eq!(first.cmp(&second), second.cmp(&first).reverse());
            prop_assert_eq!(first == second, first.cmp(&second) == Ordering::Equal);
            if first <= second && second <= third {
                prop_assert!(first <= third);
            }
        }
    }

    #[test]
    fn any_text_is_a_number_or_not(text in prop_oneof![any::<String>(), "[-+.eE0-9٣]{0,40}"]) {
        prop_assert_eq!(Decimal::parse(&text), Decimal::parse(&text));
    }
}
