import type { ActionStep } from "../../types/action";

export function executionHierarchy(steps: ActionStep[]) {
  const byKey = new Map(steps.map(step => [step.key, step]));
  const errors: string[] = [];
  if (byKey.size !== steps.length) errors.push("Duplicate step identity");
  for (const step of steps) {
    const seen = new Set([step.key]);
    let parent = step.parentKey;
    while (parent != null) {
      if (seen.has(parent)) { errors.push(`Containment cycle: ${step.key}`); break; }
      seen.add(parent);
      const ancestor = byKey.get(parent);
      if (!ancestor) { errors.push(`Unknown parent: ${parent}`); break; }
      parent = ancestor.parentKey;
    }
  }
  const children = new Map<string, ActionStep[]>();
  if (!errors.length) for (const step of steps) {
    if (step.parentKey != null) children.set(step.parentKey, [...(children.get(step.parentKey) ?? []), step]);
  }
  const roots = errors.length ? steps : steps.filter(step => step.parentKey == null);
  function descendants(key: string): ActionStep[] {
    return (children.get(key) ?? []).flatMap(child => [child, ...descendants(child.key)]);
  }
  return { roots, children, descendants, errors };
}
