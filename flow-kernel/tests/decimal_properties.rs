//! The kernel's `Decimal` against integers: the value and the scale each operation leaves are `BigDecimal`'s.
//!
//! `PROPTEST_CASES` sets how many inputs each property tries. A failing one is kept in
//! `decimal_properties.proptest-regressions` next to this file and tried first from then on.

use std::cmp::Ordering;

use flowmat_flow_kernel::decimal::Decimal;
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

#[path = "java_cases/decimals.rs"]
mod java_cases;

fn config() -> ProptestConfig {
    ProptestConfig {
        failure_persistence: Some(Box::new(FileFailurePersistence::WithSource("proptest-regressions"))),
        ..ProptestConfig::default()
    }
}

/// `unscaled × 10^-scale`, small enough that every result fits an `i128`.
fn exact() -> impl Strategy<Value = (i128, i64)> {
    let unscaled = prop_oneof![
        1 => Just(0i64),
        3 => -200i64..200,
        3 => -1_000_000_000_000i64..1_000_000_000_000,
        // Runs of nines and fives carry through every place.
        1 => (prop::sample::select(vec!['9', '5']), 1usize..12, any::<bool>()).prop_map(|(digit, length, negative)| {
            let value: i64 = String::from_iter(std::iter::repeat_n(digit, length)).parse().expect("digits");
            if negative { -value } else { value }
        }),
    ];
    (unscaled.prop_map(i128::from), -5i64..9)
}

fn decimal((unscaled, scale): (i128, i64)) -> Decimal {
    Decimal::parse(&format!("{unscaled}e{}", -scale)).expect("a number")
}

fn power(places: i64) -> i128 {
    10i128.pow(places as u32)
}

/// The unscaled value at a scale at least as large.
fn at((unscaled, scale): (i128, i64), wanted: i64) -> i128 {
    unscaled * power(wanted - scale)
}

