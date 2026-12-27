use helicity_astro::integrate::integrate_j2;
use helicity_astro::{mu, period, Degeneracy, Elements, State, Vec3};
use std::env;
use std::fs;
use std::process;

mod mind;

const HELICITY_REV: &str = "632b182a0567fad219fbf9fc7b7b11abfe6243ae";

#[derive(Clone, Debug, PartialEq)]
enum CandidateSpec {
    UniversalVariables,
    DormandPrince54 { j2: f64, relative_tolerance: f64 },
}

impl CandidateSpec {
    fn name(&self) -> &'static str {
        match self {
            Self::UniversalVariables => "universal_variables",
            Self::DormandPrince54 { .. } => "dormand_prince54",
        }
    }

    fn adapter(&self) -> &'static str {
        match self {
            Self::UniversalVariables => "helicity_astro::propagate",
            Self::DormandPrince54 { .. } => "helicity_astro::integrate::integrate_j2",
        }
    }

    fn parameters_json(&self) -> String {
        match self {
            Self::UniversalVariables => "{}".to_owned(),
            Self::DormandPrince54 {
                j2,
                relative_tolerance,
            } => format!(
                "{{\"j2\":{},\"relative_tolerance\":{}}}",
                json_number(*j2),
                json_number(*relative_tolerance)
            ),
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Limits {
    energy_drift_relative: Option<f64>,
    angular_momentum_drift_relative: Option<f64>,
    position_return_error_km: Option<f64>,
}

#[derive(Clone, Debug, Default)]
struct Design {
    name: String,
    law: String,
    semi_major_axis_km: Option<f64>,
    eccentricity: Option<f64>,
    inclination_rad: Option<f64>,
    elapsed_s: Option<f64>,
    candidates: Vec<CandidateSpec>,
    limits: Limits,
}

#[derive(Clone, Debug)]
struct Metrics {
    converged: bool,
    finite: bool,
    energy_drift_relative: f64,
    angular_momentum_drift_relative: f64,
    position_return_error_km: f64,
    solver_disagreement_km: Option<f64>,
    newton_iterations: Option<u32>,
    newton_residual: Option<f64>,
    accepted_steps: Option<u32>,
    rejected_steps: Option<u32>,
}

#[derive(Clone, Debug)]
struct ResultRow {
    candidate: CandidateSpec,
    name: &'static str,
    metrics: Metrics,
    admissible: bool,
    execution_failed: bool,
    rejection_reasons: Vec<String>,
}

impl ResultRow {
    fn status(&self) -> &'static str {
        if self.admissible {
            "admissible"
        } else if self.execution_failed {
            "failed"
        } else {
            "rejected"
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum InputDisposition {
    Failed,
    Refused,
    Unsupported,
    Malformed,
}

impl InputDisposition {
    fn as_str(self) -> &'static str {
        match self {
            Self::Failed => "failed",
            Self::Refused => "refused",
            Self::Unsupported => "unsupported",
            Self::Malformed => "malformed_input",
        }
    }
}

#[derive(Clone, Debug)]
struct ParseDiagnostic {
    disposition: InputDisposition,
    message: String,
}

impl ParseDiagnostic {
    fn classify(message: String) -> Self {
        let disposition = if [
            "unknown candidate",
            "unknown candidate argument",
            "unknown field",
            "unknown requirement",
            "v0 supports only",
        ]
        .iter()
        .any(|marker| message.contains(marker))
        {
            InputDisposition::Unsupported
        } else if [
            "semi-major axis must be finite and positive",
            "initial v0 orbit must be elliptic",
            "inclination must be finite",
            "elapsed time must be finite and positive",
            "requirement bound must be finite and positive",
            "relative_tolerance must be finite and positive",
            "this design declares the `two_body` law",
        ]
        .iter()
        .any(|marker| message.contains(marker))
        {
            InputDisposition::Refused
        } else {
            InputDisposition::Malformed
        };
        Self {
            disposition,
            message,
        }
    }
}

impl std::fmt::Display for ParseDiagnostic {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::ops::Deref for ParseDiagnostic {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.message
    }
}

#[derive(Clone, Debug)]
struct EvaluatedCase {
    input: String,
    design: Design,
    source_fingerprint: u64,
    rows: Vec<ResultRow>,
}

#[derive(Clone, Debug)]
struct InputIssue {
    input: String,
    source_fingerprint: Option<u64>,
    disposition: InputDisposition,
    message: String,
}

#[derive(Clone, Debug)]
enum ReportCase {
    Evaluated(EvaluatedCase),
    InputIssue(InputIssue),
}

fn evaluated_case_outcome(rows: &[ResultRow]) -> &'static str {
    if rows.iter().all(|row| row.admissible) {
        "all_admissible"
    } else if rows.iter().any(|row| row.admissible) {
        "partial"
    } else if rows.iter().any(|row| row.execution_failed) {
        "execution_failed"
    } else {
        "no_admissible_candidate"
    }
}

fn case_outcome(case: &ReportCase) -> &'static str {
    match case {
        ReportCase::Evaluated(case) => evaluated_case_outcome(&case.rows),
        ReportCase::InputIssue(issue) => issue.disposition.as_str(),
    }
}

fn aggregate_outcome(cases: &[ReportCase]) -> &'static str {
    if cases.is_empty() {
        return "failed";
    }
    if cases
        .iter()
        .all(|case| matches!(case, ReportCase::Evaluated(evaluated) if evaluated.rows.iter().all(|row| row.admissible)))
    {
        return "all_admissible";
    }
    if cases.iter().any(|case| {
        matches!(case, ReportCase::InputIssue(issue) if issue.disposition == InputDisposition::Failed)
    }) {
        return "failed";
    }
    if cases.iter().any(|case| {
        matches!(case, ReportCase::Evaluated(evaluated) if evaluated.rows.iter().any(|row| row.execution_failed))
    }) {
        return "execution_failed";
    }
    for disposition in [
        InputDisposition::Unsupported,
        InputDisposition::Refused,
        InputDisposition::Malformed,
    ] {
        if cases.iter().any(|case| {
            matches!(case, ReportCase::InputIssue(issue) if issue.disposition == disposition)
        }) {
            return disposition.as_str();
        }
    }
    let rows = cases
        .iter()
        .filter_map(|case| match case {
            ReportCase::Evaluated(evaluated) => Some(evaluated.rows.as_slice()),
            ReportCase::InputIssue(_) => None,
        })
        .flatten()
        .collect::<Vec<_>>();
    if !rows.is_empty() && rows.iter().all(|row| !row.admissible) {
        "no_admissible_candidate"
    } else {
        "partial"
    }
}

