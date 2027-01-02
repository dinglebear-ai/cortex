use std::path::Path;

#[test]
fn all_workflow_runner_selectors_are_github_hosted() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut checked = 0;
    for entry in std::fs::read_dir(root.join(".github/workflows")).unwrap() {
        let path = entry.unwrap().path();
        if !matches!(
            path.extension().and_then(|s| s.to_str()),
            Some("yml" | "yaml")
        ) {
            continue;
        }
        let workflow = std::fs::read_to_string(&path).unwrap();
        for line in workflow.lines() {
            if let Some(selector) = line.trim().strip_prefix("runs-on:") {
                if selector.trim() == "${{ matrix.runner }}" {
                    assert_eq!(
                        path.file_name().and_then(|name| name.to_str()),
                        Some("release.yml"),
                        "{} uses an unaudited runner matrix",
                        path.display()
                    );
                    let runners = workflow
                        .lines()
                        .filter_map(|line| line.trim().strip_prefix("runner:"))
                        .map(str::trim)
                        .collect::<Vec<_>>();
                    assert_eq!(runners, ["ubuntu-24.04", "ubuntu-24.04-arm"]);
                } else if selector.trim() == "${{ matrix.os }}" {
                    assert_eq!(
                        path.file_name().and_then(|name| name.to_str()),
                        Some("ci.yml"),
                        "{} uses an unaudited desktop runner matrix",
                        path.display()
                    );
                    let runners = workflow
                        .lines()
                        .filter_map(|line| line.trim().strip_prefix("os:"))
                        .map(str::trim)
                        .collect::<Vec<_>>();
                    assert_eq!(runners, ["[macos-15, windows-latest]"]);
                } else {
                    assert!(
                        matches!(
                            selector.trim(),
                            "ubuntu-24.04" | "ubuntu-24.04-arm" | "macos-15" | "windows-latest"
                        ),
                        "{} has an unaudited runner selector: {selector}",
                        path.display()
                    );
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "no runner selectors were checked");
}

/// Shared workflows default to the private runners, so each call must name ours.
#[test]
fn shared_workflow_calls_choose_github_hosted_runners() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let calls = workflow
        .matches("uses: dinglebear-ai/workflows/.github/workflows/")
        .count();
    let hosted = workflow
        .matches("runner-labels-json: '\"ubuntu-24.04\"'")
        .count();
    assert!(calls > 0, "no shared workflow calls were checked");
    assert_eq!(
        calls, hosted,
        "every shared call in ci.yml must stay hosted"
    );
}

#[test]
fn repository_contract_keeps_pinned_validation_without_private_runner() {
    let workflow = include_str!("../.github/workflows/repository-contract.yml");
    for required in [
        "name: Repository Contract",
        "needs: [contract]",
        "if: always()",
        "repository: dinglebear-ai/workflows",
        "ref: d1a41a7af9c41189e0f1062234364f5814bda99d",
        "python3 target/scripts/check-repository-contract.py",
        "--implementation workflow-library/scripts/fleet_contract.py",
        "python3 target/scripts/test-repository-contract.py",
        "--repo target",
        "--profile rust",
        "if [[ \"$RESULT\" != \"success\" ]]",
        "exit 1",
    ] {
        assert!(workflow.contains(required), "missing contract: {required}");
    }
    assert!(!workflow.contains("secrets: inherit"));
    assert!(
        !workflow.contains("uses: dinglebear-ai/workflows/.github/workflows/fleet-contract.yml")
    );
}

#[test]
fn hosted_live_smoke_explicitly_opts_into_isolated_linux_topology() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let smoke = workflow
        .split("  mcp-integration:")
        .nth(1)
        .unwrap()
        .split("  deployment-contract:")
        .next()
        .unwrap();
    for required in [
        "runs-on: ubuntu-24.04",
        "github.event.pull_request.head.repo.full_name == github.repository",
        "LIVE_PLATFORM_POLICY: linux-full",
        "CORTEX_LIVE_DIND_AUTHORIZED: \"1\"",
        "bash tests/live/run-profile.sh smoke",
    ] {
        assert!(
            smoke.contains(required),
            "missing smoke requirement: {required}"
        );
    }
}

/// The `cc` crate (1.16 and later) runs the C compiler through a `kache`
/// `RUSTC_WRAPPER`. kache refuses `cl.exe`, so a Windows build with both fails.
#[test]
fn windows_release_build_does_not_use_kache() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workflow = std::fs::read_to_string(root.join(".github/workflows/release.yml")).unwrap();
    let job = workflow
        .split_once("\n  cortex-windows:\n")
        .expect("release.yml builds Windows")
        .1
        .split_once("\n  live-candidate-image:\n")
        .expect("the image job follows the Windows job")
        .0;
    assert!(job.contains("cargo build --release --locked --bin cortex"));
    for setup in ["kache-action", "setup-rust-kache", "RUSTC_WRAPPER:"] {
        assert!(
            !job.contains(setup),
            "the Windows build must not use {setup}"
        );
    }
}
