"""Compare Project layouts or reopen a published database through the desktop host."""
import argparse
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
PROBE = Path("crates/sdable-core/examples/project-layout.rs")
PUBLISHED_SOURCE = "e2a67b02a5a106b7e007615f8c6e6088f0451855"
DESKTOP_TESTS = (
    "project_data::upgrade::copy_tests::original_project_copy_reopens_through_host_preserving_every_source_table",
    "project_data::upgrade::copy_tests::published_project_reopens_with_its_draft_definition_and_receipts",
    "project_data::upgrade::copy_tests::definition_comparison_rejects_unexpected_values_and_missing_rows",
)
TOKENS = re.compile(
    r"""(?P<skip>\s+|--[^\n]*|/\*.*?\*/)|'(?:''|[^'])*'|"(?:""|[^"])*"|"""
    r"""`(?:``|[^`])*`|\[[^\]]*\]|[\w$]+|->>|->|\|\||<<|>>|<>|!=|==|<=|>=|.""",
    re.S,
)


def inventory(database):
    with sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True) as db:
        version = db.execute("PRAGMA user_version").fetchone()[0]
        rows = db.execute(
            "SELECT type,name,tbl_name,sql FROM sqlite_schema "
            "WHERE name NOT GLOB 'sqlite_*' ORDER BY type,name"
        )
        objects = {}
        for kind, name, owner, sql in rows:
            tokens = tuple(t[0] for t in TOKENS.finditer(sql) if t.lastgroup != "skip")
            objects[(kind, name)] = (owner, tokens)
        return version, objects


def compare(before, after):
    old_version, old = inventory(before)
    new_version, new = inventory(after)
    changes = [f"{key[0]} {key[1]}" for key in sorted(old.keys() | new.keys())
               if old.get(key) != new.get(key)]
    print(f"Project database {old_version} -> {new_version}, {len(changes)} changed objects")
    if new_version < old_version or (new_version == old_version and changes):
        raise SystemExit("Project layout/version mismatch:\n" + "\n".join(changes))


def produce(tree, destination, target):
    subprocess.run(["cargo", "run", "--locked", "-p", "sdable-core", "--example",
                    "project-layout", "--", destination], cwd=tree,
                   env=dict(os.environ, CARGO_TARGET_DIR=str(target)), check=True)


def verify_desktop_upgrade(source):
    version, _ = inventory(source)
    if version != 1:
        raise SystemExit(f"Expected published Project layout 1, got {version}")
    result = subprocess.run(
        ["node", "tooling/build/src/application-build-context.ts", "--env", "test", "run",
         "cargo", "test", "--locked", "--offline", "-p", "sdable-desktop", "--lib", "--",
         "--test-threads=1", "--include-ignored", "--exact", "--color", "never",
         "--format", "pretty", *DESKTOP_TESTS],
        cwd=ROOT, env=dict(os.environ, SDABLE_PROJECT_UPGRADE_COPY=str(source)),
        stdout=subprocess.PIPE, text=True,
    )
    print(result.stdout, end="", flush=True)
    result.check_returncode()
    passed = set(result.stdout.splitlines())
    missing = [name for name in DESKTOP_TESTS if f"test {name} ... ok" not in passed]
    if missing:
        raise SystemExit("Missing successful desktop upgrade tests: " + ", ".join(missing))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", nargs="?", help="target branch commit")
    parser.add_argument("--desktop-upgrade", action="store_true",
                        help="reopen a temporary v0.1.0 Project database on macOS")
    args = parser.parse_args()
    if args.desktop_upgrade == bool(args.base):
        parser.error("provide either a base commit or --desktop-upgrade")
    source = PUBLISHED_SOURCE if args.desktop_upgrade else args.base
    with tempfile.TemporaryDirectory(prefix="sdable-layout-") as scratch:
        work = Path(scratch)
        base = work / "base"
        base.mkdir()
        with tempfile.TemporaryFile() as archive:
            subprocess.run(["git", "archive", source], cwd=ROOT, stdout=archive, check=True)
            archive.seek(0)
            subprocess.run(["tar", "-xf", "-", "-C", base], stdin=archive, check=True)
        shutil.copyfile(ROOT / PROBE, base / PROBE)
        target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
        before, after = work / "base.sqlite3", work / "candidate.sqlite3"
        produce(base, before, target)
        if args.desktop_upgrade:
            verify_desktop_upgrade(before)
            return
        produce(ROOT, after, target)
        compare(before, after)


if __name__ == "__main__":
    main()
