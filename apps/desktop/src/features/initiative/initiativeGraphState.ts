import type { InitiativeChangeMaterial } from "../../types/session";

export type GraphMember = { changeId: string; dependsOn: string[] };

export function graphMembers(members: InitiativeChangeMaterial[]): GraphMember[] {
  return members.map(({ changeId, dependsOn }) => ({ changeId, dependsOn: [...dependsOn].sort() }))
    .sort((left, right) => left.changeId.localeCompare(right.changeId));
}

export function removeMember(members: InitiativeChangeMaterial[], id: string) {
  return members.filter(member => member.changeId !== id).map(member => ({
    ...member, dependsOn: member.dependsOn.filter(previous => previous !== id),
  }));
}

export function graphChanges(before: InitiativeChangeMaterial[], after: InitiativeChangeMaterial[]) {
  const old = new Map(before.map(member => [member.changeId, member]));
  const next = new Map(after.map(member => [member.changeId, member]));
  return [...new Set([...old.keys(), ...next.keys()])].flatMap(id => {
    const previous = old.get(id);
    const current = next.get(id);
    if (previous && current && JSON.stringify([...previous.dependsOn].sort()) === JSON.stringify([...current.dependsOn].sort())) return [];
    return [{ id, previous, current }];
  });
}
