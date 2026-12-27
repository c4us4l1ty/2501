use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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
    assert!(log.starts_with("eigenstate-mind-log\tv0\n"));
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
