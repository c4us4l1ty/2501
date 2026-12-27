//! The in-house physics task suite (S3).
//!
//! Each case is a list of steps. Every step is a separate `eigenstate mind`
//! process on the same store, so a later step tests restart retention for real:
//! it can only see what the log gave it. Each step states the exit code it must
//! have, text that must appear, and text that must not appear. The expected
//! values were worked out by hand from the physics, not taken from the program.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Step {
    file: &'static str,
    exit: i32,
    contains: &'static [&'static str],
    lacks: &'static [&'static str],
}

struct Case {
    name: &'static str,
    steps: &'static [Step],
}

const CASES: &[Case] = &[
    // v = u + a t and s = u t + a t^2 / 2, with u = 3 m/s, a = 9.8 m/s^2, t = 2 s:
    // v = 3 + 19.6 = 22.6 m/s, and s = 6 + 19.6 = 25.6 m. The restart must answer
    // from the log and admit nothing.
    Case {
        name: "kinematics",
        steps: &[
            Step {
                file: "kinematics.es",
                exit: 0,
                contains: &[
                    "answer: end_speed = 22.6 m/s",
                    "answer: distance = 25.6 m",
                    "basis: computed from its inputs; dimensions checked",
                ],
                lacks: &[],
            },
            Step {
                file: "kinematics_restart.es",
                exit: 0,
                contains: &["answer: end_speed = 22.6 m/s", "answer: distance = 25.6 m"],
                lacks: &["admitted:", "refused:"],
            },
        ],
    },
    // E = m v^2 / 2 with m = 2 kg, v = 3 m/s: 0.5 * 2 * 9 = 9 J.
    Case {
        name: "kinetic_energy",
        steps: &[Step {
            file: "kinetic_energy.es",
            exit: 0,
            contains: &["answer: kinetic = 9 J"],
            lacks: &[],
        }],
    },
    // 2 km over 4 s is 500 m/s. The inputs are converted to SI before dividing.
    Case {
        name: "unit_conversion",
        steps: &[Step {
            file: "unit_conversion.es",
            exit: 0,
            contains: &["answer: mean_speed = 500 m/s"],
            lacks: &[],
        }],
    },
    // A force plus a mass is refused, and no answer is given for it.
    Case {
        name: "unit_mismatch",
        steps: &[Step {
            file: "unit_mismatch.es",
            exit: 1,
            contains: &["dimension mismatch: kg*m/s^2 cannot be combined with kg"],
            lacks: &["answer: nonsense"],
        }],
    },
    // A given value is not revised by restating it. The first value stays in force.
    Case {
        name: "given_conflict",
        steps: &[Step {
            file: "given_conflict.es",
            exit: 1,
            contains: &[
                "body_mass is already known; use revise to supersede it",
                "answer: body_mass = 10 kg",
            ],
            lacks: &["answer: body_mass = 20 kg"],
        }],
    },
    // Law recovery and retention. Four observations of E = m v^2 / 2 admit the law
    // with constant 0.5. It must still be usable after a restart. A later
    // observation that disagrees by 50% retires it, and the retirement must
    // survive a restart too.
    Case {
        name: "kinetic_law",
        steps: &[
            Step {
                file: "fit_kinetic.es",
                exit: 0,
                contains: &[
                    "fit energy from mass, speed: 1 law(s) accepted",
                    "law energy ~ mass^1 * speed^2: energy = 0.5 * mass^1 * speed^2 (usable; evidence: k1, k2, k3, k4; basis: tested within 1% on 4 observation(s)",
                ],
                lacks: &[],
            },
            Step {
                file: "fit_kinetic_restart.es",
                exit: 0,
                contains: &["(usable; evidence: k1, k2, k3, k4"],
                lacks: &["admitted:"],
            },
            Step {
                file: "fit_kinetic_falsify.es",
                exit: 0,
                contains: &[
                    "contradicted: law energy ~ mass^1 * speed^2 by observation k5: observation k5 disagrees by 50.00%",
                    "(contradicted by k5",
                ],
                lacks: &["(usable;"],
            },
            Step {
                file: "fit_kinetic_restart.es",
                exit: 0,
                contains: &["(contradicted by k5"],
                lacks: &["(usable;"],
            },
        ],
    },
    // The true law stated with two observations is refused for the count. One
    // agreement is a single coincidence away from a wrong law.
    Case {
        name: "too_few_observations",
        steps: &[Step {
            file: "too_few_observations.es",
            exit: 1,
            contains: &["needs at least 3 observations that measure all of these variables, but there are 2"],
            lacks: &["admitted: law", "usable;"],
        }],
    },
    // A restated constant within the tolerance is the same law and is kept as
    // unchanged; a constant 20% away is refused. Both run on the same store.
    Case {
        name: "restated_constant",
        steps: &[
            Step {
                file: "fit_kinetic.es",
                exit: 0,
                contains: &["admitted: law energy = 0.5 * mass^1 * speed^2"],
                lacks: &[],
            },
            Step {
                file: "restate_kinetic.es",
                exit: 1,
                contains: &[
                    "unchanged: law energy ~ mass^1 * speed^2 is already admitted; the claim agrees with its constant 0.5 within the tolerance",
                    "law energy ~ mass^1 * speed^2 is already admitted with constant 0.5",
                ],
                lacks: &["admitted: law"],
            },
        ],
    },
    // The same law from noisy data, within about 0.8% per observation. Averaging
    // the implied constants recovers 0.5 and every observation agrees within the
    // tolerance. Trusting the first observation alone refuses the true law, so
    // this case also checks the averaging.
    Case {
        name: "kinetic_law_noisy",
        steps: &[Step {
            file: "fit_kinetic_noisy.es",
            exit: 0,
            contains: &[
                "admitted: law energy = 0.5 * mass^1 * speed^2 (evidence: m1;m2;m3;m4; largest disagreement 0.81%)",
                "fit energy from mass, speed: 1 law(s) accepted",
            ],
            lacks: &["disagrees by"],
        }],
    },
    // A wrong constant (1 for the true 1/2) for the right shape is refused by
    // the gate, against the same observations.
    Case {
        name: "wrong_constant",
        steps: &[Step {
            file: "claim_wrong_kinetic.es",
            exit: 1,
            contains: &[
                "observation c1 disagrees by 100.00%",
                "laws: none admitted",
            ],
            lacks: &["admitted: law", "usable;"],
        }],
    },
    // The data are m a + 1 N, which no product of integer powers fits. The honest
    // answer is that no candidate is admissible, and the run still exits 0.
    Case {
        name: "no_power_law",
        steps: &[Step {
            file: "fit_no_power_law.es",
            exit: 0,
            contains: &["fit force from mass, acceleration: no admissible candidate"],
            lacks: &["law(s) accepted", "admitted: law"],
        }],
    },
];

