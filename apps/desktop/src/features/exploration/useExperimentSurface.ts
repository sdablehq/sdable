import { useState } from "react";
import { available as canRead, type Experiment, type PreviewContent } from "./data";
import { versionName } from "./ArtifactPreview";

export function contents(experiment: Experiment, reading: boolean): PreviewContent[] {
  const saved = [...experiment.versions].reverse();
  return !reading && experiment.workspace ? [experiment.workspace, ...saved] : saved;
}
function preferred(experiment: Experiment) {
  if (experiment.workspace) return experiment.workspace;
  const rows = [...experiment.versions].reverse();
  return rows.find((item) => item.available && item.final) ?? rows.find((item) => item.available);
}
type Selection = { visible: string[]; mounted: string[]; focus?: string | undefined };

export function useExperimentSurface(
  home: Experiment,
  experiments: Experiment[],
  initial: string | undefined,
  reading: boolean,
  zh: boolean,
) {
  const entries = experiments.flatMap((experiment) =>
    contents(experiment, reading).map((version) => ({ experiment, version })),
  );
  const byId = new Map(entries.map((item) => [item.version.id, item]));
  const [state, setState] = useState<Selection>(() => {
    const focus = initial ?? preferred(home)?.id;
    return { visible: focus ? [focus] : [], mounted: [], focus };
  });
  const available = (id: string) => {
    const entry = byId.get(id);
    return !!entry && canRead(entry.version);
  };
  const visible = state.visible.filter(available);
  const original = state.focus ? byId.get(state.focus) : undefined;
  if (!visible.length && !reading) {
    const replacement = preferred(original?.experiment ?? home);
    if (replacement) visible.push(replacement.id);
  }
  const focus = state.focus && visible.includes(state.focus) ? state.focus : visible[0];
  const active = focus ? byId.get(focus) : undefined;
  const mounted = [...new Set([...state.mounted.filter(available), ...visible])];
  // Order visually with CSS. Reordering mounted iframe nodes reloads them.
  const items = mounted.map((id) => {
    const { experiment, version } = byId.get(id)!;
    const order = visible.indexOf(version.id);
    return {
      id: version.id,
      version,
      experiment,
      order,
      label: experiment.title + " · " + versionName(version, zh),
      parked: order < 0,
    };
  });
  const activate = (id: string) => {
    if (visible.includes(id)) setState({ visible, mounted, focus: id });
  };
  const remove = (id: string) => {
    if (visible.length <= 1 || !visible.includes(id)) return;
    const remaining = visible.filter((value) => value !== id);
    const next = remaining[Math.min(visible.indexOf(id), remaining.length - 1)];
    setState({ visible: remaining, mounted: mounted.filter((key) => key !== id), focus: id === focus ? next : focus });
  };
  const add = (id: string) => {
    if (!available(id)) return;
    if (visible.includes(id)) return activate(id);
    setState({ visible: [...visible, id], focus: id, mounted });
  };
  // Switching versions keeps the slot. Opening another item adds a sibling.
  const replace = (id: string, from = focus) => {
    if (visible.includes(id)) return activate(id);
    setState({
      visible:
        from && visible.includes(from) ? visible.map((value) => (value === from ? id : value)) : [...visible, id],
      focus: id,
      mounted,
    });
  };
  const visit = (version: PreviewContent, from = focus) => {
    if (!available(version.id)) return;
    if (from && byId.get(from)?.experiment.id !== byId.get(version.id)?.experiment.id) add(version.id);
    else replace(version.id, from);
  };
  return {
    items,
    visible,
    activate,
    remove,
    add,
    replace,
    visit,
    current: active?.version,
    experiment: active?.experiment ?? original?.experiment ?? home,
    all: entries.map((item) => item.version),
  };
}
