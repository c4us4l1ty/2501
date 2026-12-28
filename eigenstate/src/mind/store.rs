//! Append-only event log. The admitted knowledge is the replay of this log, so
//! a restart reproduces exactly what was admitted, including every derived fact
//! and the proof that produced it. Refusals stay on record but are not replayed.

use std::cell::RefCell;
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
use super::model::{self, Model};
use super::sha256;

/// The first line of every log. Version 1 chains each record to the one before
/// it. A v0 log has no chain and is not read.
pub const HEADER: &str = "eigenstate-mind-log\tv1";
const LEGACY_HEADER_PREFIX: &str = "eigenstate-mind-log\tv0";
const LOG_FILE: &str = "events.log";
/// The head as of the last checked open or run. It sits beside the log, so an
/// edit at the end of the log is caught even when the chain still verifies.
/// Anyone who can write the store can also edit this file, so it stops
/// accidental and partial damage, not a deliberate rewrite. `--expect-head`
/// with a head kept elsewhere is the defence against that.
const HEAD_FILE: &str = "events.head";
/// Held while a run has the store open. It is created exclusively, so a second
/// run cannot open the same store and chain its records to a stale head. A run
/// that stops without releasing it leaves it behind; the next run says so, and
/// the file is removed by hand once no run is active.
const LOCK_FILE: &str = "events.lock";

/// Why the store could not be locked. An existing lock names a run that is
/// active, or one that stopped. Any other failure is reported as it is.
fn lock_refusal(directory: &Path, path: &Path, error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::AlreadyExists {
        format!(
            "the store {} is in use by another run, or an earlier run stopped before it finished. If no run is active, delete {} and run again",
            directory.display(),
            path.display()
        )
    } else {
        format!("could not lock {}: {error}", path.display())
    }
}

/// Why a line has no hash. A last line cut short by an interrupted write looks
/// like this, and the message says it can be removed, since a record is only
/// reported as admitted once it is written in full.
fn no_hash_refusal(log: &Path, number: usize) -> String {
    format!(
        "{} line {number}: record has no hash. If this is the last line and an interrupted write cut it short, delete it: an incomplete record was never reported as admitted. Any other change to the log is an edit",
        log.display()
    )
}

/// The digest that starts the chain. It is the digest of the header line, so the
/// header is covered too.
fn genesis() -> String {
    sha256::hex_digest(HEADER.as_bytes())
}

/// The digest of a record, chained to the digest before it. The separator keeps
/// the two parts unambiguous, and records contain no newlines.
fn chain_digest(previous: &str, content: &str) -> String {
    sha256::hex_digest(format!("{previous}\n{content}").as_bytes())
}

pub struct Store {
    directory: PathBuf,
    log: PathBuf,
    /// The digest of the last record, or the genesis digest for an empty log.
    head: RefCell<String>,
    /// True once the log has passed the chain check. Only then is the head
    /// file written, so a damaged log never overwrites the recorded head.
    checked: bool,
    /// True while this handle holds the lock file. Only a handle that created
    /// the lock removes it, so a refused open never removes another run's lock.
    locked: bool,
}

impl Drop for Store {
    fn drop(&mut self) {
        if self.checked {
            self.record_head();
        }
        if self.locked {
            let _ = fs::remove_file(self.directory.join(LOCK_FILE));
        }
    }
}

impl Store {
    pub fn open(directory: &Path) -> Result<Store, String> {
        fs::create_dir_all(directory)
            .map_err(|error| format!("could not create store {}: {error}", directory.display()))?;
        let mut store = Store {
            directory: directory.to_path_buf(),
            log: directory.join(LOG_FILE),
            head: RefCell::new(genesis()),
            checked: false,
            locked: false,
        };
        store.acquire_lock()?;
        if !store.log.exists() {
            fs::write(&store.log, format!("{HEADER}\n"))
                .map_err(|error| format!("could not create {}: {error}", store.log.display()))?;
        }
        // Checking the chain here means an edited log is refused before any
        // statement runs, and it sets the head that the next append extends.
        store.read_records()?;
        store.checked = true;
        Ok(store)
    }

