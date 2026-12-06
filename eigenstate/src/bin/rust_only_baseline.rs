//! A deliberately ordinary Rust-only control for the Eigenstate Kepler pilot.
//!
//! The case, candidate set, limits, and evaluation steps are stated directly in Rust. This binary
//! does not read `.es` input or call Eigenstate's parser/evaluator; it uses the same pinned Helicity
//! kernel and acceptance protocol so the two workflows can be compared without implying a speed win.

use helicity_astro::integrate::integrate_j2;
use helicity_astro::{mu, Degeneracy, Elements, State, Vec3};

const HELICITY_REV: &str = "632b182a0567fad219fbf9fc7b7b11abfe6243ae";
const SEMI_MAJOR_AXIS_KM: f64 = 9_800.0;
const ECCENTRICITY: f64 = 0.30;
const INCLINATION_RAD: f64 = 0.55;
const ELAPSED_S: f64 = 9_654.951_444_789;
const ENERGY_DRIFT_LIMIT: f64 = 1e-9;
const ANGULAR_MOMENTUM_DRIFT_LIMIT: f64 = 1e-9;
const POSITION_RETURN_LIMIT_KM: f64 = 1e-3;
const DOPRI_RELATIVE_TOLERANCE: f64 = 1e-12;

#[derive(Clone, Copy)]
struct Measurements {
    converged: bool,
    finite: bool,
    energy_drift_relative: f64,
    angular_momentum_drift_relative: f64,
    position_return_error_km: f64,
    newton_iterations: Option<u32>,
    newton_residual: Option<f64>,
    accepted_steps: Option<u32>,
    rejected_steps: Option<u32>,
}

struct CandidateResult {
    name: &'static str,
    adapter: &'static str,
    parameters: &'static str,
    measurements: Measurements,
    failure: Option<&'static str>,
}

impl CandidateResult {
    fn admissible(&self) -> bool {
        self.failure.is_none()
            && self.measurements.converged
            && self.measurements.finite
            && self.measurements.energy_drift_relative <= ENERGY_DRIFT_LIMIT
            && self.measurements.angular_momentum_drift_relative <= ANGULAR_MOMENTUM_DRIFT_LIMIT
            && self.measurements.position_return_error_km <= POSITION_RETURN_LIMIT_KM
    }

    fn status(&self) -> &'static str {
        if self.admissible() {
            "admissible"
        } else if self.failure.is_some()
            || !self.measurements.converged
            || !self.measurements.finite
        {
            "failed"
        } else {
            "rejected"
        }
    }
}

fn initial_state() -> State {
    Elements {
        p: SEMI_MAJOR_AXIS_KM * (1.0 - ECCENTRICITY * ECCENTRICITY),
        e: ECCENTRICITY,
        i: INCLINATION_RAD,
        raan: 0.0,
        argp: 0.0,
        nu: 0.0,
        degeneracy: Degeneracy::default(),
    }
    .to_state(mu::EARTH)
}

fn measure(initial: State, final_state: State, converged: bool) -> Measurements {
    let initial_energy = initial.specific_energy(mu::EARTH);
    let final_energy = final_state.specific_energy(mu::EARTH);
    let initial_angular_momentum = initial.angular_momentum().norm();
    let final_angular_momentum = final_state.angular_momentum().norm();
    let energy_drift_relative = ((final_energy - initial_energy) / initial_energy).abs();
    let angular_momentum_drift_relative =
        ((final_angular_momentum - initial_angular_momentum) / initial_angular_momentum).abs();
    let position_return_error_km = (final_state.r - initial.r).norm();
    let finite = [
        final_state.r.x,
        final_state.r.y,
        final_state.r.z,
        final_state.v.x,
        final_state.v.y,
        final_state.v.z,
        energy_drift_relative,
        angular_momentum_drift_relative,
        position_return_error_km,
    ]
    .iter()
    .all(|value| value.is_finite());
    Measurements {
        converged,
        finite,
        energy_drift_relative,
        angular_momentum_drift_relative,
        position_return_error_km,
        newton_iterations: None,
        newton_residual: None,
        accepted_steps: None,
        rejected_steps: None,
    }
}

