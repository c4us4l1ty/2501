//! Executable-model admission for the normalized S4a induction prototype.
//!
//! A model is data: a target, input names, a feature AST, fitted coefficients,
//! and the exact training and held-out observation ids. The `.es` induction
//! library constructs and fits that data. This module is the trusted kernel
//! check: it evaluates the supplied AST and verifies the declared error gates
//! on admission and again on replay. It does not search for or fit models.
//!
//! The first prototype intentionally accepts only dimensionless observations.
//! Physical-unit models need an explicit dimension inference rule for constants
//! and transcendental functions; assuming one here would be misleading.

use std::collections::BTreeSet;

use super::fit::Observation;
use super::knowledge::Knowledge;
use super::lang::Value;
use super::units::Dims;

#[derive(Clone, Debug)]
pub struct Model {
    pub id: String,
    pub target: String,
    pub inputs: Vec<String>,
    pub features: Value,
    pub coefficients: Vec<f64>,
    pub training: Vec<String>,
    pub held_out: Vec<String>,
    pub train_limit: f64,
    pub held_limit: f64,
    pub provenance: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EvidenceMetrics {
    pub largest: f64,
    pub rmse: f64,
    pub residual: f64,
    pub count: usize,
}

fn valid_name(name: &str) -> bool {
    let mut characters = name.chars();
    match characters.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {
            characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
        }
        _ => false,
    }
}

pub fn name_list(text: &str) -> Result<Vec<String>, String> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    text.split(',')
        .map(|name| {
            if valid_name(name) {
                Ok(name.to_owned())
            } else {
                Err(format!("invalid model name '{name}'"))
            }
        })
        .collect()
}

pub fn coefficients_text(coefficients: &[f64]) -> String {
    coefficients
        .iter()
        .map(f64::to_string)
        .collect::<Vec<String>>()
        .join(",")
}

pub fn parse_coefficients(text: &str) -> Result<Vec<f64>, String> {
    if text.is_empty() {
        return Err("a model needs at least one coefficient".to_owned());
    }
    text.split(',')
        .map(|text| {
            let value = text
                .parse::<f64>()
                .map_err(|_| format!("invalid model coefficient '{text}'"))?;
            if value.is_finite() {
                Ok(value)
            } else {
                Err("model coefficients must be finite".to_owned())
            }
        })
        .collect()
}

/// Render the restricted feature AST as a literal accepted by `lang::parse_literal`.
/// Names are identifiers, so no string escaping is needed in this representation.
pub fn features_text(features: &Value) -> Result<String, String> {
    feature_text(features)
}

fn feature_text(value: &Value) -> Result<String, String> {
    match value {
        Value::Sym(text) if valid_name(text) => Ok(format!("\"{text}\"")),
        Value::Int(number) => Ok(number.to_string()),
        Value::List(items) => {
            let mut parts = Vec::with_capacity(items.len());
            for item in items {
                parts.push(feature_text(item)?);
            }
            Ok(format!("[{}]", parts.join(", ")))
        }
        _ => Err("model features may contain only names, integers, and lists".to_owned()),
    }
}

/// Fields used by the append-only `model` record. The feature field is escaped
/// by the store just like definition text.
pub fn record_fields(model: &Model) -> Result<Vec<String>, String> {
    Ok(vec![
        "model".to_owned(),
        model.id.clone(),
        model.target.clone(),
        model.inputs.join(","),
        features_text(&model.features)?,
        coefficients_text(&model.coefficients),
        model.training.join(","),
        model.held_out.join(","),
        model.train_limit.to_string(),
        model.held_limit.to_string(),
        model.provenance.clone(),
    ])
}

fn expect_len(items: &[Value], len: usize, what: &str) -> Result<(), String> {
    if items.len() == len {
        Ok(())
    } else {
        Err(format!("{what} has the wrong number of items"))
    }
}

fn finite(value: f64) -> Option<f64> {
    if value.is_finite() {
        Some(value)
    } else {
        None
    }
}

