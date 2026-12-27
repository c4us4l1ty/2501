//! `eigenstate mind`: a non-neural substrate for Project 2501, written in .es.
//!
//! A mind program is a sequence of statements. Each one either ADMITS
//! knowledge through a checked gate or REFUSES it with a recorded reason.
//! Nothing is silently overwritten, and the admitted state is the replay of an
//! append-only log.
//!
//! ```text
//! mind newton_second
//! given mass = 10 kg
//! given force = 50 N
//! define acceleration = force / mass
//! ask acceleration : m/s^2
//! end
//! ```

pub mod expr;
pub mod knowledge;
pub mod store;
pub mod units;

use std::fs;
use std::path::PathBuf;

use knowledge::{Belief, Definition, Knowledge};
use store::Store;
use units::{dims_text, format_number, is_unit_name, parse_magnitude, parse_unit_expr};

const DEFAULT_STORE: &str = ".eigenstate-mind";
const KEYWORDS: [&str; 6] = ["mind", "given", "revise", "define", "ask", "end"];

#[derive(Debug, Clone)]
enum Statement {
    Given {
        name: String,
        number: String,
        unit: String,
    },
    Revise {
        name: String,
        number: String,
        unit: String,
    },
    Define {
        name: String,
        source: String,
    },
    Ask {
        name: String,
        unit: Option<String>,
    },
}

#[derive(Debug)]
struct Line {
    number: usize,
    raw: String,
    statement: Statement,
}

#[derive(Debug)]
struct Program {
    name: String,
    lines: Vec<Line>,
}

/// Entry point for `eigenstate mind [--store DIR] PROGRAM.es...`.
pub fn main_entry(args: Vec<String>) -> Result<(), String> {
    let mut store_directory = PathBuf::from(DEFAULT_STORE);
    let mut files = Vec::new();
    let mut arguments = args.into_iter();
    while let Some(argument) = arguments.next() {
        if argument == "--store" {
            let directory = arguments.next().ok_or("--store needs a directory")?;
            store_directory = PathBuf::from(directory);
        } else {
            files.push(argument);
        }
    }
    if files.is_empty() {
        return Err("usage: eigenstate mind [--store DIR] PROGRAM.es...".to_owned());
    }

    let store = Store::open(&store_directory)?;
    let mut knowledge = store.load()?;
    let mut refusals = 0;
    for file in &files {
        refusals += run_file(&store, &mut knowledge, file)?;
    }
    if refusals > 0 {
        return Err(format!(
            "{refusals} statement(s) refused; the refusals are recorded in {}",
            store.log_path().display()
        ));
    }
    Ok(())
}

fn run_file(store: &Store, knowledge: &mut Knowledge, path: &str) -> Result<usize, String> {
    let source =
        fs::read_to_string(path).map_err(|error| format!("could not read {path}: {error}"))?;
    let program = parse_program(&source).map_err(|error| format!("{path}: {error}"))?;
    println!("program: {} ({path})", program.name);
    let mut refusals = 0;
    for line in &program.lines {
        let provenance = format!("{path}:{}", line.number);
        let refused = execute(store, knowledge, &line.statement, &provenance, &line.raw)?;
        refusals += usize::from(refused);
    }
    Ok(refusals)
}

fn parse_program(source: &str) -> Result<Program, String> {
    let mut name: Option<String> = None;
    let mut lines = Vec::new();
    let mut ended = false;
    for (index, raw_line) in source.lines().enumerate() {
        let number = index + 1;
        let content = raw_line.split('#').next().unwrap_or("").trim();
        if content.is_empty() {
            continue;
        }
        if ended {
            return Err(format!("line {number}: nothing may follow 'end'"));
        }
        let (keyword, rest) = split_keyword(content);
        if name.is_none() {
            if keyword != "mind" || !is_identifier(rest) {
                return Err(format!(
                    "line {number}: a program must begin with 'mind <name>'"
                ));
            }
            name = Some(rest.to_owned());
            continue;
        }
        if keyword == "end" {
            if !rest.is_empty() {
                return Err(format!("line {number}: 'end' takes no arguments"));
            }
            ended = true;
            continue;
        }
        let statement =
            parse_statement(keyword, rest).map_err(|error| format!("line {number}: {error}"))?;
        lines.push(Line {
            number,
            raw: content.to_owned(),
            statement,
        });
    }
    match name {
        Some(name) if ended => Ok(Program { name, lines }),
        Some(_) => Err("missing 'end'".to_owned()),
        None => Err("empty program: expected 'mind <name>'".to_owned()),
    }
}