    fn acquire_lock(&mut self) -> Result<(), String> {
        let path = self.directory.join(LOCK_FILE);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => {
                self.locked = true;
                Ok(())
            }
            Err(error) => Err(lock_refusal(&self.directory, &path, &error)),
        }
    }

    /// Writes the head to a temporary file and renames it, so a crash cannot
    /// leave a partial head file. A failure only leaves an older head on
    /// record, which the next check still accepts.
    fn record_head(&self) {
        let path = self.directory.join(HEAD_FILE);
        let temporary = self.directory.join(format!("{HEAD_FILE}.tmp"));
        if fs::write(&temporary, format!("{}\n", self.head())).is_ok() {
            let _ = fs::rename(&temporary, &path);
        }
    }

    pub fn log_path(&self) -> &Path {
        &self.log
    }

    /// The digest of the last record. Recording it outside the store lets a later
    /// run check that the log is still the one that was recorded.
    pub fn head(&self) -> String {
        self.head.borrow().clone()
    }

    pub fn load(&self) -> Result<Knowledge, String> {
        let records = self.read_records()?;
        let mut knowledge = Knowledge::default();
        for (number, content) in records {
            replay_record(&mut knowledge, &content)
                .map_err(|error| format!("{} line {number}: {error}", self.log.display()))?;
        }
        knowledge.check_consistency()?;
        Ok(knowledge)
    }

    /// Reads the log and checks its chain. Returns each record's line number and
    /// its content, without the digest, and sets the head.
    fn read_records(&self) -> Result<Vec<(usize, String)>, String> {
        let text = fs::read_to_string(&self.log)
            .map_err(|error| format!("could not read {}: {error}", self.log.display()))?;
        let mut lines = text.lines();
        match lines.next() {
            Some(HEADER) => {}
            Some(line) if line.starts_with(LEGACY_HEADER_PREFIX) => {
                return Err(format!(
                    "{} is a v0 log, which has no hash chain. This build reads only v1 logs; use a new --store directory",
                    self.log.display()
                ));
            }
            _ => return Err(format!("{} has an unrecognized header", self.log.display())),
        }
        let mut head = genesis();
        let mut records = Vec::new();
        let mut digests = Vec::new();
        for (index, line) in lines.enumerate() {
            let number = index + 2;
            if line.is_empty() {
                continue;
            }
            let (content, digest) = line
                .rsplit_once('\t')
                .and_then(|(content, digest)| digest.strip_prefix('#').map(|d| (content, d)))
                .ok_or_else(|| no_hash_refusal(&self.log, number))?;
            let expected = chain_digest(&head, content);
            if digest != expected {
                return Err(format!(
                    "{} line {number}: the hash chain breaks here, so a record was edited, removed, or inserted outside the program",
                    self.log.display()
                ));
            }
            records.push((number, content.to_owned()));
            digests.push(expected.clone());
            head = expected;
        }
        self.check_recorded_head(&digests)?;
        *self.head.borrow_mut() = head;
        Ok(records)
    }

    /// The head recorded by the last checked run must still be in the log. A
    /// log that lost records from its end no longer contains it. A missing head
    /// file is accepted: it is written at the next checked run.
    fn check_recorded_head(&self, digests: &[String]) -> Result<(), String> {
        let path = self.directory.join(HEAD_FILE);
        let recorded = match fs::read_to_string(&path) {
            Ok(text) => text.trim().to_owned(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(format!("could not read {}: {error}", path.display())),
        };
        if recorded == genesis() || digests.contains(&recorded) {
            return Ok(());
        }
        Err(format!(
            "{} does not contain the head recorded in {HEAD_FILE}: records were removed from its end, or its last record was edited",
            self.log.display()
        ))
    }

    /// Appends one record, chained to the head. Tabs and newlines inside fields
    /// are flattened so a record always occupies exactly one line.
    pub fn append(&self, fields: &[&str]) -> Result<(), String> {
        let content = fields
            .iter()
            .map(|field| clean(field))
            .collect::<Vec<String>>()
            .join("\t");
        let digest = chain_digest(&self.head.borrow(), &content);
        let mut file = OpenOptions::new()
            .append(true)
            .open(&self.log)
            .map_err(|error| format!("could not open {}: {error}", self.log.display()))?;
        file.write_all(format!("{content}\t#{digest}\n").as_bytes())
            .map_err(|error| format!("could not write {}: {error}", self.log.display()))?;
        *self.head.borrow_mut() = digest;
        Ok(())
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
            if knowledge.observation(id).is_some() {
                return Err(format!("duplicate observation record {id}"));
            }
            let source = unescape(escaped)?;
            let observation = super::parse_observation(&source, provenance)?;
            knowledge.insert_observation(id, observation);
            Ok(())
        }
        ["model", id, target, inputs_csv, escaped_features, coefficients_csv, training_csv, held_csv, train_limit, held_limit, provenance] =>
        {
            let features = lang::parse_literal(&unescape(escaped_features)?)?;
            let inputs = model::name_list(inputs_csv)?;
            let coefficients = model::parse_coefficients(coefficients_csv)?;
            let training = model::name_list(training_csv)?;
            let held_out = model::name_list(held_csv)?;
            let train_limit = train_limit
                .parse::<f64>()
                .map_err(|_| format!("model record {id} has a bad training limit"))?;
            let held_limit = held_limit
                .parse::<f64>()
                .map_err(|_| format!("model record {id} has a bad held-out limit"))?;
            let candidate = Model {
                id: (*id).to_owned(),
                target: (*target).to_owned(),
                inputs,
                features,
                coefficients,
                training,
                held_out,
                train_limit,
                held_limit,
                provenance: (*provenance).to_owned(),
            };
            // A recomputed hash does not make an incompatible model valid.
            if knowledge.model(id).is_some() {
                return Err(format!("duplicate model record {id}"));
            }
            model::verify_model(knowledge, &candidate)
                .map_err(|reason| format!("model record {id} fails its evidence: {reason}"))?;
            knowledge.insert_model((*id).to_owned(), candidate);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("eigenstate-chain-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        directory
    }

    fn three_records(store: &Store) {
        store
            .append(&["given", "mass", "10", "kg", "test:1"])
            .expect("append");
        store
            .append(&["given", "force", "50", "N", "test:2"])
            .expect("append");
        store
            .append(&["given", "speed", "5", "m/s", "test:3"])
            .expect("append");
    }

    #[test]
    fn the_head_survives_a_reopen() {
        let directory = fresh("reopen");
        let store = Store::open(&directory).expect("open");
        three_records(&store);
        let head = store.head();
        drop(store);
        let reopened = Store::open(&directory).expect("reopen");
        assert_eq!(reopened.head(), head);
        // The next append extends the same chain, so the log still reads back.
        reopened
            .append(&["given", "time", "2", "s", "test:4"])
            .expect("append after reopen");
        let knowledge = reopened.load().expect("the extended chain loads");
        assert!(knowledge.belief("time").is_some());
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn an_edited_record_is_refused_with_its_line() {
        let directory = fresh("edit");
        let store = Store::open(&directory).expect("open");
        three_records(&store);
        let path = store.log_path().to_path_buf();
        drop(store);
        let text = fs::read_to_string(&path).expect("read");
        fs::write(&path, text.replace("given\tforce\t50", "given\tforce\t500")).expect("write");
        let error = Store::open(&directory)
            .err()
            .unwrap_or_else(|| panic!("an edit is refused"));
        assert!(error.contains("line 3"), "{error}");
        assert!(error.contains("the hash chain breaks"), "{error}");
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_removed_record_is_refused() {
        let directory = fresh("delete");
        let store = Store::open(&directory).expect("open");
        three_records(&store);
        let path = store.log_path().to_path_buf();
        drop(store);
        let text = fs::read_to_string(&path).expect("read");
        let mut kept = String::new();
        for line in text.lines().filter(|line| !line.contains("force")) {
            kept.push_str(line);
            kept.push('\n');
        }
        fs::write(&path, kept).expect("write");
        let error = Store::open(&directory)
            .err()
            .unwrap_or_else(|| panic!("a removal is refused"));
        assert!(error.contains("the hash chain breaks"), "{error}");
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn dropping_the_last_record_is_refused_by_the_recorded_head() {
        // A chain cannot see a missing tail, but the head file written by the
        // last checked run can: the log no longer contains that head.
        let directory = fresh("truncate");
        let store = Store::open(&directory).expect("open");
        three_records(&store);
        let before = store.head();
        let path = store.log_path().to_path_buf();
        drop(store);
        let text = fs::read_to_string(&path).expect("read");
        let mut kept = String::new();
        for line in text.lines().take(text.lines().count() - 1) {
            kept.push_str(line);
            kept.push('\n');
        }
        fs::write(&path, kept).expect("write");
        let error = Store::open(&directory)
            .err()
            .expect("a shorter log is refused by the recorded head");
        assert!(
            error.contains("records were removed from its end"),
            "{error}"
        );
        assert_eq!(
            fs::read_to_string(directory.join(HEAD_FILE))
                .expect("head file")
                .trim(),
            before
        );
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_head_file_behind_the_log_is_accepted() {
        // A run that stops after appending, before it writes the head file,
        // leaves the file behind the log. That is not damage, so it is accepted.
        let directory = fresh("behind");
        let store = Store::open(&directory).expect("open");
        store.append(&["given", "a", "b"]).expect("append");
        let earlier = store.head();
        store.append(&["given", "c", "d"]).expect("append");
        drop(store);
        fs::write(directory.join(HEAD_FILE), format!("{earlier}\n")).expect("write");
        assert!(Store::open(&directory).is_ok());
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn deleting_the_log_tail_and_the_head_file_together_is_not_detected() {
        // The limit that remains: whoever can write the store can also remove
        // the head file. Only a head kept outside the store, with --expect-head,
        // catches this.
        let directory = fresh("truncate-both");
        let store = Store::open(&directory).expect("open");
        three_records(&store);
        let path = store.log_path().to_path_buf();
        drop(store);
        let text = fs::read_to_string(&path).expect("read");
        let mut kept = String::new();
        for line in text.lines().take(text.lines().count() - 1) {
            kept.push_str(line);
            kept.push('\n');
        }
        fs::write(&path, kept).expect("write");
        fs::remove_file(directory.join(HEAD_FILE)).expect("remove head file");
        assert!(
            Store::open(&directory).is_ok(),
            "accepted: nothing else records the head"
        );
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_forged_derivation_with_a_valid_digest_fails_its_proof() {
        // An attacker who recomputes the digests passes the chain check. Replay
        // must still run the proof check on the derived record.
        let directory = fresh("forged");
        let store = Store::open(&directory).expect("open");
        store
            .append(&[
                "rule",
                "isa_transitive",
                "isa_transitive is_a(X, Z) if is_a(X, Y), is_a(Y, Z)",
                "test:1",
            ])
            .expect("append");
        store
            .append(&["fact", "is_a", "copper,metal", "test:2"])
            .expect("append");
        store
            .append(&["fact", "is_a", "metal,conductor", "test:3"])
            .expect("append");
        store
            .append(&[
                "derived",
                "is_a",
                "copper,gold",
                "isa_transitive",
                "is_a(copper,metal);is_a(metal,conductor)",
            ])
            .expect("append");
        let error = store
            .load()
            .err()
            .unwrap_or_else(|| panic!("the forged proof is refused"));
        assert!(error.contains("fails its proof"), "{error}");
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_forged_model_with_valid_digest_fails_its_evidence() {
        let directory = fresh("forged-model");
        let store = Store::open(&directory).expect("open");
        for (id, x, y) in [
            ("a", 1.0, 3.0),
            ("b", 2.0, 5.0),
            ("c", 3.0, 7.0),
            ("d", 4.0, 9.0),
            ("h", 5.0, 11.0),
        ] {
            let source = format!("x = {x} kg/kg, y = {y} kg/kg");
            store
                .append(&["observe", id, &source, "test:observation"])
                .expect("append observation");
        }
        // The digest is valid because Store::append computed it. The model is
        // nevertheless false: its second coefficient is 99 instead of 2.
        store
            .append(&[
                "model",
                "bad",
                "y",
                "x",
                "[[\"const\"], [\"var\", \"x\"]]",
                "1.0,99.0",
                "a,b,c,d",
                "h",
                "0.02",
                "0.02",
                "test:model",
            ])
            .expect("append forged model");
        let error = store
            .load()
            .err()
            .unwrap_or_else(|| panic!("the forged model is refused"));
        assert!(error.contains("fails its evidence"), "{error}");
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn duplicate_observation_records_are_refused_on_replay() {
        let directory = fresh("duplicate-observation");
        let store = Store::open(&directory).expect("open");
        let record = [
            "observe",
            "a",
            "x = 1 kg/kg, y = 2 kg/kg",
            "test:observation",
        ];
        store.append(&record).expect("append first observation");
        store.append(&record).expect("append duplicate observation");
        let error = store
            .load()
            .err()
            .unwrap_or_else(|| panic!("the duplicate observation is refused"));
        assert!(error.contains("duplicate observation record a"), "{error}");
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn duplicate_model_records_are_refused_on_replay() {
        let directory = fresh("duplicate-model");
        let store = Store::open(&directory).expect("open");
        for (id, x) in [("a", 1.0), ("b", 2.0), ("c", 3.0), ("d", 4.0), ("h", 5.0)] {
            let source = format!("x = {x} kg/kg, y = 2 kg/kg");
            store
                .append(&["observe", id, &source, "test:observation"])
                .expect("append observation");
        }
        let record = [
            "model",
            "constant",
            "y",
            "x",
            "[[\"const\"]]",
            "2.0",
            "a,b,c,d",
            "h",
            "0.02",
            "0.02",
            "test:model",
        ];
        store.append(&record).expect("append first model");
        store.append(&record).expect("append duplicate model");
        let error = store
            .load()
            .err()
            .unwrap_or_else(|| panic!("the duplicate model is refused"));
        assert!(error.contains("duplicate model record constant"), "{error}");
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_second_handle_cannot_open_a_store_in_use() {
        let directory = fresh("locked");
        let first = Store::open(&directory).expect("open");
        let error = Store::open(&directory)
            .err()
            .unwrap_or_else(|| panic!("a second open is refused"));
        assert!(error.contains("in use by another run"), "{error}");
        // The refused open must not remove the lock that the first handle holds.
        assert!(directory.join(LOCK_FILE).exists());
        drop(first);
        assert!(!directory.join(LOCK_FILE).exists());
        assert!(
            Store::open(&directory).is_ok(),
            "the lock is released on drop"
        );
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn an_incomplete_last_line_says_what_to_do() {
        // A write cut short by a crash leaves a line with no hash. The message
        // must say that the line was never admitted, so it can be removed.
        let directory = fresh("torn");
        let store = Store::open(&directory).expect("open");
        three_records(&store);
        let path = store.log_path().to_path_buf();
        drop(store);
        let mut text = fs::read_to_string(&path).expect("read");
        text.push_str("given\tspeed\t6\tm/s");
        fs::write(&path, text).expect("write");
        let error = Store::open(&directory)
            .err()
            .unwrap_or_else(|| panic!("an incomplete line is refused"));
        assert!(error.contains("line 5"), "{error}");
        assert!(error.contains("interrupted write"), "{error}");
        let _ = fs::remove_dir_all(&directory);
    }
}
