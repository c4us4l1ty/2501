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