fn trim_horizontal(value: &str) -> &str {
    value.trim_matches(|character| character == ' ' || character == '\t')
}

fn parse_number_and_unit(value: &str, expected_unit: &str, line: usize) -> Result<f64, String> {
    let mut parts = value.split_ascii_whitespace();
    let number = parts
        .next()
        .ok_or_else(|| format!("line {line}: expected a number followed by `{expected_unit}`"))?;
    let unit = parts
        .next()
        .ok_or_else(|| format!("line {line}: missing unit `{expected_unit}`"))?;
    if parts.next().is_some() || unit != expected_unit {
        return Err(format!(
            "line {line}: expected `<number> {expected_unit}`, got `{value}`"
        ));
    }
    number
        .parse::<f64>()
        .map_err(|_| format!("line {line}: `{number}` is not a valid number"))
}

fn parse_dimensionless(value: &str, line: usize) -> Result<f64, String> {
    let value = trim_horizontal(value);
    if value.split_ascii_whitespace().count() != 1 {
        return Err(format!(
            "line {line}: expected a dimensionless number, got `{value}`"
        ));
    }
    value
        .parse::<f64>()
        .map_err(|_| format!("line {line}: `{value}` is not a valid number"))
}

fn parse_candidate(value: &str, line: usize) -> Result<CandidateSpec, String> {
    let value = trim_horizontal(value);
    if value == "universal_variables" {
        return Ok(CandidateSpec::UniversalVariables);
    }
    let Some(args) = value
        .strip_prefix("dormand_prince54(")
        .and_then(|rest| rest.strip_suffix(')'))
    else {
        return Err(format!(
            "line {line}: unknown candidate `{value}`; v0 accepts `universal_variables` or `dormand_prince54(...)`"
        ));
    };

    let mut j2 = None;
    let mut relative_tolerance = None;
    for arg in args.split(',') {
        let (key, raw) = arg
            .split_once('=')
            .ok_or_else(|| format!("line {line}: expected `key=value` in candidate arguments"))?;
        let number = parse_dimensionless(raw, line)?;
        match trim_horizontal(key) {
            "j2" if j2.is_none() => j2 = Some(number),
            "relative_tolerance" if relative_tolerance.is_none() => {
                relative_tolerance = Some(number)
            }
            "j2" | "relative_tolerance" => {
                return Err(format!(
                    "line {line}: duplicate `{}` argument",
                    trim_horizontal(key)
                ))
            }
            unknown => {
                return Err(format!(
                    "line {line}: unknown candidate argument `{unknown}`"
                ))
            }
        }
    }
    let j2 = j2.ok_or_else(|| format!("line {line}: missing `j2` argument"))?;
    let relative_tolerance = relative_tolerance
        .ok_or_else(|| format!("line {line}: missing `relative_tolerance` argument"))?;
    if j2 != 0.0 {
        return Err(format!(
            "line {line}: this design declares the `two_body` law; the numerical candidate must use `j2=0.0`"
        ));
    }
    if !relative_tolerance.is_finite() || relative_tolerance <= 0.0 {
        return Err(format!(
            "line {line}: relative_tolerance must be finite and positive"
        ));
    }
    Ok(CandidateSpec::DormandPrince54 {
        j2,
        relative_tolerance,
    })
}

fn is_ascii_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    matches!(chars.next(), Some(first) if first == '_' || first.is_ascii_alphabetic())
        && chars.all(|character| character == '_' || character.is_ascii_alphanumeric())
}

fn value_after_colon<'a>(line: &'a str, expected_key: &str) -> Option<&'a str> {
    let (key, raw_value) = line.split_once(':')?;
    let first = raw_value.chars().next()?;
    if trim_horizontal(key) == expected_key && (first == ' ' || first == '\t') {
        Some(trim_horizontal(raw_value))
    } else {
        None
    }
}

