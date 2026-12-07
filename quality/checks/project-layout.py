"""Compare databases created by the base and candidate Project producers."""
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", help="target branch commit")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="sdable-layout-") as scratch:
        work = Path(scratch)
        base = work / "base"
        base.mkdir()
        with tempfile.TemporaryFile() as archive:
            subprocess.run(["git", "archive", args.base], cwd=ROOT, stdout=archive, check=True)
            archive.seek(0)
            subprocess.run(["tar", "-xf", "-", "-C", base], stdin=archive, check=True)
        shutil.copyfile(ROOT / PROBE, base / PROBE)
        target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
        before, after = work / "base.sqlite3", work / "candidate.sqlite3"
        produce(base, before, target)
        produce(ROOT, after, target)
        compare(before, after)


if __name__ == "__main__":
    main()
