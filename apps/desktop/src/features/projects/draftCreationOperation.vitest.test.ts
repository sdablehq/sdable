import { expect, test, vi } from "vitest";
import { forgetDraftCreation, resumeDraftCreation, retainDraftCreation, retryDraftServiceSave } from "./draftCreationOperation";

test("重开按原操作续做，不重复创建", () => {
  const start = vi.fn();
  const serviceSave = vi.fn(async () => {});
  retainDraftCreation("project", "command", { source: "cancelled", start, serviceSave });
  resumeDraftCreation("project", "command");
  expect(start).toHaveBeenCalledTimes(1);
  void retryDraftServiceSave("project", "command");
  expect(serviceSave).toHaveBeenCalledTimes(1);
  forgetDraftCreation("project", "command");
  resumeDraftCreation("project", "command");
  expect(start).toHaveBeenCalledTimes(1);
  expect(retryDraftServiceSave("project", "command")).toBeUndefined();
});
