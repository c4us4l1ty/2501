//! `eigenstate mind`: the Eigenstate substrate for Project 2501, written in .es.
//!
//! A mind program is a sequence of statements. Each one either ADMITS
//! knowledge through a checked gate or REFUSES it with a recorded reason.
//! Nothing is silently overwritten, and the admitted state is the replay of an
//! append-only log.
//!
//! ```text
//! mind expansion
//! use "lib/materials.es"
//! fact heated(iron)
//! rule r_joints joints(X) if expands(X), structural(X)
//! derive 5
//! query joints(X)
//! end
//! ```

pub mod engine;
pub mod expr;
pub mod fit;
pub mod knowledge;
pub mod lang;
pub mod logic;
pub mod model;
pub mod sha256;
pub mod store;
pub mod units;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use engine::{answer_text, answers_from, derive_outcome, goals_value, refuse, value_text, Machine};
use fit::{check_law, describe_claim, is_positive, Measured, Observation};
use knowledge::{Belief, Definition, Fact, Knowledge, Origin, RuleDef};
use lang::{parse_function, parse_isolated_invocation, strip_comment, Function, Value};
use logic::{Arg, Atom};
use store::Store;
use units::{dims_text, format_number, is_unit_name, parse_magnitude, parse_unit_expr};

const DEFAULT_STORE: &str = ".eigenstate-mind";
const KEYWORDS: [&str; 20] = [
    "mind",
    "given",
    "revise",
    "define",
    "ask",
    "end",
    "fact",
    "rule",
    "query",
    "derive",
    "use",
    "forbid",
    "explain",
    "observe",
    "fit",
    "claim",
    "laws",
    "models",
    "run",
    "run_isolated",
];
const MAX_DERIVE_BUDGET: usize = 1000;
const MAX_USE_DEPTH: usize = 8;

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
    Fact {
        atom: Atom,
    },
    Rule {
        name: String,
        source: String,
        head: Atom,
        body: Vec<Atom>,
    },
    Query {
        goals: Vec<Atom>,
    },
    Derive {
        budget: usize,
    },
    Observe {
        id: String,
        source: String,
    },
    Fit {
        target: String,
        inputs: Vec<String>,
    },
    Run {
        name: String,
        args: Vec<Value>,
    },
    RunIsolated {
        training_ids: Vec<String>,
        training: (String, Vec<Value>),
        continuation: (String, Vec<Value>),
    },
    Claim {
        target: String,
        inputs: Vec<String>,
        exponents: Vec<i32>,
        constant: f64,
    },
    Laws,
    Models,
    Def {
        name: String,
        source: String,
        func: Function,
    },
    Forbid {
        atom: Atom,
    },
    Explain {
        atom: Atom,
    },
    Use {
        path: String,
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
    let mut expected_head: Option<String> = None;
    let mut files = Vec::new();
    let mut arguments = args.into_iter();
    while let Some(argument) = arguments.next() {
        if argument == "--store" {
            let directory = arguments.next().ok_or("--store needs a directory")?;
            store_directory = PathBuf::from(directory);
        } else if argument == "--expect-head" {
            let head = arguments
                .next()
                .ok_or("--expect-head needs the log head recorded by an earlier run")?;
            expected_head = Some(head);
        } else {
            files.push(argument);
        }
    }
    if files.is_empty() {
        return Err("usage: eigenstate mind [--store DIR] PROGRAM.es...".to_owned());
    }

    let store = Store::open(&store_directory)?;
    if let Some(expected) = &expected_head {
        // Checked before anything runs, so a changed log admits nothing.
        if store.head() != *expected {
            return Err(format!(
                "the log head is {}, but --expect-head is {expected}: the log has changed since that head was recorded",
                store.head()
            ));
        }
    }
    let mut knowledge = store.load()?;
    let mut refusals = 0;
    for file in &files {
        refusals += run_file(&store, &mut knowledge, file, 0)?;
    }
    println!("log head: {}", store.head());
    if refusals > 0 {
        return Err(format!(
            "{refusals} statement(s) refused; the refusals are recorded in {}",
            store.log_path().display()
        ));
    }
    Ok(())
}