fn parse_design_text(source: &str) -> Result<Design, String> {
    let mut design = Design::default();
    let mut saw_header = false;
    let mut saw_end = false;
    let mut seen = Vec::<String>::new();
    let eof_line = source.lines().count() + 1;

    for (index, raw_line) in source.lines().enumerate() {
        let line_no = index + 1;
        let line = raw_line.split('#').next().unwrap_or("");
        let line = trim_horizontal(line);
        if line.is_empty() {
            continue;
        }
        if saw_end {
            return Err(format!("line {line_no}: content after `end`"));
        }
        if !saw_header {
            let Some(rest) = line.strip_prefix("design") else {
                return Err(format!(
                    "line {line_no}: file must begin with `design <name>`"
                ));
            };
            if rest.is_empty() {
                return Err(format!("line {line_no}: missing design name"));
            }
            if !matches!(rest.chars().next(), Some(' ' | '\t')) {
                return Err(format!(
                    "line {line_no}: expected horizontal whitespace after `design`"
                ));
            }
            let name = trim_horizontal(rest);
            if name.is_empty() {
                return Err(format!("line {line_no}: missing design name"));
            }
            if !is_ascii_identifier(name) {
                return Err(format!(
                    "line {line_no}: design name must be an ASCII identifier"
                ));
            }
            design.name = name.to_owned();
            saw_header = true;
            continue;
        }
        if line == "end" {
            saw_end = true;
            continue;
        }
        if let Some((key, raw_value)) = line.split_once(':') {
            if ["law", "candidate", "require"].contains(&trim_horizontal(key))
                && !raw_value.starts_with(' ')
                && !raw_value.starts_with('\t')
            {
                return Err(format!(
                    "line {line_no}: expected whitespace after `{}`:",
                    trim_horizontal(key)
                ));
            }
        }
        if let Some(rest) = value_after_colon(line, "law") {
            if !design.law.is_empty() {
                return Err(format!("line {line_no}: duplicate law declaration"));
            }
            design.law = trim_horizontal(rest).to_owned();
            if design.law != "two_body" {
                return Err(format!(
                    "line {line_no}: v0 supports only the `two_body` law, got `{}`",
                    design.law
                ));
            }
            continue;
        }
        if let Some(rest) = value_after_colon(line, "candidate") {
            let candidate = parse_candidate(rest, line_no)?;
            if design.candidates.contains(&candidate) {
                return Err(format!("line {line_no}: duplicate candidate `{rest}`"));
            }
            design.candidates.push(candidate);
            continue;
        }
        if let Some(rest) = value_after_colon(line, "require") {
            let Some((key, raw_value)) = rest.split_once("<=") else {
                return Err(format!("line {line_no}: requirement must use `<=`"));
            };
            let value = parse_dimensionless(raw_value, line_no)?;
            if !value.is_finite() || value <= 0.0 {
                return Err(format!(
                    "line {line_no}: requirement bound must be finite and positive"
                ));
            }
            let slot = match trim_horizontal(key) {
                "energy_drift_relative" => &mut design.limits.energy_drift_relative,
                "angular_momentum_drift_relative" => {
                    &mut design.limits.angular_momentum_drift_relative
                }
                "position_return_error_km" => &mut design.limits.position_return_error_km,
                unknown => return Err(format!("line {line_no}: unknown requirement `{unknown}`")),
            };
            if slot.replace(value).is_some() {
                return Err(format!(
                    "line {line_no}: duplicate requirement `{}`",
                    trim_horizontal(key)
                ));
            }
            continue;
        }

        let Some((key, raw_value)) = line.split_once(':') else {
            return Err(format!(
                "line {line_no}: expected a declaration or `key: value`"
            ));
        };
        let key = trim_horizontal(key);
        if !raw_value.starts_with(' ') && !raw_value.starts_with('\t') {
            return Err(format!(
                "line {line_no}: expected whitespace after `{key}:`"
            ));
        }
        let raw_value = trim_horizontal(raw_value);
        if seen.iter().any(|item| item == key) {
            return Err(format!("line {line_no}: duplicate field `{key}`"));
        }
        seen.push(key.to_owned());
        match key {
            "a" => {
                let value = parse_number_and_unit(raw_value, "km", line_no)?;
                if !value.is_finite() || value <= 0.0 {
                    return Err(format!(
                        "line {line_no}: semi-major axis must be finite and positive"
                    ));
                }
                design.semi_major_axis_km = Some(value);
            }
            "e" => {
                let value = parse_dimensionless(raw_value, line_no)?;
                if !value.is_finite() || !(0.0..1.0).contains(&value) {
                    return Err(format!(
                        "line {line_no}: the initial v0 orbit must be elliptic: 0 <= e < 1"
                    ));
                }
                design.eccentricity = Some(value);
            }
            "i" => {
                let value = parse_number_and_unit(raw_value, "rad", line_no)?;
                if !value.is_finite() || !(0.0..=core::f64::consts::PI).contains(&value) {
                    return Err(format!(
                        "line {line_no}: inclination must be finite and in [0, pi] radians"
                    ));
                }
                design.inclination_rad = Some(value);
            }
            "elapsed" => {
                let value = parse_number_and_unit(raw_value, "s", line_no)?;
                if !value.is_finite() || value <= 0.0 {
                    return Err(format!(
                        "line {line_no}: elapsed time must be finite and positive"
                    ));
                }
                design.elapsed_s = Some(value);
            }
            _ => return Err(format!("line {line_no}: unknown field `{key}`")),
        }
    }

    if !saw_header {
        return Err(format!(
            "line {eof_line}: file must begin with `design <name>`"
        ));
    }
    if !saw_end {
        return Err(format!("line {eof_line}: design must end with `end`"));
    }
    if design.law != "two_body" {
        return Err(format!(
            "line {eof_line}: design is missing `law: two_body`"
        ));
    }
    if design.semi_major_axis_km.is_none() {
        return Err(format!("line {eof_line}: design is missing `a`"));
    }
    if design.eccentricity.is_none() {
        return Err(format!("line {eof_line}: design is missing `e`"));
    }
    if design.inclination_rad.is_none() {
        return Err(format!("line {eof_line}: design is missing `i`"));
    }
    if design.elapsed_s.is_none() {
        return Err(format!("line {eof_line}: design is missing `elapsed`"));
    }
    let universal_count = design
        .candidates
        .iter()
        .filter(|candidate| matches!(candidate, CandidateSpec::UniversalVariables))
        .count();
    let dopri_count = design
        .candidates
        .iter()
        .filter(|candidate| matches!(candidate, CandidateSpec::DormandPrince54 { .. }))
        .count();
    if universal_count != 1 || dopri_count != 1 || design.candidates.len() != 2 {
        return Err(format!(
            "line {eof_line}: the v0 solver comparison requires exactly one `universal_variables` and one `dormand_prince54` candidate"
        ));
    }
    if design.limits.energy_drift_relative.is_none()
        || design.limits.angular_momentum_drift_relative.is_none()
        || design.limits.position_return_error_km.is_none()
    {
        return Err(format!(
            "line {eof_line}: design must declare all three v0 requirements"
        ));
    }
    Ok(design)
}

