"""The native bootstrap must leave existing worker flags alone."""

import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from functions.launcher.entry import native_client


class Compatibility(unittest.TestCase):
    def setUp(self):
        root = TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.root = Path(root.name)

    def test_legacy_entry_modes_preserved(self):
        (self.root / "FaustLauncher.exe").touch()
        self.assertIsNotNone(native_client(self.root, []))
        for mode in (
            "--web-ui",
            "--tk-ui",
            "--mod-loader-progress",
            "--custom-translation-window",
            "--launcher-mode",
            "--addon-host",
            "--yisang-worker",
            "--native-service",
        ):
            self.assertIsNone(native_client(self.root, [mode]))


if __name__ == "__main__":
    unittest.main()