fn run_file(
    store: &Store,
    knowledge: &mut Knowledge,
    path: &str,
    depth: usize,
) -> Result<usize, String> {
    let source =
        fs::read_to_string(path).map_err(|error| format!("could not read {path}: {error}"))?;
    let program = parse_program(&source).map_err(|error| format!("{path}: {error}"))?;
    println!("program: {} ({path})", program.name);
    let mut refusals = 0;
    for line in &program.lines {
        let provenance = format!("{path}:{}", line.number);
        let refused = match &line.statement {
            Statement::Use { path: relative } => run_use(
                store,
                knowledge,
                path,
                relative,
                &provenance,
                &line.raw,
                depth,
            )?,
            statement => execute(store, knowledge, statement, &provenance, &line.raw)?,
        };
        refusals += usize::from(refused);
    }
    Ok(refusals)
}

/// Loads a library relative to the file that names it. A library is an
/// ordinary program, so its statements pass through the same gate.
fn run_use(
    store: &Store,
    knowledge: &mut Knowledge,
    using_path: &str,
    relative: &str,
    provenance: &str,
    raw: &str,
    depth: usize,
) -> Result<bool, String> {
    if depth >= MAX_USE_DEPTH {
        return refuse(
            store,
            provenance,
            raw,
            "library nesting is too deep (cycle?)",
        );
    }
    let base = Path::new(using_path).parent().unwrap_or(Path::new("."));
    let target = base.join(relative);
    if !target.is_file() {
        let reason = format!("library {} does not exist", target.display());
        return refuse(store, provenance, raw, &reason);
    }
    let target_text = target.to_string_lossy().into_owned();
    println!("use: {target_text}");
    let refusals = run_file(store, knowledge, &target_text, depth + 1)?;
    Ok(refusals > 0)
}