fn split_keyword(content: &str) -> (&str, &str) {
    match content.split_once(char::is_whitespace) {
        Some((keyword, rest)) => (keyword, rest.trim()),
        None => (content, ""),
    }
}

fn parse_statement(keyword: &str, rest: &str) -> Result<Statement, String> {
    match keyword {
        "given" | "revise" => {
            let (name, value) = split_assignment(rest)?;
            let (number, unit) = split_value(value)?;
            parse_magnitude(number)?;
            parse_unit_expr(unit)?;
            let number = number.to_owned();
            let unit = unit.to_owned();
            if keyword == "given" {
                Ok(Statement::Given { name, number, unit })
            } else {
                Ok(Statement::Revise { name, number, unit })
            }
        }
        "define" => {
            let (name, source) = split_assignment(rest)?;
            expr::parse(source)?;
            Ok(Statement::Define {
                name,
                source: source.to_owned(),
            })
        }
        "ask" => match rest.split_once(':') {
            Some((name, unit)) => {
                let unit = unit.trim();
                parse_unit_expr(unit)?;
                Ok(Statement::Ask {
                    name: checked_name(name.trim())?,
                    unit: Some(unit.to_owned()),
                })
            }
            None => Ok(Statement::Ask {
                name: checked_name(rest)?,
                unit: None,
            }),
        },
        other => Err(format!("unknown statement '{other}'")),
    }
}

fn split_assignment(rest: &str) -> Result<(String, &str), String> {
    let (name, value) = rest
        .split_once('=')
        .ok_or_else(|| "expected '<name> = <value>'".to_owned())?;
    Ok((checked_name(name.trim())?, value.trim()))
}

fn split_value(value: &str) -> Result<(&str, &str), String> {
    match value.split_once(char::is_whitespace) {
        Some((number, unit)) => Ok((number, unit.trim())),
        None => Err("expected '<number> <unit>'".to_owned()),
    }
}

fn checked_name(name: &str) -> Result<String, String> {
    if !is_identifier(name) {
        return Err(format!("invalid name '{name}'"));
    }
    if is_unit_name(name) || KEYWORDS.contains(&name) {
        return Err(format!("'{name}' is reserved"));
    }
    Ok(name.to_owned())
}

fn is_identifier(text: &str) -> bool {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {
            characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
        }
        _ => false,
    }
}

