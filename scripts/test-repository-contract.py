#!/usr/bin/env python3
"""Hermetic checks for the repository contract adapter."""

from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent
ADAPTER = ROOT / "scripts/check-repository-contract.py"
UPSTREAM = """
import tomllib

class Finding:
    def __init__(self, check, path, message):
        self.check, self.path, self.message = check, path, message
    def render(self):
        return f"{self.check}: {self.path}: {self.message}"

def check(repo, profile):
    findings = [Finding("symlink-convention", "AGENTS.md", "legacy CLAUDE.md ownership")]
    toolchain = tomllib.loads((repo / "rust-toolchain.toml").read_text())["toolchain"]
    if toolchain["channel"] != "1.97.1":
        findings.append(Finding("toolchain-pinned", "rust-toolchain.toml", 'channel must equal "1.97.1"'))
    if "clippy" not in toolchain["components"]:
        findings.append(Finding("toolchain-pinned", "rust-toolchain.toml", "missing components: clippy"))
    if (repo / "install.sh").exists():
        findings.append(Finding("no-arm-contract", "install.sh", "ARM outside fleet contract"))
    if (repo / "scripts/install.sh").exists():
        findings.append(Finding("no-arm-contract", "scripts/install.sh", "ARM outside fleet contract"))
    if (repo / "nested/install.sh").exists():
        findings.append(Finding("no-arm-contract", "nested/install.sh", "unknown carrier"))
    if (repo / "package.json").exists():
        findings.append(Finding("no-arm-contract", "package.json", "ARM outside fleet contract"))
    for name in ("docs-frontmatter", "future-contract-check"):
        if (repo / name).exists():
            findings.append(Finding(name, "fixture", "must remain enforced"))
    return findings
"""


class ContractAdapterTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / "repo"
        (self.root / "scripts").mkdir(parents=True)
        shutil.copyfile(ROOT / "rust-toolchain.toml", self.root / "rust-toolchain.toml")
        shutil.copyfile(ROOT / "scripts/check-agent-memory-symlinks.sh",
                        self.root / "scripts/check-agent-memory-symlinks.sh")
        (self.root / "AGENTS.md").write_text("# Canonical instructions\n")
        for name in ("CLAUDE.md", "GEMINI.md"):
            (self.root / name).symlink_to("AGENTS.md")
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)
        subprocess.run(["git", "-C", str(self.root), "add", "."], check=True)
        self.implementation = Path(self.temp.name) / "fleet_contract.py"
        self.implementation.write_text(UPSTREAM)

    def invoke(self):
        return subprocess.run(
            [sys.executable, str(ADAPTER), "--repo", str(self.root),
             "--implementation", str(self.implementation), "--profile", "rust"],
            text=True, capture_output=True, timeout=15, check=False,
        )

    def test_current_repository_passes(self):
        result = self.invoke()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("Cortex instruction and native ARM rules", result.stdout)

    def test_requires_exact_build_toolchain_and_preserves_component_checks(self):
        path = self.root / "rust-toolchain.toml"
        current = path.read_text()
        for other in ("1.97.1", "stable", "1.99.2"):
            with self.subTest(channel=other):
                path.write_text(current.replace("1.99.1", other))
                self.assertNotEqual(self.invoke().returncode, 0)
        path.write_text(current.replace('"clippy"', '"rust-src"'))
        result = self.invoke()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("missing components: clippy", result.stdout)

    def test_qualified_arm_installer_exception(self):
        for name in ("install.sh", "scripts/install.sh", ".github/workflows/release.yml"):
            target = self.root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, target)
        result = self.invoke()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        (self.root / "nested").mkdir()
        (self.root / "nested/install.sh").write_text("arm64\n")
        result = self.invoke()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no-arm-contract: nested/install.sh", result.stdout)
        (self.root / "nested/install.sh").unlink()
        (self.root / "package.json").write_text("arm64\n")
        result = self.invoke()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no-arm-contract: package.json", result.stdout)

    def test_rejects_carrier_and_qualification_drift(self):
        for name in ("install.sh", "scripts/install.sh", ".github/workflows/release.yml"):
            target = self.root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, target)
        for name, old, new in (
            ("install.sh", "dinglebear-ai/cortex", "foreign/cortex"),
            ("install.sh", "cortex-macos-arm64", "cortex-macos-arm64.tar.gz"),
            ("install.sh", "linux:aarch64|linux:arm64", "linux:riscv64"),
            (".github/workflows/release.yml", "ubuntu-24.04-arm", "ubuntu-24.04"),
            ("scripts/install.sh", "dinglebear-ai/cortex", "foreign/cortex"),
            ("scripts/install.sh", 'exec sh "$script_dir/../install.sh" "$@"', 'exec sh other.sh'),
        ):
            with self.subTest(name=name, drift=new):
                path = self.root / name
                original = path.read_text()
                self.assertIn(old, original)
                path.write_text(original.replace(old, new))
                self.assertNotEqual(self.invoke().returncode, 0)
                path.write_text(original)

    def test_arm_installer_requires_release_qualification(self):
        (self.root / "scripts/install.sh").write_text("arm64\n")
        result = self.invoke()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no-arm-contract: scripts/install.sh", result.stdout)

    def test_rejects_missing_shared_alias(self):
        (self.root / "GEMINI.md").unlink()
        self.assertNotEqual(self.invoke().returncode, 0)

    def test_enforces_authority_even_without_upstream_findings(self):
        self.implementation.write_text("def check(repo, profile): return []\n")
        (self.root / "CLAUDE.md").unlink()
        (self.root / "CLAUDE.md").write_text("Independent copy\n")
        self.assertNotEqual(self.invoke().returncode, 0)

    def test_preserves_frontmatter_failure(self):
        (self.root / "docs-frontmatter").touch()
        result = self.invoke()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("docs-frontmatter", result.stdout)

    def test_preserves_unknown_future_failures(self):
        (self.root / "future-contract-check").touch()
        result = self.invoke()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("future-contract-check", result.stdout)

    def test_missing_implementation_fails_closed(self):
        self.implementation.unlink()
        self.assertNotEqual(self.invoke().returncode, 0)

    def test_upstream_exception_fails_closed(self):
        self.implementation.write_text("def check(repo, profile): raise RuntimeError('failed')\n")
        self.assertNotEqual(self.invoke().returncode, 0)

    def test_missing_replacement_validator_fails_closed(self):
        (self.root / "scripts/check-agent-memory-symlinks.sh").unlink()
        self.assertNotEqual(self.invoke().returncode, 0)


if __name__ == "__main__":
    unittest.main()