fn parse_program(source: &str) -> Result<Program, String> {
    let raw_lines: Vec<&str> = source.lines().collect();
    let mut name: Option<String> = None;
    let mut lines = Vec::new();
    let mut ended = false;
    let mut index = 0;
    while index < raw_lines.len() {
        let number = index + 1;
        let raw_line = raw_lines[index];
        index += 1;
        let content = strip_comment(raw_line).trim();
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
        if keyword == "def" {
            // A definition runs to its own 'end'. Blocks inside it are counted
            // so that their 'end' lines do not close the definition early.
            let mut block = vec![raw_line.to_owned()];
            let mut depth = 1;
            loop {
                if index >= raw_lines.len() {
                    return Err(format!("line {number}: definition is missing its 'end'"));
                }
                let block_line = raw_lines[index];
                index += 1;
                block.push(block_line.to_owned());
                match split_keyword(strip_comment(block_line).trim()).0 {
                    "if" | "for" => depth += 1,
                    "end" => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let text = block.join("\n");
            let func = parse_function(&text).map_err(|error| format!("line {number}: {error}"))?;
            lines.push(Line {
                number,
                raw: content.to_owned(),
                statement: Statement::Def {
                    name: func.name.clone(),
                    source: text,
                    func,
                },
            });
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
        "fact" => Ok(Statement::Fact {
            atom: logic::parse_atom(rest)?,
        }),
        "rule" => {
            let parsed = logic::parse_rule(rest)?;
            Ok(Statement::Rule {
                name: parsed.name,
                source: rest.to_owned(),
                head: parsed.head,
                body: parsed.body,
            })
        }
        "observe" => {
            let (id, source) = rest.split_once(':').ok_or_else(|| {
                "expected 'observe <id>: <name> = <number> <unit>, ...'".to_owned()
            })?;
            let id = checked_name(id.trim())?;
            let source = source.trim();
            parse_measurements(source)?;
            Ok(Statement::Observe {
                id,
                source: source.to_owned(),
            })
        }
        "fit" => {
            let (target, inputs) = rest
                .split_once(" from ")
                .ok_or_else(|| "expected 'fit <target> from <name>, <name>'".to_owned())?;
            let target = checked_name(target.trim())?;
            let inputs = checked_names(inputs)?;
            Ok(Statement::Fit { target, inputs })
        }
        "run" => {
            let (name, args) = lang::parse_invocation(rest)?;
            Ok(Statement::Run { name, args })
        }
        "run_isolated" => {
            let lang::IsolatedInvocation {
                training_ids,
                training,
                continuation,
            } = parse_isolated_invocation(rest)?;
            let training_ids = training_ids
                .into_iter()
                .map(|id| checked_name(&id))
                .collect::<Result<Vec<String>, String>>()?;
            if training_ids.is_empty() {
                return Err("run_isolated needs at least one training observation id".to_owned());
            }
            reject_repeats(&training_ids)?;
            Ok(Statement::RunIsolated {
                training_ids,
                training,
                continuation,
            })
        }
        "claim" => {
            let (head, constant) = rest.rsplit_once(" constant ").ok_or_else(|| {
                "expected 'claim <target> from <name>^<n>, ... constant <number>'".to_owned()
            })?;
            let (target, factors) = head
                .split_once(" from ")
                .ok_or_else(|| "expected 'claim <target> from <name>^<n>, ...'".to_owned())?;
            let target = checked_name(target.trim())?;
            let mut inputs = Vec::new();
            let mut exponents = Vec::new();
            for factor in factors.split(',') {
                let (name, exponent) = factor.trim().split_once('^').ok_or_else(|| {
                    format!(
                        "'{}' needs an integer exponent, as in mass^1",
                        factor.trim()
                    )
                })?;
                inputs.push(checked_name(name.trim())?);
                exponents.push(
                    exponent
                        .trim()
                        .parse::<i32>()
                        .map_err(|_| format!("'{}' is not an integer exponent", exponent.trim()))?,
                );
            }
            let constant_text = constant.trim();
            let constant: f64 = constant_text
                .parse()
                .map_err(|_| format!("'{constant_text}' is not a number"))?;
            reject_repeats(&inputs)?;
            Ok(Statement::Claim {
                target,
                inputs,
                exponents,
                constant,
            })
        }
        "laws" => {
            if !rest.is_empty() {
                return Err("'laws' takes no arguments".to_owned());
            }
            Ok(Statement::Laws)
        }
        "models" => {
            if !rest.is_empty() {
                return Err("'models' takes no arguments".to_owned());
            }
            Ok(Statement::Models)
        }
        "query" => Ok(Statement::Query {
            goals: logic::parse_conjunction(rest)?,
        }),
        "derive" => {
            let budget: usize = rest
                .parse()
                .map_err(|_| format!("'derive' needs a round budget, not '{rest}'"))?;
            if budget == 0 || budget > MAX_DERIVE_BUDGET {
                return Err(format!(
                    "the round budget must be between 1 and {MAX_DERIVE_BUDGET}"
                ));
            }
            Ok(Statement::Derive { budget })
        }
        "forbid" => {
            let atom = logic::parse_atom(rest)?;
            if !atom.is_ground() {
                return Err(format!(
                    "'{rest}' has variables; forbidden atoms must be ground"
                ));
            }
            Ok(Statement::Forbid { atom })
        }
        "explain" => {
            let atom = logic::parse_atom(rest)?;
            if !atom.is_ground() {
                return Err(format!(
                    "'{rest}' has variables; explain needs a ground fact"
                ));
            }
            Ok(Statement::Explain { atom })
        }
        "use" => {
            let path = rest
                .strip_prefix('"')
                .and_then(|inner| inner.strip_suffix('"'))
                .ok_or_else(|| "'use' takes a quoted path, e.g. use \"lib/x.es\"".to_owned())?;
            Ok(Statement::Use {
                path: path.to_owned(),
            })
        }
        other => Err(format!("unknown statement '{other}'")),
    }
}

/// Parses `name = number unit, name = number unit, ...` into measured values.
/// Each name may appear once, and every value is checked to parse.
fn parse_measurements(
    source: &str,
) -> Result<std::collections::BTreeMap<String, Measured>, String> {
    let mut values = std::collections::BTreeMap::new();
    for part in source.split(',') {
        let (name, value) = split_assignment(part.trim())?;
        let (number, unit) = split_value(value)?;
        let magnitude = parse_magnitude(number)?;
        let unit = parse_unit_expr(unit)?;
        if values.contains_key(&name) {
            return Err(format!("{name} is measured twice in one observation"));
        }
        values.insert(
            name,
            Measured {
                number: magnitude,
                unit_text: unit.text,
                si: magnitude * unit.scale,
                dims: unit.dims,
            },
        );
    }
    if values.is_empty() {
        return Err("an observation needs at least one measurement".to_owned());
    }
    Ok(values)
}

fn parse_observation(source: &str, provenance: &str) -> Result<Observation, String> {
    Ok(Observation {
        provenance: provenance.to_owned(),
        values: parse_measurements(source)?,
    })
}

fn checked_names(text: &str) -> Result<Vec<String>, String> {
    let names = text
        .split(',')
        .map(|name| checked_name(name.trim()))
        .collect::<Result<Vec<String>, String>>()?;
    reject_repeats(&names)?;
    Ok(names)
}

fn reject_repeats(names: &[String]) -> Result<(), String> {
    for (index, name) in names.iter().enumerate() {
        if names[..index].contains(name) {
            return Err(format!("{name} is listed twice"));
        }
    }
    Ok(())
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

        Statement::Observe { id, source } => {
            let observation = match parse_observation(source, provenance) {
                Ok(observation) => observation,
                Err(reason) => return refuse(store, provenance, raw, &reason),
            };
            if let Some(existing) = knowledge.observation(id) {
                if existing.same_values(&observation) {
                    println!("unchanged: observation {id} is already recorded");
                    return Ok(false);
                }
                let reason =
                    format!("observation {id} is already recorded; observations are not revised");
                return refuse(store, provenance, raw, &reason);
            }
            for (var, measured) in &observation.values {
                if !is_positive(measured.si) {
                    let reason = format!(
                        "{var} must be positive, but the observation gives {} {}",
                        format_number(measured.number),
                        measured.unit_text
                    );
                    return refuse(store, provenance, raw, &reason);
                }
                if let Some(dims) = knowledge.dims_of(var) {
                    if dims != measured.dims {
                        let reason = format!(
                            "{var} has dimensions {} in earlier observations but {} here",
                            dims_text(dims),
                            dims_text(measured.dims)
                        );
                        return refuse(store, provenance, raw, &reason);
                    }
                }
            }
            let vars: Vec<String> = observation.values.keys().cloned().collect();
            store.append(&[
                "observe",
                id.as_str(),
                store::escape(source).as_str(),
                provenance,
            ])?;
            println!(
                "admitted: observe {id} ({}) at {}",
                vars.join(", "),
                observation.provenance
            );
            knowledge.insert_observation(id, observation);
            // Observations are data and are always admitted. A new one that
            // falsifies a usable law retires that law, on record.
            for (key, law) in knowledge.laws_over(&vars) {
                let mut law_vars = law.inputs.clone();
                law_vars.push(law.target.clone());
                let evidence = knowledge.observations_with(&law_vars);
                if let Err(reason) = check_law(
                    &evidence,
                    &law.target,
                    &law.inputs,
                    &law.exponents,
                    law.constant,
                ) {
                    store.append(&["contradicted", key.as_str(), id.as_str(), provenance])?;
                    println!("contradicted: law {key} by observation {id}: {reason}");
                    knowledge.contradict(&key, id)?;
                }
            }
            Ok(false)
        }

        Statement::Fit { target, inputs } => {
            let accepted = {
                let mut machine = Machine::new(knowledge, store, provenance, raw);
                if !machine.has_function("fit_laws") {
                    return refuse(
                        store,
                        provenance,
                        raw,
                        "no fitting engine is admitted; use lib/fit.es",
                    );
                }
                let names =
                    Value::List(inputs.iter().map(|name| Value::Sym(name.clone())).collect());
                let value = machine.call("fit_laws", vec![Value::Sym(target.clone()), names])?;
                match value {
                    Value::Int(count) => count,
                    other => {
                        return Err(format!(
                            "fit_laws must return a count, not {}",
                            other.kind()
                        ))
                    }
                }
            };
            // Refused candidates are the search's negative knowledge, not errors,
            // so a fit never makes the run exit 1.
            let from = inputs.join(", ");
            if accepted == 0 {
                println!("fit {target} from {from}: no admissible candidate");
            } else {
                println!("fit {target} from {from}: {accepted} law(s) accepted");
            }
            Ok(false)
        }

        Statement::Run { name, args } => {
            // `run` is generic Eigenstate procedure invocation, not an
            // admission operation. Any gate refusal made by the procedure is
            // still reported through the ordinary refusal count.
            let (value, refused, erasure) = {
                let mut machine = Machine::new(knowledge, store, provenance, raw);
                if !machine.has_function(name) {
                    return refuse(
                        store,
                        provenance,
                        raw,
                        &format!("no evaluation procedure named '{name}'"),
                    );
                }
                let value = machine.call(name, args.clone())?;
                let refused = machine.refusals() > 0;
                let erasure = machine.erasure_cost();
                (value, refused, erasure)
            };
            println!("run {name}: {}", value_text(&value)?);
            println!(
                "erasure: {} event(s), {} bit(s)",
                erasure.events, erasure.bits
            );
            Ok(refused)
        }

        Statement::RunIsolated {
            training_ids,
            training,
            continuation,
        } => {
            let allowed = training_ids.iter().cloned().collect::<BTreeSet<String>>();
            let mut isolated_knowledge = knowledge.isolated_observation_view(&allowed);
            let (candidate, isolated_refused, fuel, allocated, erasure) = {
                let mut machine =
                    Machine::new_isolated(&mut isolated_knowledge, store, provenance, raw, allowed);
                if !machine.has_function(&training.0) {
                    return refuse(
                        store,
                        provenance,
                        raw,
                        &format!("no evaluation procedure named '{}'", training.0),
                    );
                }
                let value = machine.call(&training.0, training.1.clone())?;
                let refused = machine.refusals() > 0;
                let (fuel, allocated) = machine.remaining_budget();
                let erasure = machine.erasure_cost();
                (value, refused, fuel, allocated, erasure)
            };
            println!("isolated {}: {}", training.0, value_text(&candidate)?);

            // The continuation is the explicit authorization to use the full
            // observation set. It receives the isolated result as argument 0.
            let (value, continuation_refused, erasure) = {
                let mut machine = Machine::new_continuation(
                    knowledge, store, provenance, raw, fuel, allocated, erasure,
                );
                if !machine.has_function(&continuation.0) {
                    return refuse(
                        store,
                        provenance,
                        raw,
                        &format!("no evaluation procedure named '{}'", continuation.0),
                    );
                }
                let mut args = Vec::with_capacity(continuation.1.len() + 1);
                args.push(candidate);
                args.extend(continuation.1.clone());
                let value = machine.call(&continuation.0, args)?;
                let refused = machine.refusals() > 0;
                let erasure = machine.erasure_cost();
                (value, refused, erasure)
            };
            println!("run {}: {}", continuation.0, value_text(&value)?);
            println!(
                "erasure: {} event(s), {} bit(s)",
                erasure.events, erasure.bits
            );
            Ok(isolated_refused || continuation_refused)
        }

        Statement::Claim {
            target,
            inputs,
            exponents,
            constant,
        } => {
            let refusals = {
                let mut machine = Machine::new(knowledge, store, provenance, raw);
                machine.admit_law(target, inputs, exponents, *constant)?;
                machine.refusal_count()
            };
            Ok(refusals > 0)
        }

        Statement::Laws => {
            let laws = knowledge.laws();
            if laws.is_empty() {
                println!("laws: none admitted");
            }
            for (key, law) in laws {
                let description =
                    describe_claim(&law.target, &law.inputs, &law.exponents, law.constant);
                let evidence = law.evidence.join(", ");
                match &law.contradicted {
                    None => println!(
                        "law {key}: {description} (usable; evidence: {evidence}; basis: tested within {:.0}% on {} observation(s); from {})",
                        fit::TOLERANCE * 100.0,
                        law.evidence.len(),
                        law.provenance
                    ),
                    Some(observation) => println!(
                        "law {key}: {description} (contradicted by {observation}; from {})",
                        law.provenance
                    ),
                }
            }
            Ok(false)
        }

        Statement::Models => {
            let models = knowledge.models();
            if models.is_empty() {
                println!("models: none admitted");
            }
            for (id, model) in models {
                println!(
                    "model {id}: target {}; inputs [{}]; training [{}]; held-out [{}]; from {}",
                    model.target,
                    model.inputs.join(", "),
                    model.training.join(", "),
                    model.held_out.join(", "),
                    model.provenance
                );
            }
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
                println!("basis: computed from its inputs; dimensions checked");
            } else if let Some(belief) = knowledge.belief(name) {
                println!("given at: {}", belief.provenance);
                println!("basis: assumed (given; nothing checks it against other statements)");
            }
            Ok(false)
        }

        Statement::Fact { atom } => {
            if !atom.is_ground() {
                let reason = format!("'{raw}' has variables; facts must be ground");
                return refuse(store, provenance, raw, &reason);
            }
            let args: Vec<String> = atom
                .args
                .iter()
                .map(|arg| match arg {
                    Arg::Const(constant) => constant.clone(),
                    Arg::Var(name) => name.clone(),
                })
                .collect();
            if let Some(arity) = knowledge.arity_of(&atom.pred) {
                if arity != args.len() {
                    let reason = format!(
                        "{} is used with {arity} argument(s) elsewhere, not {}",
                        atom.pred,
                        args.len()
                    );
                    return refuse(store, provenance, raw, &reason);
                }
            }
            let key = logic::key(&atom.pred, &args);
            if knowledge.fact(&key).is_some() {
                println!("unchanged: {key} already holds");
                return Ok(false);
            }
            if knowledge.is_forbidden(&key) {
                let reason = format!("{key} is forbidden");
                return refuse(store, provenance, raw, &reason);
            }
            let args_csv = args.join(",");
            store.append(&["fact", atom.pred.as_str(), args_csv.as_str(), provenance])?;
            knowledge.insert_fact(Fact {
                key: key.clone(),
                pred: atom.pred.clone(),
                args,
                origin: Origin::Given {
                    provenance: provenance.to_owned(),
                },
            });
            println!("admitted: fact {key}");
            Ok(false)
        }

        Statement::Rule {
            name,
            source,
            head,
            body,
        } => {
            if let Some(existing) = knowledge.rule(name) {
                if existing.source == *source {
                    println!("unchanged: rule {name} already admitted");
                    return Ok(false);
                }
                let reason = format!("rule {name} already exists with different text");
                return refuse(store, provenance, raw, &reason);
            }
            let mut head_variables = Vec::new();
            head.variables(&mut head_variables);
            let mut body_variables = Vec::new();
            for atom in body {
                atom.variables(&mut body_variables);
            }
            if let Some(unbound) = head_variables
                .iter()
                .find(|variable| !body_variables.contains(*variable))
            {
                let reason =
                    format!("variable {unbound} appears in the head of {name} but not in its body");
                return refuse(store, provenance, raw, &reason);
            }
            for atom in std::iter::once(head).chain(body.iter()) {
                if let Some(arity) = knowledge.arity_of(&atom.pred) {
                    if arity != atom.args.len() {
                        let reason = format!(
                            "{} is used with {arity} argument(s) elsewhere, not {}",
                            atom.pred,
                            atom.args.len()
                        );
                        return refuse(store, provenance, raw, &reason);
                    }
                }
            }
            store.append(&["rule", name.as_str(), source.as_str(), provenance])?;
            knowledge.insert_rule(RuleDef {
                name: name.clone(),
                source: source.clone(),
                head: head.clone(),
                body: body.clone(),
                provenance: provenance.to_owned(),
            });
            println!("admitted: rule {name} ({provenance})");
            Ok(false)
        }

        Statement::Query { goals } => {
            // The search runs in `.es` (lib/reason.es, `answers`). Rust prints
            // each answer and its proof from the admitted state.
            let answers = {
                let mut machine = Machine::new(knowledge, store, provenance, raw);
                if !machine.has_function("answers") {
                    return refuse(
                        store,
                        provenance,
                        raw,
                        "no query engine is admitted; use lib/reason.es",
                    );
                }
                let value = machine.call("answers", vec![goals_value(goals)])?;
                answers_from(&value)?
            };
            // The `.es` solver proposes answers, but the kernel checks that
            // every printed goal and premise belongs to the admitted state.
            for answer in &answers {
                for goal in goals {
                    let key = goal.ground_key(&answer.subst).ok_or_else(|| {
                        format!(
                            "query engine returned an unbound variable in goal {}",
                            goal.pred
                        )
                    })?;
                    if knowledge.fact(&key).is_none() {
                        return Err(format!(
                            "query engine returned unadmitted fact {key}; answers must come from the admitted state"
                        ));
                    }
                }
                for premise in &answer.premises {
                    if knowledge.fact(premise).is_none() {
                        return Err(format!(
                            "query engine returned premise {premise}, which is not admitted"
                        ));
                    }
                }
            }
            if answers.is_empty() {
                println!("answer: none");
                return Ok(false);
            }
            let mut printed = BTreeSet::new();
            for answer in &answers {
                let text = answer_text(goals, &answer.subst).join(", ");
                if !printed.insert(text.clone()) {
                    continue;
                }
                println!("answer: {text}");
                for premise in &answer.premises {
                    let mut lines = Vec::new();
                    knowledge.explain(premise, 1, &mut lines);
                    for line in lines {
                        println!("{line}");
                    }
                }
                // The answer is proved when any matched fact was derived by a rule.
                // Otherwise it is one of the given facts.
                let proved = answer.premises.iter().any(|premise| {
                    matches!(
                        knowledge.fact(premise).map(|fact| &fact.origin),
                        Some(knowledge::Origin::Derived { .. })
                    )
                });
                if proved {
                    println!("basis: proved by rules from given facts");
                } else {
                    println!("basis: assumed (a given fact)");
                }
            }
            Ok(false)
        }

        Statement::Def { name, source, func } => {
            if let Some(existing) = knowledge.function_source(name) {
                if existing == source.as_str() {
                    println!("unchanged: def {name} already admitted");
                    return Ok(false);
                }
                let reason = format!("def {name} already exists with different text");
                return refuse(store, provenance, raw, &reason);
            }
            if engine::BUILTINS.contains(&name.as_str()) {
                let reason = format!("{name} is a builtin and cannot be redefined");
                return refuse(store, provenance, raw, &reason);
            }
            if knowledge.contains(name) {
                let reason = format!("{name} is already known as a quantity");
                return refuse(store, provenance, raw, &reason);
            }
            store.append(&[
                "def",
                name.as_str(),
                store::escape(source).as_str(),
                provenance,
            ])?;
            knowledge.insert_function(name, source.clone(), Rc::new(func.clone()));
            println!("admitted: def {name} ({provenance})");
            Ok(false)
        }

        Statement::Derive { budget } => {
            // The rounds run in `.es` (lib/reason.es, `derive_rounds`). Each
            // candidate it proposes is checked by the gate, which records any
            // refusal once per run.
            let (outcome, refused) = {
                let mut machine = Machine::new(knowledge, store, provenance, raw);
                if !machine.has_function("derive_rounds") {
                    return refuse(
                        store,
                        provenance,
                        raw,
                        "no derivation engine is admitted; use lib/reason.es",
                    );
                }
                let value = machine.call(
                    "derive_rounds",
                    vec![Value::Int(i64::try_from(*budget).unwrap_or(i64::MAX))],
                )?;
                (derive_outcome(&value)?, machine.refusals())
            };
            let (status, productive) = outcome;
            if status == "saturated" {
                println!("derive: saturated after {productive} round(s) with new facts");
            } else {
                println!(
                    "derive: budget exhausted after {budget} round(s); run derive again to continue"
                );
            }
            Ok(refused > 0)
        }

        Statement::Forbid { atom } => {
            let args: Vec<String> = atom
                .args
                .iter()
                .map(|arg| match arg {
                    Arg::Const(constant) => constant.clone(),
                    Arg::Var(name) => name.clone(),
                })
                .collect();
            let key = logic::key(&atom.pred, &args);
            if knowledge.fact(&key).is_some() {
                let reason = format!("{key} is already admitted; a forbidden atom cannot hold");
                return refuse(store, provenance, raw, &reason);
            }
            if knowledge.is_forbidden(&key) {
                println!("unchanged: {key} is already forbidden");
                return Ok(false);
            }
            let args_csv = args.join(",");
            store.append(&["forbid", atom.pred.as_str(), args_csv.as_str(), provenance])?;
            knowledge.forbid(&key, provenance);
            println!("admitted: forbid {key}");
            Ok(false)
        }

        Statement::Explain { atom } => {
            let args: Vec<String> = atom
                .args
                .iter()
                .map(|arg| match arg {
                    Arg::Const(constant) => constant.clone(),
                    Arg::Var(name) => name.clone(),
                })
                .collect();
            let key = logic::key(&atom.pred, &args);
            if knowledge.fact(&key).is_none() {
                let reason = format!("{key} is not admitted, so it has no proof");
                return refuse(store, provenance, raw, &reason);
            }
            let mut lines = Vec::new();
            knowledge.explain(&key, 0, &mut lines);
            for line in lines {
                println!("{line}");
            }
            Ok(false)
        }

        // Handled by run_file, which owns the recursion into libraries.
        Statement::Use { .. } => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn derive_budgets_are_bounded() {
        assert!(parse_statement("derive", "0").is_err());
        assert!(parse_statement("derive", "1001").is_err());
        assert!(parse_statement("derive", "3").is_ok());
    }

    #[test]
    fn use_requires_a_quoted_path() {
        assert!(parse_statement("use", "lib/x.es").is_err());
        assert!(parse_statement("use", "\"lib/x.es\"").is_ok());
    }

    #[test]
    fn forbidding_needs_ground_atoms() {
        assert!(parse_statement("forbid", "heated(iron)").is_ok());
        assert!(parse_statement("forbid", "heated(X)").is_err());
        assert!(parse_statement("explain", "heated(X)").is_err());
    }
}