/// Evaluate one feature against one observation. `Ok(None)` means a numerical
/// domain/overflow failure that a search can reject; malformed ASTs are errors.
fn eval_feature(
    feature: &Value,
    observation: &Observation,
    inputs: &[String],
) -> Result<Option<f64>, String> {
    let Value::List(items) = feature else {
        return Err("a feature must be a list".to_owned());
    };
    let Some(Value::Sym(tag)) = items.first() else {
        return Err("a feature needs a symbolic tag".to_owned());
    };
    match tag.as_str() {
        "const" => {
            expect_len(items, 1, "const feature")?;
            Ok(Some(1.0))
        }
        "var" => {
            expect_len(items, 2, "var feature")?;
            let Some(Value::Sym(name)) = items.get(1) else {
                return Err("var feature needs a name".to_owned());
            };
            if !inputs.contains(name) {
                return Err(format!("feature names unknown input '{name}'"));
            }
            let measured = observation
                .values
                .get(name)
                .ok_or_else(|| format!("observation does not measure input '{name}'"))?;
            Ok(finite(measured.si))
        }
        "pow" => {
            expect_len(items, 3, "pow feature")?;
            let Some(Value::Int(exponent)) = items.get(2) else {
                return Err("pow feature needs an integer exponent".to_owned());
            };
            let exponent = i32::try_from(*exponent)
                .map_err(|_| "pow feature exponent is out of range".to_owned())?;
            if !(-16..=16).contains(&exponent) {
                return Err("pow feature exponent is outside -16..=16".to_owned());
            }
            let Some(base) = eval_feature(&items[1], observation, inputs)? else {
                return Ok(None);
            };
            Ok(finite(base.powi(exponent)))
        }
        "exp" | "log" | "sqrt" | "neg" => {
            expect_len(items, 2, "unary feature")?;
            let Some(value) = eval_feature(&items[1], observation, inputs)? else {
                return Ok(None);
            };
            let result = match tag.as_str() {
                "exp" => value.exp(),
                "log" if value > 0.0 => value.ln(),
                "log" => return Ok(None),
                "sqrt" if value >= 0.0 => value.sqrt(),
                "sqrt" => return Ok(None),
                "neg" => -value,
                _ => unreachable!(),
            };
            Ok(finite(result))
        }
        "add" | "sub" | "mul" | "div" => {
            expect_len(items, 3, "binary feature")?;
            let left = eval_feature(&items[1], observation, inputs)?;
            let right = eval_feature(&items[2], observation, inputs)?;
            let (Some(left), Some(right)) = (left, right) else {
                return Ok(None);
            };
            if tag == "div" && right == 0.0 {
                return Ok(None);
            }
            let result = match tag.as_str() {
                "add" => left + right,
                "sub" => left - right,
                "mul" => left * right,
                "div" => left / right,
                _ => unreachable!(),
            };
            Ok(finite(result))
        }
        other => Err(format!("unknown model feature '{other}'")),
    }
}

fn predict(model: &Model, observation: &Observation) -> Result<f64, String> {
    let Value::List(features) = &model.features else {
        return Err("model features must be a list".to_owned());
    };
    let mut prediction = 0.0;
    for (feature, coefficient) in features.iter().zip(&model.coefficients) {
        let value = eval_feature(feature, observation, &model.inputs)?
            .ok_or_else(|| "a model feature is outside its numeric domain".to_owned())?;
        prediction += coefficient * value;
        if !prediction.is_finite() {
            return Err("model prediction is not finite".to_owned());
        }
    }
    Ok(prediction)
}