/// A number of any length, as JSON writes one.
fn long() -> impl Strategy<Value = Decimal> {
    (
        "-?(0|[1-9][0-9]{0,60})(\\.[0-9]{1,60})?",
        prop::option::of(-300i64..300),
    )
        .prop_map(|(digits, exponent)| {
            let text = exponent.map_or(digits.clone(), |exponent| format!("{digits}E{exponent}"));
            Decimal::parse(&text).expect("a number")
        })
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn arithmetic_keeps_the_value_and_the_scale(left in exact(), right in exact()) {
        let scale = left.1.max(right.1);
        prop_assert_eq!(decimal(left).add(&decimal(right)), decimal((at(left, scale) + at(right, scale), scale)));
        prop_assert_eq!(decimal(left).subtract(&decimal(right)), decimal((at(left, scale) - at(right, scale), scale)));
        prop_assert_eq!(decimal(left).multiply(&decimal(right)), decimal((left.0 * right.0, left.1 + right.1)));
        prop_assert_eq!(decimal(left).compare(&decimal(right)), at(left, scale).cmp(&at(right, scale)));
        prop_assert_eq!(decimal(left).negate(), decimal((-left.0, left.1)));
    }

    /// Half away from zero, and exactly the scale asked for.
    #[test]
    fn rounding_is_half_up(number in exact(), scale in -6i64..10) {
        let expected = if scale >= number.1 {
            at(number, scale)
        } else {
            let unit = power(number.1 - scale);
            let whole = (number.0.abs() + unit / 2) / unit;
            if number.0 < 0 { -whole } else { whole }
        };
        prop_assert_eq!(decimal(number).set_scale_half_up(scale), decimal((expected, scale)));
        prop_assert_eq!(decimal(number).percent_of(scale), decimal((number.0, number.1 + 2)).set_scale_half_up(scale));
    }

    #[test]
    fn the_point_moves_by_whole_places(number in exact(), places in 0i64..12) {
        let moved = decimal(number).move_point_left(places);
        prop_assert!(moved.compare(&decimal((number.0, number.1 + places))).is_eq());
        prop_assert_eq!(moved.scale(), (number.1 + places).max(0));
        let shift = places - number.1;
        let whole = if shift >= 0 { number.0 * power(shift) } else { number.0 / power(-shift) };
        prop_assert_eq!(decimal(number).whole_after_moving_right(places), whole);
    }

    #[test]
    fn integers_are_themselves(value in any::<i64>()) {
        prop_assert_eq!(Decimal::from_int(value).to_plain_string(), value.to_string());
        prop_assert_eq!(Decimal::from_int(value), Decimal::parse(&value.to_string()).expect("a number"));
    }

    #[test]
    fn the_laws_hold_at_any_length(a in long(), b in long(), c in long()) {
        prop_assert_eq!(a.add(&b), b.add(&a));
        prop_assert_eq!(a.add(&b).add(&c), a.add(&b.add(&c)));
        prop_assert_eq!(a.multiply(&b), b.multiply(&a));
        prop_assert_eq!(a.multiply(&b).multiply(&c), a.multiply(&b.multiply(&c)));
        prop_assert!(a.add(&b).subtract(&b).compare(&a).is_eq());
        prop_assert!(a.multiply(&b.add(&c)).compare(&a.multiply(&b).add(&a.multiply(&c))).is_eq());
        prop_assert_eq!(a.compare(&b), b.compare(&a).reverse());
        prop_assert_eq!(a.compare(&b) as i32, i32::from(a.subtract(&b).signum()));
        if a.compare(&b) != Ordering::Greater && b.compare(&c) != Ordering::Greater {
            prop_assert!(a.compare(&c) != Ordering::Greater);
        }
    }

    /// Any scale a Java `int` holds is ordered and written at once, however many places it stands for.
    #[test]
    fn far_scales_have_one_order(
        a in (-99i64..99, any::<i32>()), b in (-99i64..99, any::<i32>()), near in -3i64..3,
    ) {
        let read = |unscaled: i64, exponent: i64| Decimal::parse(&format!("{unscaled}e{exponent}"));
        let exponents = (i64::from(a.1), i64::from(b.1));
        for other in [exponents.1, exponents.0 + near] {
            let (Some(left), Some(right)) = (read(a.0, exponents.0), read(b.0, other)) else { continue };
            prop_assert_eq!(left.compare(&right), right.compare(&left).reverse());
            let gap = exponents.0 - other;
            let expected = if gap.abs() <= 3 {
                at((a.0.into(), -exponents.0), (-exponents.0).max(-other)).cmp(&at((b.0.into(), -other), (-exponents.0).max(-other)))
            } else if a.0 == 0 || b.0 == 0 || (a.0 < 0) != (b.0 < 0) {
                a.0.signum().cmp(&b.0.signum())
            } else {
                let size = gap.cmp(&0);
                if a.0 < 0 { size.reverse() } else { size }
            };
            prop_assert_eq!(left.compare(&right), expected);
            let written = Decimal::parse(&left.to_plain_string()).expect("a number");
            prop_assert!(written.compare(&left).is_eq());
        }
    }

    /// Written plain and read back: the same number, and the same scale unless it was negative, which plain text cannot say.
    #[test]
    fn text_reads_back(number in long()) {
        let plain = number.to_plain_string();
        prop_assert!(!plain.contains(['e', 'E']));
        let read = Decimal::parse(&plain).expect("plain text is a number");
        prop_assert!(read.compare(&number).is_eq());
        prop_assert_eq!(read.scale(), number.scale().max(0));
        prop_assert_eq!(number.to_json().to_string(), plain);
        let stripped = number.strip_trailing_zeros();
        prop_assert!(stripped.compare(&number).is_eq());
        prop_assert_eq!(stripped.strip_trailing_zeros(), stripped.clone());
        prop_assert_eq!(Decimal::parse(&number.plain()).expect("a number").strip_trailing_zeros(), stripped);
    }

    #[test]
    fn any_text_is_a_number_or_not(text in prop_oneof![any::<String>(), "[-+.0-9]{0,40}([eE][-+]?[0-9]{0,3})?"]) {
        if let Some(number) = Decimal::parse(&text) {
            prop_assert!(Decimal::parse(&number.to_plain_string()).expect("a number").compare(&number).is_eq());
        }
    }
}
