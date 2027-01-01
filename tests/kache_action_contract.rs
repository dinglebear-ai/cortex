use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

const S3_ENV: [&str; 5] = [
    "KACHE_S3_ACCESS_KEY",
    "KACHE_S3_SECRET_KEY",
    "KACHE_S3_ENDPOINT",
    "KACHE_S3_BUCKET",
    "KACHE_S3_PREFIX",
];

fn repo_path(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn mode_for_values(values: &[Option<&str>; 5]) -> String {
    let mut command = Command::new("bash");
    command
        .arg(repo_path("scripts/ci/kache-s3-mode.sh"))
        .env_clear();
    for (name, value) in S3_ENV.iter().zip(values) {
        if let Some(value) = value {
            command.env(name, value);
        }
    }
    let output = command.output().expect("kache S3 mode helper must run");
    assert!(output.status.success(), "mode helper must succeed");
    String::from_utf8(output.stdout)
        .expect("mode must be UTF-8")
        .trim()
        .to_owned()
}

fn mode_for_present_fields(present: u8) -> String {
    let mut values = [None; 5];
    for (index, value) in values.iter_mut().enumerate() {
        if present & (1 << index) != 0 {
            *value = Some("value");
        }
    }
    mode_for_values(&values)
}

fn yaml(path: &str) -> Value {
    serde_saphyr::from_str(
        &std::fs::read_to_string(repo_path(path)).expect("YAML file must be readable"),
    )
    .expect("YAML file must parse")
}

#[test]
fn kache_remote_requires_every_nonempty_s3_field() {
    let complete = (1 << S3_ENV.len()) - 1;
    for present in 0..=complete {
        let expected = if present == complete {
            "remote"
        } else {
            "local"
        };
        assert_eq!(
            mode_for_present_fields(present as u8),
            expected,
            "unexpected mode for field bitset {present:05b}"
        );
    }
}

#[test]
fn kache_remote_rejects_unsafe_values_in_every_s3_field() {
    let valid = [
        "AKIAEXAMPLE123",
        "secret/+==._:-",
        "https://s3.example.test",
        "kache-cache",
        "rust/v1",
    ];
    assert_eq!(
        mode_for_values(&valid.map(Some)),
        "remote",
        "realistic punctuation must remain valid"
    );

    for invalid in ["", " ", "\t", "\n", "\r", "bad\"value", "bad\\value"] {
        for index in 0..S3_ENV.len() {
            let mut values = valid.map(Some);
            values[index] = Some(invalid);
            assert_eq!(
                mode_for_values(&values),
                "local",
                "{} must reject hostile value {invalid:?}",
                S3_ENV[index]
            );
        }
    }
}

#[test]
fn release_and_action_have_exact_s3_wiring() {
    let action = yaml(".github/actions/setup-rust-kache/action.yml");
    let release = yaml(".github/workflows/release.yml");
    let inputs = action["inputs"].as_object().expect("inputs map");
    assert_eq!(inputs["toolchain"]["default"].as_str(), Some("1.99.1"));
    assert_eq!(inputs["s3-endpoint"]["default"].as_str(), Some(""));
    assert!(!inputs.contains_key("s3-access-key"));
    assert!(!inputs.contains_key("s3-secret-key"));

    let release_steps = release["jobs"]["cortex-linux"]["steps"]
        .as_array()
        .expect("cortex-linux steps must be a sequence");
    let setup = release_steps
        .iter()
        .find(|step| step["name"].as_str() == Some("Install Rust and kache"))
        .expect("release Kache setup");
    assert_eq!(
        setup["uses"].as_str(),
        Some("./.github/actions/setup-rust-kache")
    );
    let supplied = setup["with"].as_object().expect("release input map");
    assert_eq!(supplied.len(), 1);
    assert_eq!(
        supplied["s3-endpoint"].as_str(),
        Some("${{ vars.KACHE_S3_ENDPOINT }}")
    );

    let steps = action["runs"]["steps"].as_array().expect("composite steps");
    let profile = steps
        .iter()
        .find(|step| step["id"].as_str() == Some("profile"))
        .expect("pre-provisioned cache profile gate");
    let condition = profile["if"].as_str().expect("profile condition");
    for required in [
        "github.event_name == 'push'",
        "refs/heads/main",
        "runner.environment == 'self-hosted'",
        "runner.os == 'Linux'",
    ] {
        assert!(
            condition.contains(required),
            "missing profile gate: {required}"
        );
    }
    assert_eq!(
        profile["env"]["CACHE_ENDPOINT"].as_str(),
        Some("${{ inputs.s3-endpoint }}")
    );
    assert!(
        profile["run"]
            .as_str()
            .unwrap()
            .contains("credentials_file")
    );
    let configure = steps
        .iter()
        .find(|step| {
            step["run"]
                .as_str()
                .is_some_and(|run| run.contains("[cache.remote]"))
        })
        .expect("job-private config");
    assert_eq!(
        configure["if"].as_str(),
        Some("steps.profile.outputs.usable == 'true'")
    );
    let run = configure["run"].as_str().unwrap();
    assert!(
        run.contains("profile = \"kache\"")
            && run.contains("bucket = \"kache\"")
            && run.contains("prefix = \"rust\"")
    );
    assert!(run.contains("mktemp -d") && run.contains("remote_readonly"));
    assert!(steps.iter().any(|step| {
        step["uses"]
            .as_str()
            .is_some_and(|uses| uses.starts_with("Swatinem/rust-cache@"))
    }));
}
