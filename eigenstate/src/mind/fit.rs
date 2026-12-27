//! Observations and laws: the evidence side of hypothesis fitting (S2).
//!
//! A law is a claim `target = constant * input_1^e_1 * ... * input_n^e_n` with
//! integer exponents. The `.es` library proposes claims, and the user may state
//! one with `claim`. Either way the gate in `engine.rs` decides, using
//! `check_law` below. A claim is admitted only if (1) the dimensions balance,
//! (2) the constant is positive and finite, and (3) every observation that
//! measures all of the claim's variables agrees with it within TOLERANCE. The
//! tolerance is kernel policy, so a library cannot loosen it.
//!
//! Observed values must be strictly positive. A power law has no meaningful
//! value at zero, and positivity keeps every division in the fit well defined.

use std::collections::BTreeMap;

use super::units::{dims_text, format_number, Dims};

/// Largest relative disagreement between a law and an observation, as a fraction.
pub const TOLERANCE: f64 = 0.01;

/// Fewest observations that may admit a law. With one observation the constant
/// is read from it and nothing checks it. With two, one agreement is a single
/// coincidence away from a wrong law. Three give two independent checks.
pub const MIN_EVIDENCE: usize = 3;

/// True for a value that can enter a power law: finite and above zero.
pub fn is_positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

#[derive(Clone, Debug)]
pub struct Measured {
    pub number: f64,
    pub unit_text: String,
    pub si: f64,
    pub dims: Dims,
}

#[derive(Clone, Debug)]
pub struct Observation {
    pub provenance: String,
    pub values: BTreeMap<String, Measured>,
}

impl Observation {
    /// True when both observations record the same quantities with the same SI
    /// values and dimensions. Used to tell a repeated statement from a revision.
    pub fn same_values(&self, other: &Observation) -> bool {
        self.values.len() == other.values.len()
            && self.values.iter().all(|(var, measured)| {
                other.values.get(var).is_some_and(|theirs| {
                    theirs.si.to_bits() == measured.si.to_bits() && theirs.dims == measured.dims
                })
            })
    }
}

#[derive(Clone, Debug)]
pub struct Law {
    pub target: String,
    pub inputs: Vec<String>,
    pub exponents: Vec<i32>,
    pub constant: f64,
    pub evidence: Vec<String>,
    pub provenance: String,
    /// The observation that contradicted this law, if one has. A contradicted
    /// law stays on record, is no longer usable, and cannot be admitted again.
    pub contradicted: Option<String>,
}

fn factors(inputs: &[String], exponents: &[i32]) -> String {
    inputs
        .iter()
        .zip(exponents)
        .map(|(name, exponent)| format!("{name}^{exponent}"))
        .collect::<Vec<String>>()
        .join(" * ")
}

/// The identity of a law: its target, inputs, and exponents. The constant is not
/// part of the key, so a second constant for the same exponents is refused.
pub fn law_key(target: &str, inputs: &[String], exponents: &[i32]) -> String {
    format!("{target} ~ {}", factors(inputs, exponents))
}

/// The printed form of a claim, for example `force = 1 * mass^1 * acceleration^1`.
pub fn describe_claim(target: &str, inputs: &[String], exponents: &[i32], constant: f64) -> String {
    format!(
        "{target} = {} * {}",
        format_number(constant),
        factors(inputs, exponents)
    )
}

