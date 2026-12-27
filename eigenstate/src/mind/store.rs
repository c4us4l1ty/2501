//! Append-only event log. The admitted knowledge is the replay of this log, so
//! a restart reproduces exactly what was admitted, including every derived fact
//! and the proof that produced it. Refusals stay on record but are not replayed.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use std::rc::Rc;

use super::engine::verify_derivation;
use super::expr;
use super::fit::{check_law, law_key, Law, Observation};
use super::knowledge::{Belief, Definition, Fact, Knowledge, Origin, RuleDef};
use super::lang::{self, Value};
use super::logic;

pub const HEADER: &str = "eigenstate-mind-log\tv0";
const LOG_FILE: &str = "events.log";

pub struct Store {
    log: PathBuf,
}

impl Store {
    pub fn open(directory: &Path) -> Result<Store, String> {
        fs::create_dir_all(directory)
            .map_err(|error| format!("could not create store {}: {error}", directory.display()))?;
        let log = directory.join(LOG_FILE);
        if !log.exists() {
            fs::write(&log, format!("{HEADER}\n"))
                .map_err(|error| format!("could not create {}: {error}", log.display()))?;
        }
        Ok(Store { log })
    }

    pub fn log_path(&self) -> &Path {
        &self.log
    }

    pub fn load(&self) -> Result<Knowledge, String> {
        let text = fs::read_to_string(&self.log)
            .map_err(|error| format!("could not read {}: {error}", self.log.display()))?;
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err(format!("{} has an unrecognized header", self.log.display()));
        }
        let mut knowledge = Knowledge::default();
        for (index, line) in lines.enumerate() {
            let number = index + 2;
            if line.is_empty() {
                continue;
            }
            replay_record(&mut knowledge, line)
                .map_err(|error| format!("{} line {number}: {error}", self.log.display()))?;
        }
        knowledge.check_consistency()?;
        Ok(knowledge)
    }

    /// Appends one record. Tabs and newlines inside fields are flattened so a
    /// record always occupies exactly one line.
    pub fn append(&self, fields: &[&str]) -> Result<(), String> {
        let mut record = fields
            .iter()
            .map(|field| clean(field))
            .collect::<Vec<String>>()
            .join("\t");
        record.push('\n');
        let mut file = OpenOptions::new()
            .append(true)
            .open(&self.log)
            .map_err(|error| format!("could not open {}: {error}", self.log.display()))?;
        file.write_all(record.as_bytes())
            .map_err(|error| format!("could not write {}: {error}", self.log.display()))
    }
}

/// Escapes a field whose text may contain newlines, so that one record stays
/// on one line. The inverse is `unescape`.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => out.push_str(r"\\"),
            '\n' => out.push_str(r"\n"),
            '\t' => out.push_str(r"\t"),
            other => out.push(other),
        }
    }
    out
}

pub fn unescape(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        match characters.next() {
            Some('\\') => out.push('\\'),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            _ => return Err("malformed escape in a definition record".to_owned()),
        }
    }
    Ok(out)
}

fn clean(text: &str) -> String {
    text.chars()
        .map(|character| {
            if matches!(character, '\t' | '\n' | '\r') {
                ' '
            } else {
                character
            }
        })
        .collect()
}

fn args_from_csv(csv: &str) -> Vec<String> {
    if csv.is_empty() {
        Vec::new()
    } else {
        csv.split(',').map(str::to_owned).collect()
    }
}

