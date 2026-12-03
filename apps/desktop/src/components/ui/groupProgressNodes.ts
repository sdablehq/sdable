import { flattenProgress, type ProgressNode } from "./progressNodes";
import { progressRelations } from "./progressRelations";

export function groupParallelProgress(nodes: readonly ProgressNode[], identity: string, title: string): ProgressNode[] {
  const graph = progressRelations(flattenProgress(nodes));
  const known = nodes.filter(node => graph.prerequisitesKnown(node.id));
  const groups: ProgressNode[][] = [];
  const assigned = new Set<string>();
  for (const node of known) {
    if (assigned.has(node.id)) continue;
    const members = [node];
    assigned.add(node.id);
    for (let index = 0; index < members.length; index++) {
      const member = members[index]!;
      for (const candidate of known) {
        if (assigned.has(candidate.id) || !graph.independent(member.id, candidate.id)) continue;
        assigned.add(candidate.id);
        members.push(candidate);
      }
    }
    if (members.length > 1) groups.push(nodes.filter(item => members.includes(item)));
  }
  const emitted = new Set<ProgressNode[]>();
  return nodes.flatMap(node => {
    const members = groups.find(group => group.includes(node));
    if (!members) return [node];
    if (emitted.has(members)) return [];
    emitted.add(members);
    const ids = new Set(members.map(member => member.id));
    const incoming = [...new Set(members.flatMap(member => (member.dependsOn ?? []).filter(id => !ids.has(id))))].sort();
    const id = `group:${identity}:after:${JSON.stringify(incoming)}`;
    const status = members.some(member => member.status === "running") ? "running"
      : members.some(member => member.status === "failed") ? "failed"
      : members.every(member => ["success", "skipped", "not-applicable"].includes(member.status)) ? "success" : "pending";
    return [{ id, title, status, statusLabel: title, displayGroup: true, relations: "known", children: members } satisfies ProgressNode];
  });
}
