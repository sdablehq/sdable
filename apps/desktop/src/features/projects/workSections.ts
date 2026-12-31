import type { ConceptKind } from "../../components/ui/Concept";

export const workSections = ["ship", "space", "try"] as const;

export const sectionConcept = {
  home: "home",
  ship: "delivery",
  space: "space",
  try: "artifact",
} as const satisfies Record<"home" | (typeof workSections)[number], ConceptKind>;
