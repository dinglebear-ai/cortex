"""Check that portable clients use the existing canonical skills."""
import json
import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]

class PortablePluginTests(unittest.TestCase):
    def test_manifest(self):
        for name in ("cortex", "install-cortex"):
            path = ROOT / "plugins" / name
            manifest = json.loads((path / "plugin.json").read_text())
            self.assertEqual(manifest["name"], name)
            self.assertIn("$schema", manifest)
            self.assertNotIn("hooks", manifest)
            self.assertNotIn("version", manifest)
            self.assertNotIn("mcpServers", manifest)
            self.assertTrue(list((path / "skills").glob("*/SKILL.md")))