fn physics_program(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/physics")
        .join(file)
}

fn run_step(store: &Path, file: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_eigenstate-orbit-lab"))
        .arg("mind")
        .arg("--store")
        .arg(store)
        .arg(physics_program(file))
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

#[test]
fn physics_suite_passes() {
    let mut failures = Vec::new();
    for case in CASES {
        let store = std::env::temp_dir().join(format!(
            "eigenstate-physics-{}-{}",
            case.name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&store);
        for (index, step) in case.steps.iter().enumerate() {
            let output = run_step(&store, step.file);
            let out = text(&output);
            let label = format!("{} step {} ({})", case.name, index + 1, step.file);
            if output.status.code() != Some(step.exit) {
                failures.push(format!(
                    "{label}: exit {:?}, expected {}\n{out}",
                    output.status.code(),
                    step.exit
                ));
                // A later step depends on this one, so stop this case here.
                break;
            }
            for needle in step.contains {
                if !out.contains(needle) {
                    failures.push(format!("{label}: missing {needle:?}\n{out}"));
                }
            }
            for needle in step.lacks {
                if out.contains(needle) {
                    failures.push(format!("{label}: unexpected {needle:?}\n{out}"));
                }
            }
        }
        let _ = fs::remove_dir_all(&store);
    }
    assert!(
        failures.is_empty(),
        "{} physics check(s) failed:\n{}",
        failures.len(),
        failures.join("\n---\n")
    );
}