fn run_candidates(initial: State) -> (Vec<CandidateResult>, f64) {
    let universal = helicity_astro::propagate(&initial, ELAPSED_S, mu::EARTH);
    let mut universal_measurements = measure(initial, universal.state, !universal.unconverged);
    universal_measurements.newton_iterations = Some(universal.iterations);
    universal_measurements.newton_residual = Some(universal.residual);
    if universal.overflowed {
        universal_measurements.finite = false;
    }
    let universal_failure = if universal.overflowed {
        Some("solver overflowed while propagating")
    } else if universal.unconverged {
        Some("universal-variable solver did not converge")
    } else {
        None
    };

    let mut results = vec![CandidateResult {
        name: "universal_variables",
        adapter: "helicity_astro::propagate",
        parameters: "{}",
        measurements: universal_measurements,
        failure: universal_failure,
    }];

    let (dopri_state, dopri_measurements, dopri_failure) = match integrate_j2(
        &initial,
        ELAPSED_S,
        mu::EARTH,
        0.0,
        helicity_astro::radius::EARTH,
        DOPRI_RELATIVE_TOLERANCE,
    ) {
        Some(result) => {
            let mut measurements = measure(initial, result.state, true);
            measurements.accepted_steps = Some(result.accepted);
            measurements.rejected_steps = Some(result.rejected);
            (result.state, measurements, None)
        }
        None => {
            let failed = State::new(
                Vec3::new(f64::NAN, f64::NAN, f64::NAN),
                Vec3::new(f64::NAN, f64::NAN, f64::NAN),
            );
            (
                failed,
                measure(initial, failed, false),
                Some("Dormand–Prince integrator could not complete the propagation"),
            )
        }
    };
    let disagreement_km = (universal.state.r - dopri_state.r).norm();
    results.push(CandidateResult {
        name: "dormand_prince54",
        adapter: "helicity_astro::integrate::integrate_j2",
        parameters: "{\"j2\":0.0,\"relative_tolerance\":1e-12}",
        measurements: dopri_measurements,
        failure: dopri_failure,
    });
    (results, disagreement_km)
}

fn number(value: f64) -> String {
    if value.is_finite() {
        format!("{value:.17e}")
    } else {
        "null".to_owned()
    }
}

fn optional_number(value: Option<f64>) -> String {
    value.map_or_else(|| "null".to_owned(), number)
}

fn optional_count(value: Option<u32>) -> String {
    value.map_or_else(|| "null".to_owned(), |count| count.to_string())
}

fn main() {
    let initial = initial_state();
    let (candidates, solver_disagreement_km) = run_candidates(initial);
    let all_admissible = candidates.iter().all(CandidateResult::admissible);
    let outcome = if all_admissible {
        "all_admissible"
    } else if candidates
        .iter()
        .any(|candidate| candidate.status() == "failed")
    {
        "execution_failed"
    } else if candidates.iter().any(CandidateResult::admissible) {
        "partial"
    } else {
        "no_admissible_candidate"
    };

    println!("{{");
    println!("  \"schema\": \"eigenstate-rust-only-baseline-v1\",");
    println!("  \"outcome\": \"{outcome}\",");
    println!(
        "  \"producer\": {{\"rustc\":\"{}\",\"target\":\"{}\"}},",
        env!("EIGENSTATE_RUSTC_VERSION"),
        env!("EIGENSTATE_TARGET")
    );
    println!("  \"reference\": {{\"repository\":\"c4us4l1ty/odderon\",\"revision\":\"{HELICITY_REV}\"}},");
    println!("  \"method\": \"ordinary Rust constants and direct Helicity calls; no .es parser or Eigenstate evaluator\",");
    println!("  \"cases\": [{{");
    println!("    \"design\": \"KeplerPeriod\",");
    println!("    \"law\": \"two_body\",");
    println!("    \"body\": \"Earth\",");
    println!("    \"input\": {{\"semi_major_axis_km\":{},\"eccentricity\":{},\"inclination_rad\":{},\"elapsed_s\":{}}},", number(SEMI_MAJOR_AXIS_KM), number(ECCENTRICITY), number(INCLINATION_RAD), number(ELAPSED_S));
    println!("    \"requirements\": {{\"energy_drift_relative\":{},\"angular_momentum_drift_relative\":{},\"position_return_error_km\":{}}},", number(ENERGY_DRIFT_LIMIT), number(ANGULAR_MOMENTUM_DRIFT_LIMIT), number(POSITION_RETURN_LIMIT_KM));
    println!("    \"candidates\": [");
    for (index, candidate) in candidates.iter().enumerate() {
        let measurements = candidate.measurements;
        let comma = if index + 1 == candidates.len() {
            ""
        } else {
            ","
        };
        let reasons = candidate
            .failure
            .map_or_else(String::new, |reason| format!("\"{reason}\""));
        println!(
            "      {{\"name\":\"{}\",\"adapter\":\"{}\",\"parameters\":{},\"status\":\"{}\",\"admissible\":{},\"rejection_reasons\":[{}],\"converged\":{},\"finite\":{},\"energy_drift_relative\":{},\"angular_momentum_drift_relative\":{},\"position_return_error_km\":{},\"solver_disagreement_km\":{},\"newton_iterations\":{},\"newton_residual\":{},\"accepted_steps\":{},\"rejected_steps\":{}}}{}",
            candidate.name,
            candidate.adapter,
            candidate.parameters,
            candidate.status(),
            candidate.admissible(),
            reasons,
            measurements.converged,
            measurements.finite,
            number(measurements.energy_drift_relative),
            number(measurements.angular_momentum_drift_relative),
            number(measurements.position_return_error_km),
            number(solver_disagreement_km),
            optional_count(measurements.newton_iterations),
            optional_number(measurements.newton_residual),
            optional_count(measurements.accepted_steps),
            optional_count(measurements.rejected_steps),
            comma,
        );
    }
    println!("    ]");
    println!("  }}]");
    println!("}}");
}
