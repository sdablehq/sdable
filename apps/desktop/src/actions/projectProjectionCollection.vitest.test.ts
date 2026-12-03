import { expect, test } from "vitest";
import { createProjectScopes } from "../state/project/projectScopes";

test("project scopes retain an active reader and release inactive scope state without invoking a read", () => {
  const scopes = createProjectScopes();
  const original = scopes.scope("A");
  const release = original.holdRequest();
  for (let index = 0; index < 12; index++) scopes.scope(`background-${index}`);
  expect(scopes.scope("A")).toBe(original);
  release();
  for (let index = 0; index < 12; index++) scopes.scope(`later-${index}`);
  expect(scopes.scope("A")).not.toBe(original);
});
