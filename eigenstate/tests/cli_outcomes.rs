use std::fs;
use std::path::Path;
use std::process::{Command, Output};

#[test]
fn cli_reports_aggregate_and_typed_input_outcomes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let report_path = root.join("eigenstate-report.json");
    let passing = root.join("examples/kepler_period.es");
    let partial = root.join("tests/fixtures/partial_candidate_rejection.es");
    let no_admissible = root.join("tests/fixtures/no_admissible.es");
    let execution_failure = root.join("tests/fixtures/dopri_nonconvergent.es");
    let malformed = root.join("tests/conformance/rejected/wrong_length_unit.es");
    let binary = env!("CARGO_BIN_EXE_eigenstate-orbit-lab");
    let _ = fs::remove_file(&report_path);

    let run = |input: &Path| -> Output {
        Command::new(binary)
            .arg(input)
            .output()
            .expect("run CLI fixture")
    };

    let passed = run(&passing);
    assert!(
        passed.status.success(),
        "{}",
        String::from_utf8_lossy(&passed.stderr)
    );
    let passing_report = fs::read_to_string(&report_path).expect("passing report");
    assert!(passing_report.contains("\"outcome\":\"all_admissible\""));
    assert!(passing_report.contains("\"design\":\"KeplerPeriod\",\"outcome\":\"all_admissible\""));
    assert!(run(&passing).status.success());
    assert_eq!(
        fs::read_to_string(&report_path).expect("repeated passing report"),
        passing_report,
        "identical input and toolchain should produce byte-stable correctness evidence"
    );

    let partly_rejected = run(&partial);
    assert!(!partly_rejected.status.success());
    let report = fs::read_to_string(&report_path).expect("partial report");
    assert!(report.contains("\"outcome\":\"partial\""));
    assert_eq!(report.matches("\"status\":\"admissible\"").count(), 1);
    assert_eq!(report.matches("\"status\":\"rejected\"").count(), 1);

    let mixed_cases = Command::new(binary)
        .arg(&passing)
        .arg(&partial)
        .output()
        .expect("run mixed cases");
    assert!(!mixed_cases.status.success());
    let report = fs::read_to_string(&report_path).expect("mixed-case report");
    assert!(report.contains("\"outcome\":\"partial\""));
    assert!(report.contains("\"design\":\"KeplerPeriod\",\"outcome\":\"all_admissible\""));
    assert!(report.contains("\"design\":\"PartialCandidateRejection\",\"outcome\":\"partial\""));

    let none_admissible = run(&no_admissible);
    assert!(!none_admissible.status.success());
    let report = fs::read_to_string(&report_path).expect("no-admissible report");
    assert!(report.contains("\"outcome\":\"no_admissible_candidate\""));
    assert_eq!(report.matches("\"status\":\"rejected\"").count(), 2);

    let solver_failure = run(&execution_failure);
    assert!(!solver_failure.status.success());
    let report = fs::read_to_string(&report_path).expect("solver failure report");
    assert!(report.contains("\"outcome\":\"execution_failed\""));
    assert!(report.contains("\"design\":\"DOPRINonconvergent\",\"outcome\":\"partial\""));
    assert!(report.contains("\"status\":\"failed\""));
    assert!(report.contains("could not complete the propagation"));

    let malformed_output = run(&malformed);
    assert!(!malformed_output.status.success());
    let diagnostic = String::from_utf8_lossy(&malformed_output.stderr);
    assert!(
        diagnostic.contains("expected `<number> km`"),
        "{diagnostic}"
    );
    let report = fs::read_to_string(&report_path).expect("malformed-input report");
    assert!(report.contains("\"outcome\":\"malformed_input\""));
    assert!(report.contains("\"source_fingerprint_fnv1a64\":\""));
    assert!(report.contains("\"candidates\":[]"));

    let mixed_invalid = Command::new(binary)
        .arg(&passing)
        .arg(&malformed)
        .output()
        .expect("run valid and malformed cases together");
    assert!(!mixed_invalid.status.success());
    let report = fs::read_to_string(&report_path).expect("mixed valid/malformed report");
    assert!(report.contains("\"outcome\":\"malformed_input\""));
    assert_eq!(report.matches("\"input_file\":").count(), 2);
    assert!(report.contains("\"design\":\"KeplerPeriod\""));

    let unsupported = root.join("tests/conformance/rejected/unsupported_law.es");
    assert!(!run(&unsupported).status.success());
    let report = fs::read_to_string(&report_path).expect("unsupported-input report");
    assert!(report.contains("\"outcome\":\"unsupported\""));
    assert!(report.contains("v0 supports only"));

    let refused = root.join("tests/conformance/rejected/refused_domain.es");
    assert!(!run(&refused).status.success());
    let report = fs::read_to_string(&report_path).expect("refused-input report");
    assert!(report.contains("\"outcome\":\"refused\""));
    assert!(report.contains("elliptic"));

    let missing = root.join("tests/fixtures/does-not-exist.es");
    assert!(!run(&missing).status.success());
    let report = fs::read_to_string(&report_path).expect("input-read failure report");
    assert!(report.contains("\"outcome\":\"failed\""));
    assert!(report.contains("could not read input"));
}
