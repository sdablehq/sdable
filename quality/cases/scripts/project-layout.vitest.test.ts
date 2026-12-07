import { test } from "vitest";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { repositoryRoot } from "../../config/test-paths.ts";

test("Project layout comparison rejects an unversioned schema change and preserves SQL literals", () => {
  const script = `
from pathlib import Path
from tempfile import TemporaryDirectory
import runpy
import sqlite3
compare = runpy.run_path("quality/checks/project-layout.py")["compare"]
with TemporaryDirectory() as directory:
    def database(name, sql, version):
        path = Path(directory) / name
        with sqlite3.connect(path) as db:
            db.executescript(sql)
            db.execute(f"PRAGMA user_version={version}")
        return path
    base = database("base", "CREATE TABLE demo (x TEXT DEFAULT 'two words')", 2)
    formatted = database("format", "CREATE TABLE demo ( x TEXT  DEFAULT 'two words' )", 2)
    compare(base, formatted)
    for name, sql in [
        ("index", "CREATE TABLE demo(x TEXT DEFAULT 'two words'); CREATE INDEX extra ON demo(x)"),
        ("literal", "CREATE TABLE demo (x TEXT DEFAULT 'twowords')"),
    ]:
        changed = database(name, sql, 2)
        try:
            compare(base, changed)
        except SystemExit as error:
            if not str(error).startswith("Project layout/version mismatch"):
                raise
        else:
            raise AssertionError(f"accepted changed {name} at same version")
    compare(base, database("new", "CREATE TABLE demo (x INTEGER)", 3))
`;
  const run = spawnSync("python3", ["-c", script], { cwd: repositoryRoot, encoding: "utf8" });
  assert.equal(run.status, 0, run.stderr);
});
