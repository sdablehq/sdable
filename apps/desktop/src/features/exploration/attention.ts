import type { Space } from "./data";

const age = (stamp: number, now: number) => Math.max(0, now - stamp) / 86_400_000;
export function attention(space: Space, now: number) {
  const user = 64 * Math.pow(0.5, age(space.lastHuman, now) / 5);
  const note = space.lastNote === null ? 0 : 24 * Math.pow(0.5, age(space.lastNote, now) / 4);
  return Math.max(
    space.needsInput || space.waiting ? 100 : space.pinned ? 78 : 0,
    Math.min(96, Math.round(user + note + (space.running ? 22 : 0))),
  );
}
export function partition(spaces: Space[], threshold: number, now: number) {
  const visible = spaces
    .filter((space) => !space.archived)
    .map((space) => ({ space, weight: attention(space, now) }))
    .sort((a, b) => b.weight - a.weight || b.space.created - a.space.created || a.space.id.localeCompare(b.space.id));
  const onBoard = visible.filter(({ space, weight }) => space.needsInput || space.waiting || space.pinned || weight >= threshold);
  const selected = new Set(onBoard.map((x) => x.space.id));
  return { onBoard, others: visible.filter((x) => !selected.has(x.space.id)).map((x) => x.space) };
}

type Circle = { space: Space; weight: number; x: number; y: number; radius: number };
export function arrange(items: ReturnType<typeof partition>["onBoard"], width: number, height: number) {
  const span = Math.max(160, width);
  const target = Math.min(1.18, Math.sqrt((span * height) / (Math.max(5, items.length) * 79000)));
  let result = pack(items, span, height, target);
  if (items.length < 32) {
    for (let attempt = 1; attempt <= 6 && result.height > height && target * (1 - attempt * 0.09) > 0.42; attempt++) {
      result = pack(items, span, height, target * (1 - attempt * 0.09));
    }
  }
  return result;
}

function pack(items: ReturnType<typeof partition>["onBoard"], span: number, height: number, scale: number) {
  const circles: Circle[] = [];
  const gap = span < 460 ? 9 : items.length <= 6 ? 28 : 16;
  let bottom = 0;
  for (const [index, item] of items.entries()) {
    const radius = Math.min((span - 24) / 2, Math.round(Math.max(55 + item.weight * 0.12, (55 + item.weight * 0.67) * scale)));
    let best = { x: span / 2, y: bottom + gap + radius };
    let minimum = Number.POSITIVE_INFINITY;
    const consider = (x: number, y: number) => {
      if (x < radius + 6 || x > span - radius - 6 || y < radius + 8) return;
      const cost = Math.hypot((x - span / 2) * 0.74, y - height * 0.43) + Math.max(0, y + radius - height + 8) * 2;
      if (cost >= minimum || circles.some((c) => Math.hypot(c.x - x, c.y - y) + 0.01 < c.radius + radius + gap)) return;
      minimum = cost;
      best = { x, y };
    };
    if (index === 0) consider(span / 2, Math.max(height * 0.44, radius + 8));
    for (const circle of circles.slice(-64)) {
      const distance = radius + circle.radius + gap;
      for (let step = 0; step < 32; step++) {
        const angle = (step / 16 + index * 0.73) * Math.PI;
        consider(circle.x + Math.cos(angle) * distance, circle.y + Math.sin(angle) * distance);
      }
    }
    circles.push({ ...item, ...best, radius });
    bottom = Math.max(bottom, best.y + radius);
  }
  if (!circles.length) return { circles, height };
  const top = circles.reduce((y, c) => Math.min(y, c.y - c.radius), bottom);
  const extent = Math.max(height, Math.ceil(bottom - top + 24));
  const dy = (extent - bottom - top) / 2;
  for (const c of circles) c.y += dy;
  return { circles, height: extent };
}