fn parse_design(source: &str) -> Result<Design, ParseDiagnostic> {
    parse_design_text(source).map_err(ParseDiagnostic::classify)
}

fn initial_state(design: &Design) -> State {
    let a = design.semi_major_axis_km.expect("validated design");
    let e = design.eccentricity.expect("validated design");
    Elements {
        p: a * (1.0 - e * e),
        e,
        i: design.inclination_rad.expect("validated design"),
        raan: 0.0,
        argp: 0.0,
        nu: 0.0,
        degeneracy: Degeneracy::default(),
    }
    .to_state(mu::EARTH)
}

fn vector_distance(a: Vec3, b: Vec3) -> f64 {
    (a - b).norm()
}

fn finite_state(state: State) -> bool {
    [
        state.r.x, state.r.y, state.r.z, state.v.x, state.v.y, state.v.z,
    ]
    .iter()
    .all(|value| value.is_finite())
}

fn assess(initial: State, output: State, converged: bool) -> Metrics {
    let initial_energy = initial.specific_energy(mu::EARTH);
    let final_energy = output.specific_energy(mu::EARTH);
    let initial_h = initial.angular_momentum().norm();
    let final_h = output.angular_momentum().norm();
    let energy_drift_relative = ((final_energy - initial_energy) / initial_energy).abs();
    let angular_momentum_drift_relative = ((final_h - initial_h) / initial_h).abs();
    let position_return_error_km = vector_distance(output.r, initial.r);
    Metrics {
        converged,
        finite: finite_state(output)
            && energy_drift_relative.is_finite()
            && angular_momentum_drift_relative.is_finite()
            && position_return_error_km.is_finite(),
        energy_drift_relative,
        angular_momentum_drift_relative,
        position_return_error_km,
        solver_disagreement_km: None,
        newton_iterations: None,
        newton_residual: None,
        accepted_steps: None,
        rejected_steps: None,
    }
}

fn admissible(metrics: &Metrics, limits: &Limits) -> bool {
    metrics.converged
        && metrics.finite
        && metrics.energy_drift_relative <= limits.energy_drift_relative.expect("validated")
        && metrics.angular_momentum_drift_relative
            <= limits.angular_momentum_drift_relative.expect("validated")
        && metrics.position_return_error_km <= limits.position_return_error_km.expect("validated")
}

fn evaluate(design: &Design) -> Result<Vec<ResultRow>, String> {
    let initial = initial_state(design);
    let elapsed = design.elapsed_s.expect("validated design");
    let mut rows = Vec::new();
    let mut outputs = Vec::new();

    for candidate in &design.candidates {
        let candidate_spec = candidate.clone();
        let name = candidate_spec.name();
        let (output, metrics, execution_failure) = match *candidate {
            CandidateSpec::UniversalVariables => {
                let result = helicity_astro::propagate(&initial, elapsed, mu::EARTH);
                let mut metrics = assess(initial, result.state, !result.unconverged);
                metrics.newton_iterations = Some(result.iterations);
                metrics.newton_residual = Some(result.residual);
                if result.overflowed {
                    metrics.finite = false;
                }
                let failure = if result.overflowed {
                    Some("solver overflowed while propagating".to_owned())
                } else if result.unconverged {
                    Some("universal-variable solver did not converge".to_owned())
                } else {
                    None
                };
                (result.state, metrics, failure)
            }
            CandidateSpec::DormandPrince54 {
                j2,
                relative_tolerance,
            } => match integrate_j2(
                &initial,
                elapsed,
                mu::EARTH,
                j2,
                helicity_astro::radius::EARTH,
                relative_tolerance,
            ) {
                Some(result) => {
                    let mut metrics = assess(initial, result.state, true);
                    metrics.accepted_steps = Some(result.accepted);
                    metrics.rejected_steps = Some(result.rejected);
                    (result.state, metrics, None)
                }
                None => {
                    let failed = State::new(
                        Vec3::new(f64::NAN, f64::NAN, f64::NAN),
                        Vec3::new(f64::NAN, f64::NAN, f64::NAN),
                    );
                    let metrics = Metrics {
                        converged: false,
                        finite: false,
                        energy_drift_relative: f64::NAN,
                        angular_momentum_drift_relative: f64::NAN,
                        position_return_error_km: f64::NAN,
                        solver_disagreement_km: None,
                        newton_iterations: None,
                        newton_residual: None,
                        accepted_steps: None,
                        rejected_steps: None,
                    };
                    (
                        failed,
                        metrics,
                        Some(
                            "Dormand–Prince integrator could not complete the propagation"
                                .to_owned(),
                        ),
                    )
                }
            },
        };
        outputs.push((name, output));
        let execution_failed = execution_failure.is_some() || !metrics.converged || !metrics.finite;
        let mut rejection_reasons = Vec::new();
        if let Some(reason) = execution_failure {
            rejection_reasons.push(reason);
        }
        if !metrics.converged && rejection_reasons.is_empty() {
            rejection_reasons.push("solver did not converge".to_owned());
        }
        if !metrics.finite
            && !rejection_reasons
                .iter()
                .any(|reason| reason.contains("finite"))
        {
            rejection_reasons.push("solver produced a non-finite state or metric".to_owned());
        }
        if metrics.finite {
            if metrics.energy_drift_relative
                > design.limits.energy_drift_relative.expect("validated")
            {
                rejection_reasons.push("energy_drift_relative exceeds its requirement".to_owned());
            }
            if metrics.angular_momentum_drift_relative
                > design
                    .limits
                    .angular_momentum_drift_relative
                    .expect("validated")
            {
                rejection_reasons
                    .push("angular_momentum_drift_relative exceeds its requirement".to_owned());
            }
            if metrics.position_return_error_km
                > design.limits.position_return_error_km.expect("validated")
            {
                rejection_reasons
                    .push("position_return_error_km exceeds its requirement".to_owned());
            }
        }
        let is_admissible = admissible(&metrics, &design.limits);
        rows.push(ResultRow {
            candidate: candidate_spec,
            name,
            metrics,
            admissible: is_admissible,
            execution_failed,
            rejection_reasons,
        });
    }

    let universal = outputs
        .iter()
        .find(|(name, _)| *name == "universal_variables")
        .map(|(_, state)| *state)
        .ok_or_else(|| "the v0 pilot requires `universal_variables`".to_owned())?;
    let dopri = outputs
        .iter()
        .find(|(name, _)| *name == "dormand_prince54")
        .map(|(_, state)| *state)
        .ok_or_else(|| "the v0 pilot requires `dormand_prince54`".to_owned())?;
    let disagreement = vector_distance(universal.r, dopri.r);
    for row in &mut rows {
        row.metrics.solver_disagreement_km = Some(disagreement);
    }
    Ok(rows)
}

