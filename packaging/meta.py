#!/usr/bin/env python3
"""Print an app's packaging metadata from [package.metadata.glowingcat].

Run from the app's repository root:

    meta.py --shell    # `export KEY='value'` lines, for `eval` in bash
    meta.py --github   # `key=value` lines, for $GITHUB_OUTPUT

The table lives in `gui/Cargo.toml` when the app has a `gui/` crate, else in
the root `Cargo.toml` (GLOWINGCAT_CRATE=<dir> picks another crate). Every
value is a string:

    [package.metadata.glowingcat]
    name = "CompareCaracal"            # display name, .app and .dmg names
    slug = "comparecaracal"            # lower-case file and package names
    bundle_id = "com.comparecaracal.gui"
    cli = "comparecaracal"             # optional command-line binary
    macos_cli = "Resources/bin/comparecaracal"   # optional, under Contents/
    info_plist_extra = "packaging/Info-extra.plist"   # optional, repo-relative

Optional keys and their defaults: gui_bin (the crate's package name),
launcher_bin ("<slug>-launch"), icns ("<crate>/src/resources/app_icon.icns"),
macos_min ("10.13"), windows_iss ("packaging/windows/<slug>.iss"), dmg_name
("{name}-{target}"; also {version} and {arch}) and macos_resources (a
repo-relative folder copied to the same path under Contents/Resources).

Python 3.9 (macOS's /usr/bin/python3) has no tomllib, so a small reader for
this one table is used when tomllib is missing. It accepts only
`key = "string"` lines, which is all the table may contain.
"""

import os
import re
import shlex
import sys

REQUIRED = ("name", "slug", "bundle_id")
OPTIONAL = (
    "gui_bin",
    "launcher_bin",
    "cli",
    "macos_cli",
    "icns",
    "macos_min",
    "info_plist_extra",
    "windows_iss",
    "dmg_name",
    "macos_resources",
)
TABLE = "package.metadata.glowingcat"


def crate_dir():
    if os.environ.get("GLOWINGCAT_CRATE"):
        return os.path.normpath(os.environ["GLOWINGCAT_CRATE"])
    if os.path.isfile(os.path.join("gui", "Cargo.toml")):
        return "gui"
    return "."


def read_simple(text):
    """Return (package name, glowingcat table) from Cargo.toml text."""
    section = None
    package_name = None
    table = {}
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        m = re.match(r"^\[([^\]]+)\]\s*(#.*)?$", line)
        if m:
            section = m.group(1).strip()
            continue
        m = re.match(r'^([A-Za-z0-9_-]+)\s*=\s*"((?:[^"\\]|\\.)*)"\s*(#.*)?$', line)
        if not m:
            if section == TABLE:
                sys.exit(f"meta.py: unsupported line in [{TABLE}]: {raw!r}")
            continue
        key, value = m.group(1), m.group(2).replace('\\"', '"').replace("\\\\", "\\")
        if section == "package" and key == "name":
            package_name = value
        elif section == TABLE:
            table[key] = value
    return package_name, table


def read(path):
    with open(path, encoding="utf-8") as f:
        text = f.read()
    try:
        import tomllib
    except ImportError:
        return read_simple(text)
    data = tomllib.loads(text)
    pkg = data.get("package", {})
    return pkg.get("name"), pkg.get("metadata", {}).get("glowingcat", {})


def metadata():
    crate = crate_dir()
    path = os.path.join(crate, "Cargo.toml")
    package_name, table = read(path)
    if not table:
        sys.exit(f"meta.py: no [{TABLE}] table in {path}")
    for key in REQUIRED:
        if not isinstance(table.get(key), str) or not table[key]:
            sys.exit(f"meta.py: [{TABLE}] in {path} needs {key} = \"...\"")
    unknown = set(table) - set(REQUIRED) - set(OPTIONAL)
    if unknown:
        sys.exit(f"meta.py: unknown keys in [{TABLE}]: {', '.join(sorted(unknown))}")
    slug = table["slug"]
    if not re.fullmatch(r"[a-z0-9][a-z0-9-]*", slug):
        sys.exit(f"meta.py: slug {slug!r} must be lower-case letters, digits and '-'")

    m = dict(table)
    m["crate_dir"] = crate
    m["package"] = package_name or f"{slug}-gui"
    m.setdefault("gui_bin", m["package"])
    m.setdefault("launcher_bin", f"{slug}-launch")
    m.setdefault("cli", "")
    m.setdefault("macos_cli", f"Resources/bin/{m['cli']}" if m["cli"] else "")
    icns = os.path.join(crate, "src", "resources", "app_icon.icns")
    m.setdefault("icns", os.path.normpath(icns))
    m.setdefault("macos_min", "10.13")
    m.setdefault("info_plist_extra", "")
    m.setdefault("windows_iss", f"packaging/windows/{slug}.iss")
    m.setdefault("dmg_name", "{name}-{target}")
    m.setdefault("macos_resources", "")
    return m


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else "--shell"
    m = metadata()
    for key in sorted(m):
        value = m[key]
        if "\n" in value:
            sys.exit(f"meta.py: {key} must be one line")
        if mode == "--github":
            print(f"{key}={value}")
        elif mode == "--shell":
            print(f"export GC_{key.upper()}={shlex.quote(value)}")
        else:
            sys.exit("usage: meta.py [--shell | --github]")


if __name__ == "__main__":
    main()