/// Runs one statement through the admissibility gate. Returns `true` when the
/// statement was refused, so the caller can count it.
fn execute(
    store: &Store,
    knowledge: &mut Knowledge,
    statement: &Statement,
    provenance: &str,
    raw: &str,
) -> Result<bool, String> {
    match statement {
        Statement::Given { name, number, unit } => {
            let candidate = Belief::from_text(number, unit, provenance)?;
            if let Some(existing) = knowledge.belief(name) {
                if existing.same_value_as(&candidate) {
                    println!("unchanged: {name} already holds this value");
                    return Ok(false);
                }
                let reason = format!("{name} is already known; use revise to supersede it");
                return refuse(store, provenance, raw, &reason);
            }
            if knowledge.contains(name) {
                let reason = format!("{name} is already defined as a derived quantity");
                return refuse(store, provenance, raw, &reason);
            }
            store.append(&[
                "given",
                name.as_str(),
                number.as_str(),
                unit.as_str(),
                provenance,
            ])?;
            knowledge.set_belief(name, candidate);
            println!("admitted: given {name} = {number} {unit}");
            Ok(false)
        }

        Statement::Revise { name, number, unit } => {
            let candidate = Belief::from_text(number, unit, provenance)?;
            let existing = match knowledge.belief(name).cloned() {
                Some(existing) => existing,
                None => {
                    let reason = if knowledge.contains(name) {
                        format!("{name} is derived; only given facts can be revised")
                    } else {
                        format!("{name} was never given; use given")
                    };
                    return refuse(store, provenance, raw, &reason);
                }
            };
            if existing.quantity.dims != candidate.quantity.dims {
                let reason = format!(
                    "dimension change for {name}: {} to {} is not a revision",
                    dims_text(existing.quantity.dims),
                    dims_text(candidate.quantity.dims)
                );
                return refuse(store, provenance, raw, &reason);
            }
            if existing.same_value_as(&candidate) {
                println!("unchanged: {name} already holds this value");
                return Ok(false);
            }
            let mut tentative = knowledge.clone();
            tentative.set_belief(name, candidate);
            if let Err(error) = tentative.check_consistency() {
                let reason =
                    format!("revision would leave derived quantities inconsistent: {error}");
                return refuse(store, provenance, raw, &reason);
            }
            store.append(&[
                "revise",
                name.as_str(),
                number.as_str(),
                unit.as_str(),
                provenance,
            ])?;
            *knowledge = tentative;
            println!("admitted: revise {name} = {number} {unit}");
            Ok(false)
        }

        Statement::Define { name, source } => {
            if let Some(existing) = knowledge.definition(name) {
                if existing.source == source.as_str() {
                    println!("unchanged: {name} is already defined as {source}");
                    return Ok(false);
                }
            }
            if knowledge.contains(name) {
                let reason = format!("{name} is already known");
                return refuse(store, provenance, raw, &reason);
            }
            let expression = expr::parse(source)?;
            let mut referenced = Vec::new();
            expr::names(&expression, &mut referenced);
            for dependency in &referenced {
                if !knowledge.contains(dependency) {
                    let reason = format!(
                        "unknown name '{dependency}': a definition may only use known quantities"
                    );
                    return refuse(store, provenance, raw, &reason);
                }
            }
            let value = match expr::evaluate(&expression, knowledge) {
                Ok(value) if value.si.is_finite() => value,
                Ok(_) => {
                    return refuse(
                        store,
                        provenance,
                        raw,
                        "the expression does not evaluate to a finite value",
                    )
                }
                Err(error) => return refuse(store, provenance, raw, &error),
            };
            store.append(&["define", name.as_str(), source.as_str(), provenance])?;
            knowledge.insert_definition(
                name,
                Definition {
                    source: source.clone(),
                    expr: expression,
                    provenance: provenance.to_owned(),
                },
            );
            println!("admitted: define {name} [{}]", dims_text(value.dims));
            Ok(false)
        }

        Statement::Ask { name, unit } => {
            let quantity = match knowledge.value_of(name) {
                Ok(quantity) => quantity,
                Err(error) => return refuse(store, provenance, raw, &error),
            };
            let (magnitude, display) = match unit {
                Some(text) => {
                    let expected = parse_unit_expr(text)?;
                    if expected.dims != quantity.dims {
                        let reason = format!(
                            "{name} has dimensions {} but {text} has dimensions {}",
                            dims_text(quantity.dims),
                            dims_text(expected.dims)
                        );
                        return refuse(store, provenance, raw, &reason);
                    }
                    (quantity.si / expected.scale, text.clone())
                }
                None => match knowledge.belief(name) {
                    Some(belief) => (belief.number, belief.unit_text.clone()),
                    None => (quantity.si, dims_text(quantity.dims)),
                },
            };
            if !magnitude.is_finite() {
                return refuse(store, provenance, raw, "the result is not finite");
            }
            let value = if display == "dimensionless" {
                format_number(magnitude)
            } else {
                format!("{} {display}", format_number(magnitude))
            };
            println!("answer: {name} = {value}");
            if let Some(definition) = knowledge.definition(name) {
                println!(
                    "derivation: {name} = {}",
                    knowledge.render(&definition.expr)
                );
                println!("defined at: {}", definition.provenance);
            } else if let Some(belief) = knowledge.belief(name) {
                println!("given at: {}", belief.provenance);
            }
            Ok(false)
        }
    }
}

fn refuse(store: &Store, provenance: &str, raw: &str, reason: &str) -> Result<bool, String> {
    store.append(&["refused", provenance, raw, reason])?;
    println!("refused: {provenance}: {reason}");
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mind::store::HEADER;

    #[test]
    fn programs_need_a_header_and_terminator() {
        assert!(parse_program("given mass = 1 kg\nend\n").is_err());
        assert!(parse_program("mind demo\ngiven mass = 1 kg\n").is_err());
        assert!(parse_program("mind demo\ngiven mass = 1 kg\nend\n").is_ok());
    }

    #[test]
    fn statements_after_end_are_rejected() {
        assert!(parse_program("mind demo\nend\nask mass\n").is_err());
    }

    #[test]
    fn reserved_and_unit_names_are_rejected() {
        assert!(checked_name("N").is_err());
        assert!(checked_name("given").is_err());
        assert!(checked_name("2fast").is_err());
        assert!(checked_name("force").is_ok());
    }

    #[test]
    fn header_matches_the_log_format() {
        assert!(HEADER.starts_with("eigenstate-mind-log"));
    }
}
