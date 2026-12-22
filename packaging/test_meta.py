"""Tests for meta.py. Run: python3 -m unittest discover -s packaging"""

import os
import shlex
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import meta  # noqa: E402

META = os.path.join(os.path.dirname(os.path.abspath(__file__)), "meta.py")

GUI_TOML = """\
[package]
name = "comparecaracal-gui"   # trailing comment
version.workspace = true

[dependencies]
slint = "1.18"

# A comment line
[package.metadata.glowingcat]
name = "CompareCaracal"
slug = "comparecaracal"
bundle_id = "com.comparecaracal.gui"  # current ID
cli = "comparecaracal"

[package.metadata.deb]
section = "utils"
"""


class MetaTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.old = os.getcwd()
        os.chdir(self.tmp.name)
        os.environ.pop("GLOWINGCAT_CRATE", None)

    def tearDown(self):
        os.chdir(self.old)
        self.tmp.cleanup()

    def write(self, path, text):
        os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)

    def test_simple_reader_matches_tomllib(self):
        name, table = meta.read_simple(GUI_TOML)
        self.assertEqual(name, "comparecaracal-gui")
        self.assertEqual(
            table,
            {
                "name": "CompareCaracal",
                "slug": "comparecaracal",
                "bundle_id": "com.comparecaracal.gui",
                "cli": "comparecaracal",
            },
        )
        try:
            import tomllib
        except ImportError:
            return
        data = tomllib.loads(GUI_TOML)
        self.assertEqual(table, data["package"]["metadata"]["glowingcat"])

    def test_defaults_for_a_gui_crate(self):
        self.write("gui/Cargo.toml", GUI_TOML)
        m = meta.metadata()
        self.assertEqual(m["crate_dir"], "gui")
        self.assertEqual(m["package"], "comparecaracal-gui")
        self.assertEqual(m["gui_bin"], "comparecaracal-gui")
        self.assertEqual(m["launcher_bin"], "comparecaracal-launch")
        self.assertEqual(m["macos_cli"], "Resources/bin/comparecaracal")
        self.assertEqual(m["icns"], os.path.join("gui", "src", "resources", "app_icon.icns"))
        self.assertEqual(m["windows_iss"], "packaging/windows/comparecaracal.iss")
        self.assertEqual(m["dmg_name"], "{name}-{target}")
        self.assertEqual(m["macos_resources"], "")

    def test_root_crate_and_overrides(self):
        self.write(
            "Cargo.toml",
            '[package]\nname = "glowing-cat-installer"\n\n'
            "[package.metadata.glowingcat]\n"
            'name = "Glowing Cat Software Installer"\n'
            'slug = "glowing-cat-installer"\n'
            'bundle_id = "cloud.lesh.glowingcatinstaller"\n'
            'icns = "resources/icons/app_icon.icns"\n'
            'dmg_name = "GlowingCatInstaller-{version}-{arch}"\n',
        )
        m = meta.metadata()
        self.assertEqual(m["crate_dir"], ".")
        self.assertEqual(m["gui_bin"], "glowing-cat-installer")
        self.assertEqual(m["icns"], "resources/icons/app_icon.icns")
        self.assertEqual(m["cli"], "")
        self.assertEqual(m["macos_cli"], "")

    def test_shell_output_quotes_spaces(self):
        self.write(
            "Cargo.toml",
            '[package]\nname = "x"\n[package.metadata.glowingcat]\n'
            'name = "Two Words"\nslug = "x"\nbundle_id = "a.b"\n',
        )
        out = subprocess.run(
            [sys.executable, META, "--shell"], check=True, capture_output=True, text=True
        ).stdout
        self.assertIn("export GC_NAME='Two Words'\n", out)
        cmd = f"{shlex.quote(sys.executable)} {shlex.quote(META)}"
        env = subprocess.run(
            ["bash", "-c", f'eval "$({cmd} --shell)"; printf %s "$GC_NAME"'],
            check=True,
            capture_output=True,
            text=True,
        ).stdout
        self.assertEqual(env, "Two Words")

    def test_errors(self):
        self.write("Cargo.toml", '[package]\nname = "x"\n[package.metadata.glowingcat]\nname = "X"\n')
        with self.assertRaises(SystemExit):
            meta.metadata()
        self.write(
            "Cargo.toml",
            '[package]\nname = "x"\n[package.metadata.glowingcat]\n'
            'name = "X"\nslug = "x"\nbundle_id = "a.b"\ntypo = "1"\n',
        )
        with self.assertRaises(SystemExit):
            meta.metadata()
        self.write(
            "Cargo.toml",
            '[package]\nname = "x"\n[package.metadata.glowingcat]\n'
            'name = "X"\nslug = "Bad Slug"\nbundle_id = "a.b"\n',
        )
        with self.assertRaises(SystemExit):
            meta.metadata()


if __name__ == "__main__":
    unittest.main()