fn json_report(cases: &[ReportCase]) -> String {
    let mut out = format!(
        "{{\n  \"schema\": \"eigenstate-orbit-report-v1\",\n  \"outcome\":\"{}\",\n  \"producer\": {{\"package\":\"{}\",\"version\":\"{}\",\"rustc\":\"{}\",\"target\":\"{}\"}},\n  \"reference\": {{\"repository\": \"c4us4l1ty/odderon\", \"revision\": \"{HELICITY_REV}\"}},\n  \"cost_note\": \"Method-specific counters only; no cross-method rank or wall-clock claim\",\n  \"cases\": [\n",
        aggregate_outcome(cases),
        json_string(env!("CARGO_PKG_NAME")),
        json_string(env!("CARGO_PKG_VERSION")),
        json_string(env!("EIGENSTATE_RUSTC_VERSION")),
        json_string(env!("EIGENSTATE_TARGET")),
    );
    for (case_index, record) in cases.iter().enumerate() {
        let case_comma = if case_index + 1 == cases.len() {
            ""
        } else {
            ","
        };
        match record {
            ReportCase::InputIssue(issue) => {
                let fingerprint = issue
                    .source_fingerprint
                    .map_or_else(|| "null".to_owned(), |value| format!("\"{value:016x}\""));
                out.push_str(&format!(
                    "    {{\"input_file\":\"{}\",\"outcome\":\"{}\",\"source_fingerprint_fnv1a64\":{},\"diagnostic\":\"{}\",\"candidates\":[]}}{case_comma}\n",
                    json_string(&issue.input),
                    issue.disposition.as_str(),
                    fingerprint,
                    json_string(&issue.message),
                ));
            }
            ReportCase::Evaluated(case) => {
                let design = &case.design;
                out.push_str(&format!(
                    "    {{\"input_file\":\"{}\",\"design\":\"{}\",\"outcome\":\"{}\",\"source_fingerprint_fnv1a64\":\"{:016x}\",\"law\":\"two_body\",\"body\":\"Earth\",\"input\":{{\"semi_major_axis_km\":{},\"eccentricity\":{},\"inclination_rad\":{},\"elapsed_s\":{}}},\"requirements\":{{\"energy_drift_relative\":{},\"angular_momentum_drift_relative\":{},\"position_return_error_km\":{}}},\"candidates\":[\n",
                    json_string(&case.input),
                    design.name,
                    case_outcome(record),
                    case.source_fingerprint,
                    json_number(design.semi_major_axis_km.expect("validated")),
                    json_number(design.eccentricity.expect("validated")),
                    json_number(design.inclination_rad.expect("validated")),
                    json_number(design.elapsed_s.expect("validated")),
                    json_number(design.limits.energy_drift_relative.expect("validated")),
                    json_number(design.limits.angular_momentum_drift_relative.expect("validated")),
                    json_number(design.limits.position_return_error_km.expect("validated")),
                ));
                for (index, row) in case.rows.iter().enumerate() {
                    let m = &row.metrics;
                    let comma = if index + 1 == case.rows.len() {
                        ""
                    } else {
                        ","
                    };
                    let reasons = row
                        .rejection_reasons
                        .iter()
                        .map(|reason| format!("\"{}\"", json_string(reason)))
                        .collect::<Vec<_>>()
                        .join(",");
                    out.push_str(&format!(
                        "      {{\"name\":\"{}\",\"adapter\":\"{}\",\"parameters\":{},\"status\":\"{}\",\"admissible\":{},\"rejection_reasons\":[{}],\"converged\":{},\"finite\":{},\"energy_drift_relative\":{},\"angular_momentum_drift_relative\":{},\"position_return_error_km\":{},\"solver_disagreement_km\":{},\"newton_iterations\":{},\"newton_residual\":{},\"accepted_steps\":{},\"rejected_steps\":{}}}{comma}\n",
                        row.name,
                        row.candidate.adapter(),
                        row.candidate.parameters_json(),
                        row.status(),
                        row.admissible,
                        reasons,
                        m.converged,
                        m.finite,
                        json_number(m.energy_drift_relative),
                        json_number(m.angular_momentum_drift_relative),
                        json_number(m.position_return_error_km),
                        optional_float(m.solver_disagreement_km),
                        optional_u32(m.newton_iterations),
                        optional_float(m.newton_residual),
                        optional_u32(m.accepted_steps),
                        optional_u32(m.rejected_steps),
                    ));
                }
                out.push_str("    ]}");
                out.push_str(case_comma);
                out.push('\n');
            }
        }
    }
    out.push_str("  ]\n}\n");
    out
}

fn json_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() + 2);
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '\"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            character if character.is_control() => {
                escaped.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => escaped.push(character),
        }
    }
    escaped
}

fn json_number(value: f64) -> String {
    if value.is_finite() {
        format!("{value:.17e}")
    } else {
        "null".to_owned()
    }
}

