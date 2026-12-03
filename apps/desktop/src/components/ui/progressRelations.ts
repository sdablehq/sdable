export interface ProgressRelationNode {
  id: string;
  dependsOn?: readonly string[];
  relations?: "known" | "unknown";
  status: string;
}

export function progressRelations(nodes: readonly ProgressRelationNode[]) {
  const byId = new Map<string, ProgressRelationNode>();
  const duplicates = new Set<string>();
  const errors: string[] = [];
  for (const node of nodes) {
    if (byId.has(node.id)) duplicates.add(node.id);
    else byId.set(node.id, node);
  }
  for (const id of duplicates) errors.push(`Duplicate step identity: ${id}`);
  const candidates = nodes.flatMap(node => (node.dependsOn ?? []).flatMap(from => {
    if (!byId.has(from)) {
      errors.push(`Unknown dependency: ${node.id} → ${from}`);
      return [];
    }
    return duplicates.has(from) || duplicates.has(node.id) ? [] : [{ from, to: node.id }];
  }));
  function reaches(from: string, target: string, links = candidates, seen = new Set<string>()): boolean {
    if (from === target) return true;
    if (seen.has(from)) return false;
    seen.add(from);
    return links.some(edge => edge.from === from && reaches(edge.to, target, links, seen));
  }
  const edges = candidates.filter(edge => {
    if (!reaches(edge.to, edge.from)) return true;
    errors.push(`Dependency cycle: ${edge.from} → ${edge.to}`);
    return false;
  });
  const levels = new Map<string, number>();
  const blocked = new Set<string>();
  function level(id: string): number {
    const existing = levels.get(id);
    if (existing != null) return existing;
    const incoming = edges.filter(edge => edge.to === id);
    const result = incoming.length ? Math.max(...incoming.map(edge => level(edge.from))) + 1 : 0;
    levels.set(id, result);
    return result;
  }
  for (const node of nodes) {
    level(node.id);
    if (node.status === "failed") blocked.add(node.id);
    if (node.status === "pending" && edges.filter(edge => edge.to === node.id).some(edge => {
      const id = edge.from;
      const dependency = byId.get(id);
      return dependency != null && !["success", "completed", "skipped", "not-applicable"].includes(dependency.status);
    })) blocked.add(node.id);
  }
  const precedes = (from: string, to: string) => from !== to && byId.has(from) && byId.has(to)
    && !duplicates.has(from) && !duplicates.has(to) && reaches(from, to, edges);
  const prerequisiteKnowledge = new Map<string, boolean>();
  function prerequisitesKnown(id: string, visiting = new Set<string>()): boolean {
    const cached = prerequisiteKnowledge.get(id);
    if (cached != null) return cached;
    const node = byId.get(id);
    if (!node || duplicates.has(id) || node.relations !== "known" || visiting.has(id)) return false;
    visiting.add(id);
    const complete = (node.dependsOn ?? []).every(dependency => prerequisitesKnown(dependency, visiting));
    visiting.delete(id);
    prerequisiteKnowledge.set(id, complete);
    return complete;
  }
  const independent = (a: string, b: string) => a !== b && prerequisitesKnown(a) && prerequisitesKnown(b)
    && !precedes(a, b) && !precedes(b, a);
  const known = nodes.every(node => node.relations === "known") && errors.length === 0;
  const parallel = known && nodes.some((node, index) => nodes.slice(index + 1).some(other => independent(node.id, other.id)));
  return { edges, levels, blocked, errors: [...new Set(errors)], known, parallel, precedes, prerequisitesKnown, independent };
}
