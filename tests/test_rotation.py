"""Offline check of the production registry, embedded configuration and paths."""
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]

class RotationConfigTest(unittest.TestCase):
    def test_schedule_contains_only_registered_unique_ids(self):
        registry = (ROOT / "src/games/mod.rs").read_text()
        ids = set(re.findall(r'"([a-z0-9-]+)" => Some\(Self::', registry))
        schedule = [s.split("#",1)[0].strip() for s in (ROOT/"rotation.conf").read_text().splitlines()]
        schedule = [s for s in schedule if s]
        self.assertTrue(schedule, "rotation must not be empty")
        self.assertEqual(len(schedule),len(set(schedule)))
        self.assertTrue(set(schedule) <= ids)

    def test_dispatch_not_remote_command(self):
        main = (ROOT / "src/main.rs").read_text()
        registry = (ROOT / "src/games/mod.rs").read_text()
        self.assertIn('include_str!("../rotation.conf")',main)
        self.assertEqual(main.count("rotation::select_daily("),1)
        self.assertIn("block_tarpit::launch()",registry)
        self.assertIn("rogue_access::launch()",registry)
        self.assertNotIn("Command::",registry)
        self.assertNotIn("SSH_ORIGINAL_COMMAND",main)

    def test_rename_keeps_original_volume_and_wrapper(self):
        compose=(ROOT/"compose.yaml").read_text()
        docker=(ROOT/"Dockerfile").read_text()
        self.assertIn("name: fail2play",compose)
        self.assertIn("block-tarpit_high-scores",compose)
        self.assertIn("COPY match_schema.sql rotation.conf",docker)
        self.assertIn("/usr/local/bin/fail2play", (ROOT/"session.sh").read_text())

if __name__ == "__main__":
    unittest.main()