fn optional_float(value: Option<f64>) -> String {
    value.map_or_else(|| "null".to_owned(), json_number)
}

fn optional_u32(value: Option<u32>) -> String {
    value.map_or_else(|| "null".to_owned(), |v| v.to_string())
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn run() -> Result<(), String> {
    let report_path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("eigenstate-report.json");
    match fs::remove_file(&report_path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(format!(
                "could not clear stale report {}: {error}",
                report_path.display()
            ));
        }
    }

    let paths = env::args().skip(1).collect::<Vec<_>>();
    let paths = if paths.is_empty() {
        vec!["examples/kepler_period.es".to_owned()]
    } else {
        paths
    };
    let mut cases = Vec::new();
    for path in paths {
        let source = match fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) => {
                cases.push(ReportCase::InputIssue(InputIssue {
                    input: path,
                    source_fingerprint: None,
                    disposition: InputDisposition::Failed,
                    message: format!("could not read input: {error}"),
                }));
                continue;
            }
        };
        let source_fingerprint = fnv1a64(source.as_bytes());
        let design = match parse_design(&source) {
            Ok(design) => design,
            Err(error) => {
                cases.push(ReportCase::InputIssue(InputIssue {
                    input: path,
                    source_fingerprint: Some(source_fingerprint),
                    disposition: error.disposition,
                    message: error.message,
                }));
                continue;
            }
        };
        let rows = match evaluate(&design) {
            Ok(rows) => rows,
            Err(message) => {
                cases.push(ReportCase::InputIssue(InputIssue {
                    input: path,
                    source_fingerprint: Some(source_fingerprint),
                    disposition: InputDisposition::Failed,
                    message,
                }));
                continue;
            }
        };
        cases.push(ReportCase::Evaluated(EvaluatedCase {
            input: path,
            design,
            source_fingerprint,
            rows,
        }));
    }

    for case in &cases {
        match case {
            ReportCase::InputIssue(issue) => {
                eprintln!(
                    "input: {} | {} | {}",
                    issue.input,
                    issue.disposition.as_str(),
                    issue.message
                );
            }
            ReportCase::Evaluated(case) => {
                println!("case: {} ({})", case.design.name, case.input);
                println!("outcome: {}", evaluated_case_outcome(&case.rows));
                println!("law: {} (Earth, km, s)", case.design.law);
                println!(
                    "period: {:.9} s",
                    period(case.design.semi_major_axis_km.unwrap(), mu::EARTH)
                );
                println!(
                    "candidate work counters are method-specific; they are not ranked against each other"
                );
                for row in &case.rows {
                    println!(
                        "{}: {} | energy drift {:.3e} | angular-momentum drift {:.3e} | return error {:.6e} km | Newton iterations {:?} | DOPRI accepted/rejected {:?}/{:?}{}",
                        row.name,
                        row.status().to_ascii_uppercase(),
                        row.metrics.energy_drift_relative,
                        row.metrics.angular_momentum_drift_relative,
                        row.metrics.position_return_error_km,
                        row.metrics.newton_iterations,
                        row.metrics.accepted_steps,
                        row.metrics.rejected_steps,
                        if row.rejection_reasons.is_empty() { String::new() } else { format!(" | {}", row.rejection_reasons.join("; ")) },
                    );
                }
            }
        }
    }
    let report = json_report(&cases);
    fs::write(&report_path, report)
        .map_err(|error| format!("could not write {}: {error}", report_path.display()))?;
    println!("aggregate outcome: {}", aggregate_outcome(&cases));
    println!("report: {}", report_path.display());
    if aggregate_outcome(&cases) != "all_admissible" {
        return Err(
            "one or more cases were not fully admissible; inspect the evidence report".to_owned(),
        );
    }
    Ok(())
}

