//! Append-only event log. The admitted knowledge is the replay of this log, so
//! a restart reproduces exactly what was admitted, and refusals stay on record.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use super::expr;
use super::knowledge::{Belief, Definition, Knowledge};

pub const HEADER: &str = "eigenstate-mind-log\tv0";
const LOG_FILE: &str = "events.log";

pub struct Store {
    log: PathBuf,
}

impl Store {
    pub fn open(directory: &Path) -> Result<Store, String> {
        fs::create_dir_all(directory).map_err(|error| {
            format!("could not create store {}: {error}", directory.display())
        })?;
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
            return Err(format!(
                "{} has an unrecognized header",
                self.log.display()
            ));
        }
        let mut knowledge = Knowledge::default();
        for (index, line) in lines.enumerate() {
            let number = index + 2;
            if line.is_empty() {
                continue;
            }
            replay_record(&mut knowledge, line).map_err(|error| {
                format!("{} line {number}: {error}", self.log.display())
            })?;
        }
        knowledge.check_consistency()?;
        Ok(knowledge)
    }

    /// Appends one record. Tabs and newlines inside fields are flattened so a
    /// record always occupies exactly one line.
    pub fn append(&self, fields: &[&str]) -> Result<(), String> {
        let mut record = fields
            .iter()
            .map(|field| clean(*field))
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

fn replay_record(knowledge: &mut Knowledge, line: &str) -> Result<(), String> {
    let fields: Vec<&str> = line.split('\t').collect();
    match fields.as_slice() {
        ["given", name, number, unit, provenance]
        | ["revise", name, number, unit, provenance] => {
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
        ["refused", ..] => Ok(()),
        _ => Err("unrecognized record".to_owned()),
    }
}