/// Decides a claim against the evidence. On acceptance, returns the largest
/// relative disagreement between the claim and any observation, as a fraction.
/// It is evidence of fit quality: the claim passed because this value is within
/// TOLERANCE.
///
/// Each evidence item is an observation id and the observation itself. The
/// caller selects the observations that measure every variable of the claim.
pub fn check_law(
    evidence: &[(&str, &Observation)],
    target: &str,
    inputs: &[String],
    exponents: &[i32],
    constant: f64,
) -> Result<f64, String> {
    if !is_positive(constant) {
        return Err("the constant must be a positive number".to_owned());
    }
    // A target that is also an input can be satisfied by a constant of one with
    // no test of the observations, so it is refused rather than admitted.
    if inputs.iter().any(|name| name == target) {
        return Err(format!("{target} cannot also be one of its own inputs"));
    }
    if inputs.len() != exponents.len() {
        return Err("each input needs exactly one exponent".to_owned());
    }
    let (_, first) = evidence
        .first()
        .ok_or_else(|| "no observation measures all of these variables".to_owned())?;
    if evidence.len() < MIN_EVIDENCE {
        return Err(format!(
            "needs at least {MIN_EVIDENCE} observations that measure all of these variables, but there are {}",
            evidence.len()
        ));
    }

    let target_dims = first
        .values
        .get(target)
        .map(|measured| measured.dims)
        .ok_or_else(|| format!("no observation measures {target}"))?;
    let mut expected = Dims::NONE;
    for (name, exponent) in inputs.iter().zip(exponents) {
        let dims = first
            .values
            .get(name)
            .map(|measured| measured.dims)
            .ok_or_else(|| format!("no observation measures {name}"))?;
        let factor = match dims.scaled(*exponent) {
            Some(factor) => factor,
            None => return Err(format!("the exponent {exponent} on {name} is too large")),
        };
        expected = match expected.times(factor) {
            Some(product) => product,
            None => return Err(format!("the exponents on {target} are too large")),
        };
    }
    if expected != target_dims {
        return Err(format!(
            "dimensions do not match: {target} has {} but the inputs give {}",
            dims_text(target_dims),
            dims_text(expected)
        ));
    }

    let mut largest = 0.0_f64;
    for (id, observation) in evidence {
        let measured_target = observation
            .values
            .get(target)
            .map(|measured| measured.si)
            .ok_or_else(|| format!("observation {id} does not measure {target}"))?;
        let mut predicted = constant;
        for (name, exponent) in inputs.iter().zip(exponents) {
            let value = observation
                .values
                .get(name)
                .map(|measured| measured.si)
                .ok_or_else(|| format!("observation {id} does not measure {name}"))?;
            predicted *= value.powi(*exponent);
        }
        let relative = (predicted - measured_target).abs() / measured_target.abs();
        if !relative.is_finite() || relative > TOLERANCE {
            return Err(format!(
                "observation {id} disagrees by {:.2}%, beyond the tolerance of {:.0}%",
                relative * 100.0,
                TOLERANCE * 100.0
            ));
        }
        largest = largest.max(relative);
    }
    Ok(largest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured(si: f64, dims: Dims) -> Measured {
        Measured {
            number: si,
            unit_text: String::new(),
            si,
            dims,
        }
    }

    const MASS: Dims = Dims([1, 0, 0]);
    const ACCEL: Dims = Dims([0, 1, -2]);
    const FORCE: Dims = Dims([1, 1, -2]);

    fn observation(mass: f64, accel: f64, force: f64) -> Observation {
        let mut values = BTreeMap::new();
        values.insert("mass".to_owned(), measured(mass, MASS));
        values.insert("acceleration".to_owned(), measured(accel, ACCEL));
        values.insert("force".to_owned(), measured(force, FORCE));
        Observation {
            provenance: "test".to_owned(),
            values,
        }
    }

    fn inputs() -> Vec<String> {
        vec!["mass".to_owned(), "acceleration".to_owned()]
    }

    /// Three observations that all satisfy force = mass * acceleration.
    fn three_newton_observations() -> [Observation; 3] {
        [
            observation(10.0, 5.0, 50.0),
            observation(2.0, 9.8, 19.6),
            observation(4.0, 0.25, 1.0),
        ]
    }

    #[test]
    fn newton_second_is_admitted_with_unit_constant() {
        let [a, b, c] = three_newton_observations();
        let evidence = vec![("a", &a), ("b", &b), ("c", &c)];
        assert!(check_law(&evidence, "force", &inputs(), &[1, 1], 1.0).is_ok());
    }

    #[test]
    fn two_observations_are_not_enough_to_admit_a_law() {
        let [a, b, _] = three_newton_observations();
        let evidence = vec![("a", &a), ("b", &b)];
        let reason = check_law(&evidence, "force", &inputs(), &[1, 1], 1.0).expect_err("refused");
        assert!(
            reason.starts_with("needs at least 3 observations"),
            "{reason}"
        );
        assert!(reason.ends_with("there are 2"), "{reason}");
    }

    #[test]
    fn a_dimensionally_wrong_law_is_refused() {
        let [a, b, c] = three_newton_observations();
        let evidence = vec![("a", &a), ("b", &b), ("c", &c)];
        let reason = check_law(&evidence, "force", &inputs(), &[-1, 1], 1.0).expect_err("refused");
        assert!(reason.starts_with("dimensions do not match"), "{reason}");
    }

    #[test]
    fn a_wrong_constant_beyond_tolerance_is_refused() {
        let [a, b, c] = three_newton_observations();
        let evidence = vec![("a", &a), ("b", &b), ("c", &c)];
        let reason = check_law(&evidence, "force", &inputs(), &[1, 1], 2.0).expect_err("refused");
        assert!(reason.contains("beyond the tolerance"), "{reason}");
    }

    #[test]
    fn an_outlier_breaks_a_law_that_fits_the_rest() {
        let a = observation(10.0, 5.0, 50.0);
        let outlier = observation(10.0, 5.0, 65.0);
        let evidence = vec![("a", &a), ("outlier", &outlier)];
        assert!(check_law(&evidence, "force", &inputs(), &[1, 1], 1.0).is_err());
    }

    #[test]
    fn a_nonpositive_constant_is_refused() {
        let a = observation(10.0, 5.0, 50.0);
        let evidence = vec![("a", &a)];
        assert!(check_law(&evidence, "force", &inputs(), &[1, 1], 0.0).is_err());
        assert!(check_law(&evidence, "force", &inputs(), &[1, 1], -1.0).is_err());
    }

    #[test]
    fn no_evidence_admits_nothing() {
        let evidence: Vec<(&str, &Observation)> = Vec::new();
        assert!(check_law(&evidence, "force", &inputs(), &[1, 1], 1.0).is_err());
    }

    #[test]
    fn the_key_ignores_the_constant() {
        assert_eq!(
            law_key("force", &inputs(), &[1, 1]),
            "force ~ mass^1 * acceleration^1"
        );
        assert_eq!(
            describe_claim("force", &inputs(), &[1, 1], 1.0),
            "force = 1 * mass^1 * acceleration^1"
        );
    }

    #[test]
    fn same_values_tells_repeats_from_revisions() {
        let a = observation(10.0, 5.0, 50.0);
        let same = observation(10.0, 5.0, 50.0);
        let changed = observation(10.0, 5.0, 51.0);
        assert!(a.same_values(&same));
        assert!(!a.same_values(&changed));
    }

    #[test]
    fn a_target_cannot_also_be_an_input() {
        // With force as an input and a constant of one, the claim holds with no
        // test of the observations, so the gate refuses it.
        let [a, b, c] = three_newton_observations();
        let evidence = vec![("a", &a), ("b", &b), ("c", &c)];
        let inputs = vec!["force".to_owned(), "mass".to_owned()];
        let reason = check_law(&evidence, "force", &inputs, &[1, 0], 1.0).expect_err("refused");
        assert!(
            reason.contains("cannot also be one of its own inputs"),
            "{reason}"
        );
    }

    #[test]
    fn exponents_too_large_to_check_are_refused_not_wrapped() {
        // The sum of two mass exponents overflows, so the check cannot be made.
        let [a, b, c] = three_newton_observations();
        let evidence = vec![("a", &a), ("b", &b), ("c", &c)];
        let inputs = vec!["mass".to_owned(), "mass".to_owned()];
        let reason =
            check_law(&evidence, "force", &inputs, &[i32::MAX, 1], 1.0).expect_err("refused");
        assert!(reason.contains("too large"), "{reason}");
    }
}