fn main() {
    // `eigenstate mind ...` runs the knowledge substrate; any other invocation
    // keeps the original orbit-lab behavior unchanged.
    let result = if env::args().nth(1).as_deref() == Some("mind") {
        mind::main_entry(env::args().skip(2).collect())
    } else {
        run()
    };
    if let Err(error) = result {
        eprintln!("eigenstate: {error}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = include_str!("../examples/kepler_period.es");

    #[test]
    fn syntax_conformance_fixture_corpus_matches_expectations() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/conformance");
        let fixture_files = |directory: &str| {
            let mut files = std::fs::read_dir(root.join(directory))
                .expect("conformance fixture directory")
                .map(|entry| entry.expect("fixture directory entry").path())
                .filter(|path| path.extension().is_some_and(|extension| extension == "es"))
                .collect::<Vec<_>>();
            files.sort();
            files
        };

        let accepted = fixture_files("accepted");
        assert!(
            !accepted.is_empty(),
            "accepted conformance fixtures are required"
        );
        for path in accepted {
            let source = fs::read_to_string(&path).expect("accepted fixture source");
            parse_design(&source).unwrap_or_else(|error| {
                panic!("accepted fixture {} failed: {error}", path.display())
            });
        }

        let rejected = fixture_files("rejected");
        assert!(
            !rejected.is_empty(),
            "rejected conformance fixtures are required"
        );
        for path in rejected {
            let source = fs::read_to_string(&path).expect("rejected fixture source");
            let expected = fs::read_to_string(path.with_extension("expect"))
                .expect("rejected fixture expectation");
            let error = parse_design(&source)
                .expect_err("rejected conformance fixture must not be accepted");
            assert!(
                error.contains(expected.trim()),
                "fixture {} expected diagnostic {:?}, got {:?}",
                path.display(),
                expected.trim(),
                error
            );
        }
    }

    #[test]
    fn parses_the_reference_design_and_both_variants() {
        let design = parse_design(VALID).expect("valid design");
        assert_eq!(design.name, "KeplerPeriod");
        assert_eq!(design.candidates.len(), 2);
        assert_eq!(design.semi_major_axis_km, Some(9800.0));
        assert_eq!(design.eccentricity, Some(0.30));
    }

    #[test]
    fn accepts_horizontal_whitespace_consistently() {
        let tabbed = VALID
            .replace("design KeplerPeriod", "design\tKeplerPeriod")
            .replace("law: two_body", "law:\ttwo_body")
            .replace("a: 9800 km", "a:\t9800 km")
            .replace("candidate: ", "candidate:\t")
            .replace("require: ", "require:\t");
        assert!(parse_design(&tabbed).is_ok());
    }

    #[test]
    fn accepts_indentation_trailing_whitespace_and_inline_comments() {
        let annotated = VALID
            .lines()
            .map(|line| format!("  {line}  # comment"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(parse_design(&annotated).is_ok());
    }

    #[test]
    fn accepts_candidate_arguments_in_either_order() {
        let reordered = VALID.replace(
            "j2=0.0,relative_tolerance=1e-12",
            "relative_tolerance=1e-12,j2=0.0",
        );
        assert!(parse_design(&reordered).is_ok());
    }

    #[test]
    fn accepts_inclusive_domain_boundaries() {
        let boundary = VALID
            .replace("e: 0.30", "e: 0.0")
            .replace("i: 0.55 rad", "i: 3.141592653589793 rad");
        let design = parse_design(&boundary).expect("e=0 and i=pi are valid boundaries");
        assert_eq!(design.eccentricity, Some(0.0));
        assert_eq!(design.inclination_rad, Some(core::f64::consts::PI));
    }

    #[test]
    fn rejects_non_ascii_whitespace_in_the_header() {
        let invalid = VALID.replacen("design KeplerPeriod", "design\u{00a0}KeplerPeriod", 1);
        assert!(parse_design(&invalid)
            .unwrap_err()
            .contains("horizontal whitespace after `design`"));
    }

    #[test]
    fn rejects_a_missing_separator_after_a_key() {
        let invalid = VALID.replace("a: 9800 km", "a:9800 km");
        assert!(parse_design(&invalid)
            .unwrap_err()
            .contains("whitespace after `a:`"));
    }

    #[test]
    fn rejects_a_design_name_that_is_not_an_identifier() {
        let invalid = VALID.replacen("design KeplerPeriod", "design 7KeplerPeriod", 1);
        assert!(parse_design(&invalid)
            .unwrap_err()
            .contains("ASCII identifier"));
    }

    #[test]
    fn rejects_content_after_the_design_terminator() {
        let invalid = format!("{VALID}\nlaw: two_body\n");
        assert!(parse_design(&invalid)
            .unwrap_err()
            .contains("content after `end`"));
    }

    #[test]
    fn reports_unknown_fields_and_malformed_declarations() {
        let cases = [
            (
                VALID.replace(
                    "elapsed: 9654.951444789 s",
                    "mystery: 1\nelapsed: 9654.951444789 s",
                ),
                "unknown field `mystery`",
            ),
            (
                VALID.replace(
                    "energy_drift_relative <= 1e-9",
                    "energy_drift_relative < 1e-9",
                ),
                "requirement must use `<=`",
            ),
            (
                VALID.replace(
                    "j2=0.0,relative_tolerance",
                    "j2=0.0,j2=0.0,relative_tolerance",
                ),
                "duplicate `j2` argument",
            ),
        ];
        for (invalid, diagnostic) in cases {
            let error = parse_design(&invalid).expect_err("malformed declaration must fail");
            assert!(error.starts_with("line "), "{error}");
            assert!(error.contains(diagnostic), "{error}");
        }
    }

    #[test]
    fn rejects_duplicate_fields_laws_requirements_and_candidates() {
        let cases = [
            (
                VALID.replace("a: 9800 km", "a: 9800 km\na: 9700 km"),
                "duplicate field `a`",
            ),
            (
                VALID.replace("law: two_body", "law: two_body\nlaw: two_body"),
                "duplicate law declaration",
            ),
            (
                VALID.replace(
                    "require: energy_drift_relative <= 1e-9",
                    "require: energy_drift_relative <= 1e-9\nrequire: energy_drift_relative <= 1e-8",
                ),
                "duplicate requirement `energy_drift_relative`",
            ),
            (
                VALID.replace(
                    "candidate: universal_variables",
                    "candidate: universal_variables\ncandidate: universal_variables",
                ),
                "duplicate candidate",
            ),
        ];
        for (invalid, diagnostic) in cases {
            let error = parse_design(&invalid).expect_err("duplicate declaration must fail");
            assert!(error.starts_with("line "), "{error}");
            assert!(error.contains(diagnostic), "{error}");
        }
    }

    #[test]
    fn rejects_out_of_domain_values_with_source_lines() {
        let cases = [
            (
                "a: 9800 km",
                "a: 0 km",
                "semi-major axis must be finite and positive",
            ),
            ("e: 0.30", "e: 1.0", "0 <= e < 1"),
            ("i: 0.55 rad", "i: 3.2 rad", "inclination must be finite"),
            (
                "elapsed: 9654.951444789 s",
                "elapsed: -1 s",
                "elapsed time must be finite and positive",
            ),
        ];
        for (original, replacement, diagnostic) in cases {
            let invalid = VALID.replace(original, replacement);
            let error = parse_design(&invalid).expect_err("out-of-domain input must be rejected");
            assert!(error.starts_with("line "), "{error}");
            assert!(error.contains(diagnostic), "{error}");
        }
    }

    #[test]
    fn reports_missing_declarations_at_end_of_file() {
        let missing_field = VALID.replace("elapsed: 9654.951444789 s\n", "");
        let field_error = parse_design(&missing_field).expect_err("elapsed is required");
        assert!(field_error.starts_with("line "), "{field_error}");
        assert!(field_error.contains("missing `elapsed`"), "{field_error}");

        let missing_requirement = VALID.replace("require: position_return_error_km <= 1e-3\n", "");
        let requirement_error =
            parse_design(&missing_requirement).expect_err("all v0 requirements are required");
        assert!(
            requirement_error.starts_with("line "),
            "{requirement_error}"
        );
        assert!(requirement_error.contains("all three v0 requirements"));
    }

    #[test]
    fn rejects_a_dimensionally_wrong_length() {
        let invalid = VALID.replace("a: 9800 km", "a: 9800 m");
        assert!(parse_design(&invalid)
            .unwrap_err()
            .contains("expected `<number> km`"));
    }

    #[test]
    fn rejects_nonzero_j2_under_the_two_body_law() {
        let invalid = VALID.replace("j2=0.0", "j2=1e-3");
        assert!(parse_design(&invalid)
            .unwrap_err()
            .contains("two_body` law"));
    }

    #[test]
    fn rejects_unknown_variations_instead_of_ignoring_them() {
        let invalid = VALID.replace("universal_variables", "magic_infinite_solver");
        assert!(parse_design(&invalid)
            .unwrap_err()
            .contains("unknown candidate"));
    }

    #[test]
    fn both_existing_solvers_meet_the_declared_reference_case() {
        let design = parse_design(VALID).expect("valid design");
        let rows = evaluate(&design).expect("evaluation succeeds");
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| row.admissible), "{rows:#?}");
        assert_eq!(evaluated_case_outcome(&rows), "all_admissible");
        assert_eq!(
            aggregate_outcome(&[ReportCase::Evaluated(EvaluatedCase {
                input: "test.es".to_owned(),
                design: design.clone(),
                source_fingerprint: fnv1a64(VALID.as_bytes()),
                rows: rows.clone(),
            })]),
            "all_admissible"
        );
        assert!(rows
            .iter()
            .any(|row| row.metrics.newton_iterations.is_some()));
        assert!(rows.iter().any(|row| row.metrics.accepted_steps.is_some()));
        assert!(rows.iter().all(|row| {
            row.metrics
                .solver_disagreement_km
                .is_some_and(|error| error.is_finite())
        }));
    }

    #[test]
    fn an_overly_strict_position_constraint_rejects_both_candidates() {
        let constrained = VALID.replace(
            "position_return_error_km <= 1e-3",
            "position_return_error_km <= 1e-12",
        );
        let design = parse_design(&constrained).expect("syntactically valid stricter design");
        let rows = evaluate(&design).expect("both candidates execute");
        assert!(rows.iter().all(|row| !row.admissible), "{rows:#?}");
        assert_eq!(evaluated_case_outcome(&rows), "no_admissible_candidate");
        assert!(rows.iter().all(|row| row
            .rejection_reasons
            .iter()
            .any(|reason| { reason.contains("position_return_error_km") })));
    }

    #[test]
    fn records_a_nonconvergent_candidate_without_erasing_its_peer() {
        const NONCONVERGENT: &str = include_str!("../tests/fixtures/dopri_nonconvergent.es");
        let design = parse_design(NONCONVERGENT).expect("valid failure fixture");
        let rows =
            evaluate(&design).expect("candidate failures are outcomes, not evaluator errors");
        assert_eq!(rows.len(), 2);
        assert!(rows[0].admissible, "{:#?}", rows[0]);
        assert!(!rows[1].admissible, "{:#?}", rows[1]);
        assert_eq!(rows[1].status(), "failed");
        assert_eq!(evaluated_case_outcome(&rows), "partial");
        assert!(!rows[1].metrics.converged);
        assert!(rows[1]
            .rejection_reasons
            .iter()
            .any(|reason| { reason.contains("could not complete the propagation") }));
        assert!(!rows[1]
            .rejection_reasons
            .iter()
            .any(|reason| reason.contains("position_return_error_km")));

        let report = json_report(&[ReportCase::Evaluated(EvaluatedCase {
            input: "dopri_nonconvergent.es".to_owned(),
            design,
            source_fingerprint: fnv1a64(NONCONVERGENT.as_bytes()),
            rows,
        })]);
        assert!(report.contains("\"energy_drift_relative\":null"));
        assert!(report.contains("Dormand–Prince integrator could not complete the propagation"));
    }

    #[test]
    fn aggregates_cases_and_keeps_each_candidate_outcome() {
        let design = parse_design(VALID).expect("valid design");
        let rows = evaluate(&design).expect("evaluation succeeds");
        let cases = vec![
            ReportCase::Evaluated(EvaluatedCase {
                input: "case-one.es".to_owned(),
                design: design.clone(),
                source_fingerprint: fnv1a64(VALID.as_bytes()),
                rows: rows.clone(),
            }),
            ReportCase::Evaluated(EvaluatedCase {
                input: "cases/case-two.es".to_owned(),
                design,
                source_fingerprint: fnv1a64(VALID.as_bytes()),
                rows,
            }),
        ];
        let report = json_report(&cases);
        assert!(report.contains("eigenstate-orbit-report-v1"));
        assert!(report.contains(env!("EIGENSTATE_RUSTC_VERSION")));
        assert!(report.contains(env!("EIGENSTATE_TARGET")));
        assert!(report.contains("\"adapter\":\"helicity_astro::propagate\""));
        assert!(report.contains("\"adapter\":\"helicity_astro::integrate::integrate_j2\""));
        assert!(report.contains(&format!("\"j2\":{}", json_number(0.0))));
        assert!(report.contains(&format!("\"relative_tolerance\":{}", json_number(1e-12))));
        assert_eq!(report.matches("\"input_file\":").count(), 2);
        assert_eq!(
            report.matches("\"name\":\"universal_variables\"").count(),
            2
        );
        assert_eq!(report.matches("\"name\":\"dormand_prince54\"").count(), 2);
        assert!(report.contains("case-two.es"));
    }
}
