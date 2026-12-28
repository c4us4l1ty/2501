use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn run_with_head(store: &Path, head: &str, programs: &[&str]) -> Output {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let paths: Vec<PathBuf> = programs.iter().map(|program| root.join(program)).collect();
    Command::new(env!("CARGO_BIN_EXE_eigenstate-orbit-lab"))
        .arg("mind")
        .arg("--store")
        .arg(store)
        .arg("--expect-head")
        .arg(head)
        .args(paths)
        .output()
        .expect("run eigenstate mind")
}

fn run(store: &Path, programs: &[&str]) -> Output {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let paths: Vec<PathBuf> = programs.iter().map(|program| root.join(program)).collect();
    Command::new(env!("CARGO_BIN_EXE_eigenstate-orbit-lab"))
        .arg("mind")
        .arg("--store")
        .arg(store)
        .args(paths)
        .output()
        .expect("run eigenstate mind")
}

#[test]
fn admitted_facts_survive_restarts_and_contradictions_are_refused() {
    let store = std::env::temp_dir().join(format!("eigenstate-mind-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&store);

    // Process one: admit facts, derive acceleration, answer.
    let first = run(&store, &["examples/mind/newton_second.es"]);
    let first_out = String::from_utf8_lossy(&first.stdout).into_owned();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(
        first_out.contains("answer: acceleration = 5 m/s^2"),
        "{first_out}"
    );
    assert!(
        first_out.contains("derivation: acceleration = 50 N / 10 kg"),
        "{first_out}"
    );

    // Process two (a fresh run): revise the force; the derived answer follows.
    let second = run(&store, &["examples/mind/revise_force.es"]);
    let second_out = String::from_utf8_lossy(&second.stdout).into_owned();
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    assert!(
        second_out.contains("answer: acceleration = 10 m/s^2"),
        "{second_out}"
    );
    assert!(second_out.contains("answer: force = 100 N"), "{second_out}");

    // Process three: every bad statement is refused; the good one still answers.
    let third = run(&store, &["examples/mind/contradiction.es"]);
    let third_out = String::from_utf8_lossy(&third.stdout).into_owned();
    assert_eq!(third.status.code(), Some(1), "{third_out}");
    assert!(third_out.contains("force is already known"), "{third_out}");
    assert!(
        third_out.contains("dimension change for mass"),
        "{third_out}"
    );
    assert!(third_out.contains("dimension mismatch"), "{third_out}");
    assert!(
        third_out.contains("has dimensions m/s^2 but m has dimensions m"),
        "{third_out}"
    );
    assert!(
        third_out.contains("answer: acceleration = 10 m/s^2"),
        "{third_out}"
    );

    // The refusals are part of the record, not just console output.
    let log = fs::read_to_string(store.join("events.log")).expect("event log");
    assert!(log.starts_with("eigenstate-mind-log\tv1\n"));
    assert!(log
        .lines()
        .any(|line| line.starts_with("given\tmass\t10\tkg\t")));
    assert!(log
        .lines()
        .any(|line| line.starts_with("revise\tforce\t100\tN\t")));
    assert!(log.lines().any(|line| line.starts_with("refused\t")));

    let _ = fs::remove_dir_all(&store);
}

#[test]
fn malformed_programs_run_nothing() {
    let name = format!("eigenstate-mind-malformed-{}", std::process::id());
    let store = std::env::temp_dir().join(name);
    let _ = fs::remove_dir_all(&store);
    let bad =
        std::env::temp_dir().join(format!("eigenstate-mind-broken-{}.es", std::process::id()));
    fs::write(&bad, "mind broken\ngiven mass = 10 kg\n").expect("write malformed program");

    let output = Command::new(env!("CARGO_BIN_EXE_eigenstate-orbit-lab"))
        .arg("mind")
        .arg("--store")
        .arg(&store)
        .arg(&bad)
        .output()
        .expect("run eigenstate mind");
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(text.contains("missing 'end'"), "{text}");
    let log = fs::read_to_string(store.join("events.log")).expect("event log");
    assert_eq!(
        log.lines().count(),
        1,
        "a malformed program must not admit anything"
    );

    let _ = fs::remove_file(&bad);
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn chained_derivation_is_budgeted_proved_and_survives_restart() {
    let store = std::env::temp_dir().join(format!("eigenstate-mind-chain-{}", std::process::id()));
    let _ = fs::remove_dir_all(&store);

    let first = run(&store, &["examples/mind/chain.es"]);
    let first_out = String::from_utf8_lossy(&first.stdout).into_owned();
    assert!(first.status.success(), "{first_out}");
    assert!(
        first_out.contains("derive: budget exhausted after 1 round(s)"),
        "{first_out}"
    );
    assert!(
        first_out.contains(
            "derived: has_property(copper,conducts_electricity) by rule inherit_property"
        ),
        "{first_out}"
    );
    // The proof names both rules and walks back to the given facts.
    assert!(first_out.contains("by rule isa_transitive"), "{first_out}");
    assert!(
        first_out.contains("is_a(copper,metal): given at"),
        "{first_out}"
    );
    assert!(first_out.contains("saturated"), "{first_out}");

    // A fresh process answers from the log alone, with the same proof.
    let second = run(&store, &["examples/mind/chain_restart.es"]);
    let second_out = String::from_utf8_lossy(&second.stdout).into_owned();
    assert!(second.status.success(), "{second_out}");
    assert!(
        second_out.contains("answer: has_property(copper,conducts_electricity)"),
        "{second_out}"
    );
    assert!(
        second_out.contains("by rule isa_transitive"),
        "{second_out}"
    );
    assert!(
        !second_out.contains("derived:"),
        "restart must not re-derive: {second_out}"
    );

    let log = fs::read_to_string(store.join("events.log")).expect("event log");
    assert!(log
        .lines()
        .any(|line| line.starts_with("rule\tisa_transitive\t")));
    assert!(log.lines().any(|line| line
        .starts_with("derived\thas_property\tcopper,conducts_electricity\tinherit_property\t")));

    let _ = fs::remove_dir_all(&store);
}

#[test]
fn forbidden_conclusions_are_refused_and_recorded() {
    let store = std::env::temp_dir().join(format!("eigenstate-mind-forbid-{}", std::process::id()));
    let _ = fs::remove_dir_all(&store);

    let output = run(&store, &["examples/mind/forbidden.es"]);
    let out = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(
        out.contains("rule isa_transitive derives is_a(copper,insulator), which is forbidden"),
        "{out}"
    );
    assert!(out.contains("is_a(copper,insulator) is forbidden"), "{out}");
    assert!(
        out.contains("is_a(copper,metal) is already admitted; a forbidden atom cannot hold"),
        "{out}"
    );
    // The good statement after the refusals still answers from the record.
    assert!(out.contains("is_a(copper,metal): given at"), "{out}");

    let log = fs::read_to_string(store.join("events.log")).expect("event log");
    assert!(log
        .lines()
        .any(|line| line.starts_with("forbid\tis_a\tcopper,insulator\t")));
    assert!(
        !log.lines()
            .any(|line| line.starts_with("derived\tis_a\tcopper,insulator\t")),
        "a forbidden conclusion must never be admitted"
    );
    assert!(
        log.lines()
            .filter(|line| line.starts_with("refused\t"))
            .count()
            >= 3
    );

    let _ = fs::remove_dir_all(&store);
}

#[test]
fn unsafe_rules_are_refused_at_admission() {
    let name = format!("eigenstate-mind-unsafe-{}", std::process::id());
    let store = std::env::temp_dir().join(&name);
    let _ = fs::remove_dir_all(&store);
    let program = std::env::temp_dir().join(format!("{name}.es"));
    fs::write(
        &program,
        "mind unsafe\nfact metal(copper)\nrule invents has_property(X, P) if metal(X)\nend\n",
    )
    .expect("write program");

    let output = Command::new(env!("CARGO_BIN_EXE_eigenstate-orbit-lab"))
        .arg("mind")
        .arg("--store")
        .arg(&store)
        .arg(&program)
        .output()
        .expect("run eigenstate mind");
    let out = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(
        out.contains("variable P appears in the head of invents but not in its body"),
        "{out}"
    );
    let log = fs::read_to_string(store.join("events.log")).expect("event log");
    assert!(
        !log.lines().any(|line| line.starts_with("rule\t")),
        "an unsafe rule must not be admitted"
    );

    let _ = fs::remove_file(&program);
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn definitions_are_admitted_once_and_builtins_are_protected() {
    let store = std::env::temp_dir().join(format!("eigenstate-mind-defs-{}", std::process::id()));
    let _ = fs::remove_dir_all(&store);
    let program =
        std::env::temp_dir().join(format!("eigenstate-mind-defs-{}.es", std::process::id()));
    fs::write(
        &program,
        "mind defs\n\
         def facts()\n\
           return []\n\
         end\n\
         def helper(x)\n\
           if x == 1\n\
             return \"one\"\n\
           else\n\
             return \"other\"\n\
           end\n\
         end\n\
         end\n",
    )
    .expect("write program");
    let run_once = |path: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_eigenstate-orbit-lab"))
            .arg("mind")
            .arg("--store")
            .arg(&store)
            .arg(path)
            .output()
            .expect("run eigenstate mind")
    };

    let first = run_once(&program);
    let text = String::from_utf8_lossy(&first.stdout).into_owned();
    assert_eq!(first.status.code(), Some(1), "{text}");
    assert!(
        text.contains("facts is a builtin and cannot be redefined"),
        "{text}"
    );
    assert!(text.contains("admitted: def helper"), "{text}");

    // Re-running restates the same definition, which is unchanged, not an error.
    let second = run_once(&program);
    let text = String::from_utf8_lossy(&second.stdout).into_owned();
    assert!(
        text.contains("unchanged: def helper already admitted"),
        "{text}"
    );

    // A different body under the same name is refused: the history is the state.
    fs::write(
        &program,
        "mind defs\ndef helper(x)\n  return \"changed\"\nend\nend\n",
    )
    .expect("rewrite program");
    let third = run_once(&program);
    let text = String::from_utf8_lossy(&third.stdout).into_owned();
    assert!(
        text.contains("def helper already exists with different text"),
        "{text}"
    );

    let _ = fs::remove_file(&program);
    let _ = fs::remove_dir_all(&store);
}

fn fresh_store(name: &str) -> PathBuf {
    let store = std::env::temp_dir().join(format!("eigenstate-fit-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&store);
    store
}

/// Runs a program written to a temporary file, so a test can state its own
/// statements. The file name carries the process id.
fn run_temp(store: &Path, name: &str, source: &str) -> Output {
    let path = std::env::temp_dir().join(format!("eigenstate-{name}-{}.es", std::process::id()));
    fs::write(&path, source).expect("write temp program");
    Command::new(env!("CARGO_BIN_EXE_eigenstate-orbit-lab"))
        .arg("mind")
        .arg("--store")
        .arg(store)
        .arg(&path)
        .output()
        .expect("run eigenstate mind")
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn erasure_bits(output: &str) -> u64 {
    let line = output
        .lines()
        .find(|line| line.starts_with("erasure: "))
        .expect("run must report its abstract erasure cost");
    line.split(", ")
        .nth(1)
        .and_then(|field| field.strip_suffix(" bit(s)"))
        .and_then(|number| number.parse().ok())
        .expect("erasure output must contain a bit count")
}

#[test]
fn query_answers_must_refer_to_admitted_facts() {
    let store = fresh_store("fake-query");
    let lib = std::env::temp_dir().join(format!(
        "eigenstate-fake-query-lib-{}.es",
        std::process::id()
    ));
    fs::write(
        &lib,
        "mind fake_query_lib\n\
         def answers(goals)\n\
           return [[[], []]]\n\
         end\n\
         end\n",
    )
    .expect("write fabricated query library");
    let source = format!(
        "mind fake_query\nuse \"{}\"\nquery has_property(copper)\nend\n",
        lib.display()
    );

    let output = run_temp(&store, "fake-query", &source);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(
        out.contains("unadmitted fact has_property(copper)"),
        "{out}"
    );
    assert!(!out.contains("answer: has_property"), "{out}");

    let _ = fs::remove_file(&lib);
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn newton_is_recovered_from_observations_and_survives_restart() {
    let store = fresh_store("newton");
    let first = run(&store, &["examples/mind/newton_fit.es"]);
    let first_out = text(&first);
    assert!(first.status.success(), "{first_out}");
    assert!(
        first_out.contains("admitted: law force = 1 * mass^1 * acceleration^1 (evidence: a;b;c; largest disagreement 0.00%)"),
        "{first_out}"
    );
    assert!(
        first_out.contains("fit force from mass, acceleration: 1 law(s) accepted"),
        "{first_out}"
    );
    // The fitted law is read back from the log by a process that states no fit.
    let reader = run_temp(&store, "fit-laws", "mind fit_laws\nlaws\nend\n");
    let reader_out = text(&reader);
    assert!(reader.status.success(), "{reader_out}");
    assert!(
        reader_out.contains("law force ~ mass^1 * acceleration^1: force = 1 * mass^1 * acceleration^1 (usable; evidence: a, b, c"),
        "{reader_out}"
    );
}

#[test]
fn wrong_claims_are_refused_and_only_the_true_law_is_admitted() {
    let store = fresh_store("wrong");
    let output = run(&store, &["examples/mind/fit_wrong_law.es"]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(
        out.contains("law force ~ mass^1 * acceleration^1: observation a disagrees by 100.00%"),
        "{out}"
    );
    assert!(
        out.contains("law force ~ mass^1 * acceleration^-1: dimensions do not match"),
        "{out}"
    );
    assert!(
        out.contains("admitted: law force = 1 * mass^1 * acceleration^1 (evidence: a;b;c; largest disagreement 0.00%)"),
        "{out}"
    );
    assert!(
        out.contains("basis: tested within 1% on 3 observation(s)"),
        "{out}"
    );
    assert!(!out.contains("= 2 * mass"), "{out}");
    let laws: Vec<&str> = out
        .lines()
        .filter(|line| line.starts_with("law "))
        .collect();
    assert_eq!(laws.len(), 1, "{out}");
}

#[test]
fn falsifying_observation_retires_a_law_on_record_across_restart() {
    let store = fresh_store("retired");
    let first = run(&store, &["examples/mind/fit_contradiction.es"]);
    let first_out = text(&first);
    assert!(first.status.success(), "{first_out}");
    assert!(
        first_out.contains("contradicted: law force ~ mass^1 * acceleration^1 by observation c: observation c disagrees by 66.67%"),
        "{first_out}"
    );
    assert!(
        first_out.contains("admitted: law force = 1 * mass^1 * acceleration^1 (evidence: a;b;d; largest disagreement 0.00%)"),
        "{first_out}"
    );
    assert!(
        first_out.contains("(contradicted by c; from"),
        "{first_out}"
    );

    // A fresh process sees the retirement in the log.
    let reader = run_temp(&store, "retired-laws", "mind retired\nlaws\nend\n");
    let reader_out = text(&reader);
    assert!(reader.status.success(), "{reader_out}");
    assert!(reader_out.contains("(contradicted by c"), "{reader_out}");
    assert!(!reader_out.contains("(usable"), "{reader_out}");

    // Fitting again cannot readmit the retired law.
    let again = run(&store, &["examples/mind/fit_contradiction.es"]);
    let again_out = text(&again);
    assert!(
        again_out.contains("was contradicted by observation c and is not admitted again"),
        "{again_out}"
    );
    assert!(
        again_out.contains("fit force from mass, acceleration: no admissible candidate"),
        "{again_out}"
    );
}

#[test]
fn no_admissible_candidate_is_a_valid_answer() {
    let store = fresh_store("nolaw");
    let output = run(&store, &["examples/mind/fit_no_law.es"]);
    let out = text(&output);
    assert!(output.status.success(), "{out}");
    assert!(
        out.contains("fit_no_law.es:11: law force ~ mass^1 * acceleration^1: observation a disagrees by 309.18%"),
        "{out}"
    );
    assert!(
        out.contains("fit force from mass, acceleration: no admissible candidate"),
        "{out}"
    );
    assert!(
        out.contains("fit force from mass: no admissible candidate"),
        "{out}"
    );
    assert!(out.contains("laws: none admitted"), "{out}");
}

#[test]
fn damped_oscillator_negative_control_does_not_claim_discovery() {
    let store = fresh_store("damped-negative");
    let output = run(&store, &["examples/mind/damped_oscillator_negative.es"]);
    let out = text(&output);
    assert!(output.status.success(), "{out}");
    assert!(
        out.contains("fit position from time, velocity, mass: no admissible candidate"),
        "{out}"
    );
    assert!(out.contains("laws: none admitted"), "{out}");
    assert!(!out.contains("admitted: law"), "{out}");
    assert!(!out.contains("law(s) accepted"), "{out}");

    let log = fs::read_to_string(store.join("events.log")).expect("event log");
    assert!(
        !log.lines().any(|line| line.starts_with("law\t")),
        "the negative control must not admit a law"
    );
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn executable_model_evaluates_held_out_observations() {
    let store = fresh_store("model-eval");
    let training = run(&store, &["tests/model/train.es"]);
    let train_out = text(&training);
    assert!(training.status.success(), "{train_out}");
    assert!(train_out.contains("run evaluate:"), "{train_out}");
    // Independently computed RK4 values at the training indices.
    assert!(
        train_out.contains("[train_1, 1.331854, 1.331863,"),
        "{train_out}"
    );
    assert!(!train_out.contains("held_"), "{train_out}");

    // A fresh process sees only the training history plus the reserved
    // held-out observations. The evaluator selects the latter by stable id.
    let held = run(&store, &["tests/model/held_out.es"]);
    let held_out = text(&held);
    assert!(held.status.success(), "{held_out}");
    assert!(held_out.contains("run evaluate:"), "{held_out}");
    assert!(
        held_out.contains("[held_4, 0.448126, 0.448126,"),
        "{held_out}"
    );
    assert!(
        held_out.contains("[held_5, 0.305872, 0.305872,"),
        "{held_out}"
    );
    assert!(!held_out.contains("missing"), "{held_out}");

    let log = fs::read_to_string(store.join("events.log")).expect("event log");
    assert!(!log.lines().any(|line| line.starts_with("run\t")));
    assert!(!log.lines().any(|line| line.starts_with("law\t")));

    let missing = run_temp(&store, "model-missing", "mind missing\nrun absent()\nend\n");
    assert_eq!(missing.status.code(), Some(1), "{}", text(&missing));
    assert!(
        text(&missing).contains("no evaluation procedure named 'absent'"),
        "{}",
        text(&missing)
    );
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn thermodynamic_solver_comparison_verifies_the_same_conclusion() {
    let dense_store = fresh_store("thermo-dense");
    let dense = run(&dense_store, &["tests/thermo/dense.es"]);
    let dense_out = text(&dense);
    assert!(dense.status.success(), "{dense_out}");
    assert!(
        dense_out.contains("derived: has_property(copper,conducts_electricity)"),
        "{dense_out}"
    );
    assert!(
        dense_out.contains("answer: has_property(copper,conducts_electricity)"),
        "{dense_out}"
    );

    let sparse_store = fresh_store("thermo-sparse");
    let sparse = run(&sparse_store, &["tests/thermo/sparse.es"]);
    let sparse_out = text(&sparse);
    assert!(sparse.status.success(), "{sparse_out}");
    assert!(
        sparse_out.contains("derived: has_property(copper,conducts_electricity)"),
        "{sparse_out}"
    );
    assert!(
        sparse_out.contains("answer: has_property(copper,conducts_electricity)"),
        "{sparse_out}"
    );

    let dense_derived = dense_out
        .lines()
        .filter(|line| line.starts_with("derived: "))
        .count();
    let sparse_derived = sparse_out
        .lines()
        .filter(|line| line.starts_with("derived: "))
        .count();
    assert_eq!(dense_derived, 1, "{dense_out}");
    assert_eq!(sparse_derived, 1, "{sparse_out}");

    // Each run verifies one conclusion, so its abstract erasure bits per
    // verified conclusion are the reported bit total. Do not assume that the
    // event-driven implementation must win this accounting model.
    let dense_bits = erasure_bits(&dense_out);
    let sparse_bits = erasure_bits(&sparse_out);
    assert!(dense_bits > 0, "{dense_out}");
    assert!(sparse_bits > 0, "{sparse_out}");
    assert_ne!(
        dense_bits, sparse_bits,
        "the counter must distinguish the two solver implementations"
    );

    let _ = fs::remove_dir_all(&dense_store);
    let _ = fs::remove_dir_all(&sparse_store);
}

#[test]
fn bad_observations_are_refused_and_never_revised() {
    let store = fresh_store("badobs");
    let output = run_temp(
        &store,
        "bad-observations",
        "mind bad_observations\n\
         observe a: mass = 10 kg, acceleration = 5 m/s^2, force = 50 N\n\
         observe z: mass = 0 kg, acceleration = 5 m/s^2, force = 50 N\n\
         observe d: mass = 10 s, acceleration = 5 m/s^2, force = 50 N\n\
         observe a: mass = 1 kg, acceleration = 1 m/s^2, force = 1 N\n\
         end\n",
    );
    let out = text(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(
        out.contains("mass must be positive, but the observation gives 0 kg"),
        "{out}"
    );
    assert!(
        out.contains("mass has dimensions kg in earlier observations but s here"),
        "{out}"
    );
    assert!(
        out.contains("observation a is already recorded; observations are not revised"),
        "{out}"
    );
    assert!(out.contains("admitted: observe a"), "{out}");
    assert!(!out.contains("admitted: observe z"), "{out}");
    assert!(!out.contains("admitted: observe d"), "{out}");
}

#[test]
fn derive_runs_past_the_size_where_the_unindexed_solver_stopped() {
    // The unindexed solver reached its step limit at about 250 facts. This
    // program has 300, and its chain must still close.
    let store = fresh_store("scale");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut source = format!(
        "mind scale\nuse \"{}\"\n",
        root.join("lib/reason.es").display()
    );
    for i in 1..=300 {
        source.push_str(&format!("fact is_a(x{i}, c{})\n", i % 7));
    }
    source.push_str("fact is_a(c0, c1)\nfact is_a(c1, c2)\nderive 5\nend\n");
    let output = run_temp(&store, "scale", &source);
    let out = text(&output);
    assert!(output.status.success(), "{out}");
    assert!(!out.contains("computation limit"), "{out}");
    assert!(
        out.contains("derived: is_a(c0,c2) by rule isa_transitive"),
        "{out}"
    );
    assert!(out.contains("derive: saturated"), "{out}");
}

#[test]
fn a_program_that_would_exhaust_memory_is_stopped_with_a_message() {
    // Doubling a list 30 times needs about a billion nodes. Before the
    // allocation budget, the process aborted on an allocation failure with no
    // message. It must now stop with a clear error and exit code 1.
    let store = fresh_store("memory");
    let lib =
        std::env::temp_dir().join(format!("eigenstate-doubling-lib-{}.es", std::process::id()));
    fs::write(
        &lib,
        "mind doubling_lib\n\
         def derive_rounds(budget)\n\
           let out = [1]\n\
           for i in range(30)\n\
             set out = concat(out, out)\n\
           end\n\
           return [\"saturated\", len(out)]\n\
         end\n\
         end\n",
    )
    .expect("write temp library");
    let source = format!("mind doubling\nuse \"{}\"\nderive 1\nend\n", lib.display());
    let output = run_temp(&store, "memory", &source);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(out.contains("built more than"), "{out}");
    assert!(!out.contains("memory allocation"), "{out}");
}

#[test]
fn a_removed_last_record_is_refused_by_the_next_run() {
    // The head file written by the first run still names the last record. Once
    // that record is removed, the next run must refuse the log.
    let store = fresh_store("tail");
    let first = run(&store, &["examples/mind/chain.es"]);
    assert!(first.status.success(), "{}", text(&first));
    let log = store.join("events.log");
    let lines: Vec<String> = fs::read_to_string(&log)
        .expect("read log")
        .lines()
        .map(str::to_owned)
        .collect();
    let mut kept = lines[..lines.len() - 1].join("\n");
    kept.push('\n');
    fs::write(&log, kept).expect("write log");
    let second = run(&store, &["examples/mind/chain_restart.es"]);
    let out = text(&second);
    assert_eq!(second.status.code(), Some(1), "{out}");
    assert!(out.contains("records were removed from its end"), "{out}");
}

#[test]
fn a_hand_edited_record_breaks_the_chain_on_restart() {
    // The log is chained: each record carries a digest of itself and everything
    // before it. Editing one record must stop the load before any statement runs.
    let store = fresh_store("tamper");
    let first = run(&store, &["examples/mind/chain.es"]);
    assert!(first.status.success(), "{}", text(&first));
    let log_path = store.join("events.log");
    let log = fs::read_to_string(&log_path).expect("read log");
    let edited = log.replacen(
        "derived\tis_a\tcopper,conductor",
        "derived\tis_a\tcopper,gold",
        1,
    );
    assert_ne!(edited, log, "the test must change a derived record");
    fs::write(&log_path, edited).expect("write edited log");
    let restart = run(&store, &["examples/mind/chain_restart.es"]);
    let out = text(&restart);
    assert_eq!(restart.status.code(), Some(1), "{out}");
    assert!(out.contains("the hash chain breaks"), "{out}");
    assert!(!out.contains("answer:"), "{out}");
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn an_expected_head_detects_a_rewritten_log() {
    // A full rewrite with recomputed digests passes the chain check, so the head
    // recorded from the first run is the only thing that catches it.
    let store = fresh_store("head");
    let first = run(&store, &["examples/mind/chain.es"]);
    assert!(first.status.success(), "{}", text(&first));
    let head = text(&first)
        .lines()
        .find_map(|line| line.strip_prefix("log head: ").map(str::to_owned))
        .expect("the run prints its log head");
    assert_eq!(head.len(), 64, "{head}");

    let same = run_with_head(&store, &head, &["examples/mind/chain_restart.es"]);
    assert!(same.status.success(), "{}", text(&same));

    let wrong = "0".repeat(64);
    let refused = run_with_head(&store, &wrong, &["examples/mind/chain_restart.es"]);
    let out = text(&refused);
    assert_eq!(refused.status.code(), Some(1), "{out}");
    assert!(out.contains("--expect-head is"), "{out}");
    assert!(!out.contains("answer:"), "{out}");
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn a_v0_log_is_refused_with_a_clear_message() {
    let store = fresh_store("legacy");
    fs::create_dir_all(&store).expect("create store");
    fs::write(store.join("events.log"), "eigenstate-mind-log\tv0\n").expect("write v0 log");
    let output = run(&store, &["examples/mind/chain_restart.es"]);
    let out = text(&output);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(out.contains("is a v0 log"), "{out}");
    let _ = fs::remove_dir_all(&store);
}