fn verify_evidence(
    knowledge: &Knowledge,
    model: &Model,
    ids: &[String],
) -> Result<EvidenceMetrics, String> {
    if ids.is_empty() {
        return Err("model evidence id list is empty".to_owned());
    }
    let mut largest: f64 = 0.0;
    let mut sum_squared = 0.0;
    for id in ids {
        let observation = knowledge
            .observation(id)
            .ok_or_else(|| format!("model cites unknown observation '{id}'"))?;
        for name in std::iter::once(&model.target).chain(model.inputs.iter()) {
            let measured = observation
                .values
                .get(name)
                .ok_or_else(|| format!("observation '{id}' does not measure '{name}'"))?;
            if measured.dims != Dims::NONE {
                return Err(format!(
                    "model '{id}' uses dimensioned input '{name}'; the normalized model gate requires dimensionless observations"
                ));
            }
        }
        let actual = observation
            .values
            .get(&model.target)
            .map(|measured| measured.si)
            .ok_or_else(|| format!("observation '{id}' does not measure its target"))?;
        if !actual.is_finite() || actual == 0.0 {
            return Err(format!("observation '{id}' has an invalid target value"));
        }
        let predicted = predict(model, observation)?;
        let error = (predicted - actual) / actual;
        if !error.is_finite() {
            return Err(format!("observation '{id}' has a non-finite model error"));
        }
        largest = largest.max(error.abs());
        sum_squared += error * error;
    }
    let count = ids.len();
    let rmse = (sum_squared / count as f64).sqrt();
    let residual = if count > model.coefficients.len() {
        (sum_squared / (count - model.coefficients.len()) as f64).sqrt()
    } else {
        0.0
    };
    Ok(EvidenceMetrics {
        largest,
        rmse,
        residual,
        count,
    })
}

fn validate_shape(model: &Model) -> Result<(), String> {
    if !valid_name(&model.id) || !valid_name(&model.target) {
        return Err("model id and target must be identifiers".to_owned());
    }
    let mut inputs = BTreeSet::new();
    for input in &model.inputs {
        if !valid_name(input) || !inputs.insert(input.clone()) {
            return Err("model inputs must be unique identifiers".to_owned());
        }
    }
    if inputs.contains(&model.target) {
        return Err("the target cannot also be an input".to_owned());
    }
    let Value::List(features) = &model.features else {
        return Err("model features must be a list".to_owned());
    };
    if features.is_empty() || features.len() != model.coefficients.len() {
        return Err("model needs one coefficient per feature".to_owned());
    }
    if model.coefficients.iter().any(|value| !value.is_finite()) {
        return Err("model coefficients must be finite".to_owned());
    }
    if !model.train_limit.is_finite()
        || !model.held_limit.is_finite()
        || model.train_limit < 0.0
        || model.held_limit < 0.0
    {
        return Err("model error limits must be finite and nonnegative".to_owned());
    }
    let training: BTreeSet<&String> = model.training.iter().collect();
    let held: BTreeSet<&String> = model.held_out.iter().collect();
    if training.len() != model.training.len() || held.len() != model.held_out.len() {
        return Err("model evidence ids must be unique".to_owned());
    }
    if training.intersection(&held).next().is_some() {
        return Err("training and held-out observations must be disjoint".to_owned());
    }
    if model.training.len() < 4 || model.training.len() <= model.coefficients.len() {
        return Err(
            "model needs at least four training records and a residual degree of freedom"
                .to_owned(),
        );
    }
    if model.held_out.is_empty() {
        return Err("model needs held-out evidence".to_owned());
    }
    Ok(())
}

/// Re-check a model against exactly its cited observations. Returns training and
/// held-out diagnostics only after both declared error gates pass.
pub fn verify_model(
    knowledge: &Knowledge,
    model: &Model,
) -> Result<(EvidenceMetrics, EvidenceMetrics), String> {
    validate_shape(model)?;
    let training = verify_evidence(knowledge, model, &model.training)
        .map_err(|reason| format!("training evidence: {reason}"))?;
    let held = verify_evidence(knowledge, model, &model.held_out)
        .map_err(|reason| format!("held-out evidence: {reason}"))?;
    if training.largest > model.train_limit || training.rmse > model.train_limit {
        return Err(format!(
            "training error exceeds the declared limit {:.6}",
            model.train_limit
        ));
    }
    if held.largest > model.held_limit || held.rmse > model.held_limit {
        return Err(format!(
            "held-out error exceeds the declared limit {:.6}",
            model.held_limit
        ));
    }
    Ok((training, held))
}
