import { describe, expect, it } from "vitest";
import { groupParallelProgress } from "./groupProgressNodes";
import { flattenProgress, type ProgressNode } from "./progressNodes";
import { progressRelations } from "./progressRelations";

const node = (id: string, dependsOn: string[], status: ProgressNode["status"] = "pending"): ProgressNode => ({
  id, title: id, dependsOn, relations: "known", status, statusLabel: status,
});

describe("original progress relations", () => {
  it("keeps partial joins, an active sibling and blocked successors without adding a group barrier", () => {
    const original = [node("prepare", [], "success"), node("A", ["prepare"], "failed"), node("B", ["prepare"], "running"),
      node("C", ["A"]), node("D", ["B", "C"])];
    const before = structuredClone(original);
    const items = groupParallelProgress(original, "execution", "Branch group");
    const group = items[1]!;
    expect(items.map(item => item.title)).toEqual(["prepare", "Branch group", "D"]);
    expect(group.children).toEqual(original.slice(1, 4));
    expect(group.status).toBe("running");
    const facts = flattenProgress(items).filter(item => !item.displayGroup);
    expect(new Set(facts.map(item => item.id))).toEqual(new Set(original.map(item => item.id)));
    const relations = progressRelations(facts);
    expect(relations.edges).toEqual([
      { from: "prepare", to: "A" }, { from: "prepare", to: "B" }, { from: "A", to: "C" },
      { from: "B", to: "D" }, { from: "C", to: "D" },
    ]);
    expect(relations.precedes("B", "C")).toBe(false);
    expect([...relations.blocked]).toEqual(["A", "C", "D"]);
    const changed = groupParallelProgress([original[0]!, original[2]!, { ...original[1]!, status: "success" }, original[3]!, original[4]!], "execution", "Branch group");
    expect(changed[1]!.id).toBe(group.id);
    expect(original).toEqual(before);
  });

  it("preserves unknown history and invalid records while retaining unrelated valid edges", () => {
    const unknown: ProgressNode[] = [{ id: "old-a", title: "Old A", status: "success", statusLabel: "Completed" },
      { id: "old-b", title: "Old B", status: "running", statusLabel: "Running" }];
    expect(groupParallelProgress(unknown, "old", "Group")).toEqual(unknown);
    const malformed = [node("a", ["b"]), node("b", ["a"]), node("lost", ["missing"]),
      node("duplicate", []), node("duplicate", []), node("valid", []), node("next", ["valid"])];
    const graph = progressRelations(malformed);
    expect(graph.errors.some(error => error.includes("cycle"))).toBe(true);
    expect(graph.errors.some(error => error.includes("missing"))).toBe(true);
    expect(graph.errors.some(error => error.includes("duplicate"))).toBe(true);
    expect(graph.edges).toEqual([{ from: "valid", to: "next" }]);
    expect(graph.precedes("a", "b")).toBe(false);
    expect(graph.precedes("duplicate", "duplicate")).toBe(false);
    expect(groupParallelProgress(malformed, "invalid", "Group")).toEqual(malformed);
  });

  it("retains proven local relationships beside unknown and damaged prerequisite chains", () => {
    const unknown: ProgressNode = { id: "U", title: "U", status: "pending", statusLabel: "Pending" };
    for (const uncertain of [unknown, node("U", ["missing"]), node("U", ["D"])]) {
      const original = [uncertain, node("D", ["U"]), node("A", [], "running"), node("B", []), node("after", ["A", "B"])];
      const before = structuredClone(original);
      const graph = progressRelations(original);
      expect(graph.independent("A", "D")).toBe(false);
      expect(graph.independent("A", "B")).toBe(true);
      expect(graph.edges).toContainEqual({ from: "A", to: "after" });
      expect(graph.edges).toContainEqual({ from: "B", to: "after" });
      if (!uncertain.dependsOn?.includes("D")) expect(graph.edges).toContainEqual({ from: "U", to: "D" });
      const grouped = groupParallelProgress(original, "execution", "Known independent work");
      expect(grouped.filter(item => item.displayGroup).map(item => item.children?.map(child => child.id))).toEqual([["A", "B"]]);
      expect(original).toEqual(before);
    }
  });
});
