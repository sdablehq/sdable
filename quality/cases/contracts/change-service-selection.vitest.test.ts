import assert from "node:assert/strict";
import { test } from "vitest";
import { emptyChangeCreationDraft, updateChangeCreationDraft } from "../../../apps/desktop/src/features/projects/changeCreationDraft.ts";

test("Change creation draft updates fields without mutating prior state", () => {
  const filled = updateChangeCreationDraft(emptyChangeCreationDraft(), {
    title: "create a governed change",
    description: "preserve the complete local form",
    destinationRef: "main",
    specKeys: ["change-definition"],
    principleKeys: ["p1"],
    contextChangeIds: ["change-1"],
    selectedServiceIds: ["service-1"],
  });
  const hidden = updateChangeCreationDraft(filled, {});
  assert.deepEqual(hidden, filled);
  const editedDraft = updateChangeCreationDraft(filled, { title: "existing Draft edit" });
  assert.equal(filled.title, "create a governed change");
  assert.equal(editedDraft.title, "existing Draft edit");
  assert.deepEqual(editedDraft.selectedServiceIds, ["service-1"]);
  assert.deepEqual(emptyChangeCreationDraft().selectedServiceIds, []);

});
