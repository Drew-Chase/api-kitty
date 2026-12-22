use std::cmp::Ordering;

use serde_json::{Number, Value};

use super::session::Session;
use crate::format;
use crate::json::{compare_numbers, exact_integer};

const MULTIPLE_TOLERANCE: f64 = 1e-9;

struct Bound {
    keyword: &'static str,
    exclusive_keyword: &'static str,
    outside: Ordering,
    inclusive_wording: &'static str,
    exclusive_wording: &'static str,
}

const BOUNDS: [Bound; 2] = [
    Bound {
        keyword: "minimum",
        exclusive_keyword: "exclusiveMinimum",
        outside: Ordering::Less,
        inclusive_wording: "at least",
        exclusive_wording: "greater than",
    },
    Bound {
        keyword: "maximum",
        exclusive_keyword: "exclusiveMaximum",
        outside: Ordering::Greater,
        inclusive_wording: "at most",
        exclusive_wording: "less than",
    },
];

impl Session<'_> {
    pub(super) fn check_number(&mut self, schema: &Value, number: &Number) {
        for bound in BOUNDS {
            self.check_bound(schema, number, &bound);
        }
        if let Some(Value::Number(step)) = schema.get("multipleOf")
            && !is_multiple(number, step)
        {
            self.report(format!("should be a multiple of {step}, but is {number}"));
        }
        if let Some(name) = schema.get("format").and_then(Value::as_str)
            && !format::number_matches(name, number)
        {
            self.report(format!("does not fit in {name}: {number}"));
        }
    }

    fn check_bound(&mut self, schema: &Value, number: &Number, bound: &Bound) {
        let exclusive = schema.get(bound.exclusive_keyword);
        if let Some(Value::Number(limit)) = schema.get(bound.keyword) {
            let order = compare_numbers(number, limit);
            let is_exclusive = exclusive == Some(&Value::Bool(true));
            if order == Some(bound.outside) || (is_exclusive && order == Some(Ordering::Equal)) {
                let wording = if is_exclusive {
                    bound.exclusive_wording
                } else {
                    bound.inclusive_wording
                };
                self.report(format!("should be {wording} {limit}, but is {number}"));
            }
        }
        if let Some(Value::Number(limit)) = exclusive {
            let order = compare_numbers(number, limit);
            if order == Some(bound.outside) || order == Some(Ordering::Equal) {
                let wording = bound.exclusive_wording;
                self.report(format!("should be {wording} {limit}, but is {number}"));
            }
        }
    }
}

fn is_multiple(number: &Number, step: &Number) -> bool {
    if let (Some(number), Some(step)) = (exact_integer(number), exact_integer(step)) {
        return step <= 0 || number % step == 0;
    }
    let (Some(number), Some(step)) = (number.as_f64(), step.as_f64()) else {
        return true;
    };
    let quotient = number / step;
    step <= 0.0
        || !quotient.is_finite()
        || (quotient - quotient.round()).abs() <= MULTIPLE_TOLERANCE * quotient.abs().max(1.0)
}

#[cfg(test)]
#[path = "../../tests/validate/numbers.rs"]
mod tests;