fn replay_record(knowledge: &mut Knowledge, line: &str) -> Result<(), String> {
    let fields: Vec<&str> = line.split('\t').collect();
    match fields.as_slice() {
        ["given", name, number, unit, provenance] | ["revise", name, number, unit, provenance] => {
            let belief = Belief::from_text(number, unit, provenance)?;
            knowledge.set_belief(name, belief);
            Ok(())
        }
        ["define", name, source, provenance] => {
            let expression = expr::parse(source)?;
            knowledge.insert_definition(
                name,
                Definition {
                    source: (*source).to_owned(),
                    expr: expression,
                    provenance: (*provenance).to_owned(),
                },
            );
            Ok(())
        }
        ["def", name, escaped, _provenance] => {
            let source = unescape(escaped)?;
            let function = lang::parse_function(&source)?;
            if function.name != *name {
                return Err(format!(
                    "def record names '{name}' but its text names '{}'",
                    function.name
                ));
            }
            knowledge.insert_function(name, source, Rc::new(function));
            Ok(())
        }
        ["forbid", pred, csv, provenance] => {
            let key = logic::key(pred, &args_from_csv(csv));
            if knowledge.fact(&key).is_some() {
                return Err(format!("{key} is forbidden but was already admitted"));
            }
            knowledge.forbid(&key, provenance);
            Ok(())
        }
        ["observe", id, escaped, provenance] => {
            let source = unescape(escaped)?;
            let observation = super::parse_observation(&source, provenance)?;
            knowledge.insert_observation(id, observation);
            Ok(())
        }
        ["law", key, target, inputs_csv, exponents_csv, constant, evidence_csv, provenance] => {
            let inputs = args_from_csv(inputs_csv);
            let exponents = exponents_csv
                .split(',')
                .filter(|text| !text.is_empty())
                .map(|text| {
                    text.parse::<i32>()
                        .map_err(|_| format!("law {key} has a bad exponent '{text}'"))
                })
                .collect::<Result<Vec<i32>, String>>()?;
            let constant: f64 = constant
                .parse()
                .map_err(|_| format!("law {key} has a bad constant '{constant}'"))?;
            let evidence: Vec<String> = evidence_csv
                .split(';')
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
                .collect();
            if law_key(target, &inputs, &exponents) != *key {
                return Err(format!("law record {key} does not match its claim"));
            }
            {
                let mut cited = Vec::new();
                for id in &evidence {
                    let observation: &Observation = knowledge
                        .observation(id)
                        .ok_or_else(|| format!("law {key} cites unknown observation {id}"))?;
                    cited.push((id.as_str(), observation));
                }
                check_law(&cited, target, &inputs, &exponents, constant)
                    .map_err(|reason| format!("law {key} fails its own evidence: {reason}"))?;
            }
            knowledge.insert_law(
                key,
                Law {
                    target: (*target).to_owned(),
                    inputs,
                    exponents,
                    constant,
                    evidence,
                    provenance: (*provenance).to_owned(),
                    contradicted: None,
                },
            );
            Ok(())
        }
        ["contradicted", key, observation, _provenance] => knowledge.contradict(key, observation),
        ["fact", pred, csv, provenance] => {
            let args = args_from_csv(csv);
            let key = logic::key(pred, &args);
            if knowledge.is_forbidden(&key) {
                return Err(format!("{key} was admitted after it was forbidden"));
            }
            knowledge.insert_fact(Fact {
                key,
                pred: (*pred).to_owned(),
                args,
                origin: Origin::Given {
                    provenance: (*provenance).to_owned(),
                },
            });
            Ok(())
        }
        ["rule", name, source, provenance] => {
            let parsed = logic::parse_rule(source)?;
            if parsed.name != *name {
                return Err(format!(
                    "rule record names '{name}' but its text names '{}'",
                    parsed.name
                ));
            }
            knowledge.insert_rule(RuleDef {
                name: parsed.name,
                source: (*source).to_owned(),
                head: parsed.head,
                body: parsed.body,
                provenance: (*provenance).to_owned(),
            });
            Ok(())
        }
        ["derived", pred, csv, rule, premises] => {
            let args = args_from_csv(csv);
            let key = logic::key(pred, &args);
            if knowledge.is_forbidden(&key) {
                return Err(format!("{key} was derived after it was forbidden"));
            }
            // A derived record is checked by the same proof check as admission.
            // Its premises must already be in the log, and the rule must conclude
            // exactly this fact from them. A hand-edited log cannot add a fact
            // that admission would have refused.
            let mut proof = Vec::new();
            for premise_key in premises.split(';') {
                let fact = knowledge.fact(premise_key).ok_or_else(|| {
                    format!("{key} cites premise {premise_key}, which is not admitted")
                })?;
                let mut term = vec![Value::Sym(fact.pred.clone())];
                term.extend(fact.args.iter().map(|arg| Value::Sym(arg.clone())));
                proof.push(Value::List(term));
            }
            verify_derivation(knowledge, pred, &args, rule, &proof).map_err(|reason| {
                format!("recorded derivation of {key} fails its proof: {reason}")
            })?;
            knowledge.insert_fact(Fact {
                key,
                pred: (*pred).to_owned(),
                args,
                origin: Origin::Derived {
                    rule: (*rule).to_owned(),
                    premises: premises.split(';').map(str::to_owned).collect(),
                },
            });
            Ok(())
        }
        ["refused", ..] => Ok(()),
        _ => Err("unrecognized record".to_owned()),
    }
}
