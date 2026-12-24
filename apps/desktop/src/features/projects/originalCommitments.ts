import type { DeliveryDefinition, Original } from "../../types/change";

const defaultOutcomes = [
  "在本次交付范围内，结果与关联的定稿一致。",
  "Match the linked original within the scope of this delivery.",
] as const;

export function attachOriginal(value: DeliveryDefinition | undefined, item: Original, zh: boolean): DeliveryDefinition {
  const base = value ?? { plan: "", materials: [], requirements: [] };
  if (base.materials.some((m) => m.version === item.version)) return base;
  return {
    ...base,
    materials: [...base.materials, item],
    requirements: [
      ...base.requirements,
      {
        key: "original-" + crypto.randomUUID(),
        content: zh ? defaultOutcomes[0] : defaultOutcomes[1],
        versions: [item.version],
        scenarios: [],
      },
    ],
  };
}

export function detachOriginal(value: DeliveryDefinition, version: string): DeliveryDefinition | undefined {
  const materials = value.materials.filter((m) => m.version !== version);
  // Only discard the untouched suggestion created for this single version.
  const requirements = value.requirements
    .filter(
      (r) =>
        !(
          r.key.startsWith("original-") &&
          defaultOutcomes.some((text) => text === r.content) &&
          !r.scenarios.length &&
          r.versions.length === 1 &&
          r.versions[0] === version
        ),
    )
    .map((r) => ({ ...r, versions: r.versions.filter((v) => v !== version) }));
  return materials.length || requirements.length || value.revision || value.plan
    ? { ...value, materials, requirements }
    : undefined;
}
