import assert from "node:assert/strict";
import { test } from "vitest";
import {
  assertNoNewComments,
  baselineFromComments,
  commentLinesRemoved,
  groupComments,
  newComments,
  scanSourceComments,
} from "../../comment-policy.ts";

test("TypeScript scanning ignores comment markers in literals and regexes", () => {
  const source = [
    'const url = "https://example.test/a//b";',
    "const template = `/* not a comment */`;",
    "const pattern = /\\/\\//u;",
    "const value = 1; // real comment",
  ].join("\n");
  assert.deepEqual(scanSourceComments("sample.ts", source).map(comment => comment.text), ["real comment"]);
});

test("Rust scanning handles raw strings, characters and nested block comments", () => {
  const source = [
    'const VALUE: &str = r##"not // a comment"##;',
    "let slash = '/';",
    "/* outer /* nested */ complete */",
    "// actual",
  ].join("\n");
  assert.deepEqual(scanSourceComments("sample.rs", source).map(comment => comment.text), ["outer /* nested */ complete", "actual"]);
});

test("Python and SQL scanning ignore markers inside strings", () => {
  const python = ['text = """# not a comment"""', "# actual"].join("\n");
  const sql = ["SELECT '-- not a comment';", "-- actual"].join("\n");
  assert.deepEqual(scanSourceComments("sample.py", python).map(comment => comment.text), ["actual"]);
  assert.deepEqual(scanSourceComments("sample.sql", sql).map(comment => comment.text), ["actual"]);
});

test("CSS scanning does not treat colors or URL protocols as comments", () => {
  const css = [".card {", "  color: #fff;", "  background: url(http://example.test/a);", "}"].join("\n");
  assert.deepEqual(scanSourceComments("sample.css", css), []);
  assert.deepEqual(scanSourceComments("sample.scss", `${css}\n// actual`).map(comment => comment.text), ["actual"]);
});

test("adjacent comment-only lines form one reviewable comment", () => {
  const source = ["// first", "// second", "const value = 1;", "const other = 2; // trailing"].join("\n");
  const comments = groupComments(scanSourceComments("sample.ts", source), source);
  assert.deepEqual(comments.map(comment => comment.text), ["first\nsecond", "trailing"]);
});

test("comment ratchet rejects additions and permits removals", () => {
  const before = scanSourceComments("sample.ts", "const value = 1; // retained");
  const baseline = baselineFromComments(before);
  assert.equal(newComments(before, baseline).length, 0);
  assert.throws(() => assertNoNewComments(scanSourceComments("sample.ts", "// new"), baseline), /New code comments/u);
  assert.equal(newComments([], baseline).length, 0);
});

test("comment-only line count is the deletion estimate", () => {
  const source = ["// first", "// second", "const value = 1;", "value += 1; // inline"].join("\n");
  const comments = scanSourceComments("sample.ts", source);
  assert.equal(commentLinesRemoved(source, comments), 2);
});
