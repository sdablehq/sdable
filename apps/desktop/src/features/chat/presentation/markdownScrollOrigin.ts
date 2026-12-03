type Origin = { top: number; left: number };
type Listener = { node: HTMLElement; update: (origin: Origin) => void; ancestors: HTMLElement[] };
type Layout = { add(listener: Listener): () => void };
const layouts = new WeakMap<HTMLElement, Layout>();

export function observeMarkdownScrollOrigin(node: HTMLElement, viewport: HTMLElement, update: (origin: Origin) => void): () => void {
  let layout = layouts.get(viewport);
  if (!layout) {
    const listeners = new Set<Listener>();
    const observed = new Map<HTMLElement, number>();
    let frame = 0;
    const publish = () => {
      frame = 0;
      const view = viewport.getBoundingClientRect();
      const top = viewport.scrollTop - view.top, left = viewport.scrollLeft - view.left;
      const values = [...listeners].map(listener => {
        const box = listener.node.getBoundingClientRect();
        return { listener, origin: { top: top + box.top, left: left + box.left } };
      });
      for (const { listener, origin } of values) listener.update(origin);
    };
    const schedule = () => { if (!frame) frame = requestAnimationFrame(publish); };
    const observer = new ResizeObserver(schedule);
    const retain = (element: HTMLElement) => {
      const count = observed.get(element) ?? 0;
      if (!count) observer.observe(element);
      observed.set(element, count + 1);
    };
    const release = (element: HTMLElement) => {
      const count = observed.get(element)! - 1;
      if (count) observed.set(element, count);
      else { observed.delete(element); observer.unobserve(element); }
    };
    let children = new Set<HTMLElement>();
    const readChildren = () => {
      const next = new Set([...viewport.children].filter((node): node is HTMLElement => node instanceof HTMLElement));
      for (const child of children) if (!next.has(child)) release(child);
      for (const child of next) if (!children.has(child)) retain(child);
      children = next;
      schedule();
    };
    const childObserver = new MutationObserver(readChildren);
    childObserver.observe(viewport, { childList: true });
    readChildren();
    viewport.addEventListener("scroll", schedule, { passive: true });
    layout = { add(listener) {
      listeners.add(listener);
      for (const ancestor of listener.ancestors) retain(ancestor);
      return () => {
        listeners.delete(listener);
        for (const ancestor of listener.ancestors) release(ancestor);
        if (!listeners.size) {
          cancelAnimationFrame(frame);
          observer.disconnect();
          childObserver.disconnect();
          viewport.removeEventListener("scroll", schedule);
          layouts.delete(viewport);
        }
      };
    } };
    layouts.set(viewport, layout);
  }
  const ancestors: HTMLElement[] = [];
  let ancestor: HTMLElement | null = node;
  while (ancestor) {
    ancestors.push(ancestor);
    if (ancestor === viewport) break;
    ancestor = ancestor.parentElement;
  }
  const box = node.getBoundingClientRect(), view = viewport.getBoundingClientRect();
  update({ top: viewport.scrollTop + box.top - view.top, left: viewport.scrollLeft + box.left - view.left });
  return layout.add({ node, update, ancestors });
}
