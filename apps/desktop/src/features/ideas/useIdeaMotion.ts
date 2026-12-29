import { useLayoutEffect, useRef } from "react";
import type { Point, Topic } from "./data";

type Position = { x: number; y: number };
type Snapshot = {
  points: Point[];
  topics: Topic[];
  positions: Map<string, Position>;
  folds: Record<string, boolean>;
  mode: string;
};

const ease = "cubic-bezier(.2,.8,.25,1)";

function lightPoint(row: HTMLElement, delay: number, fresh: boolean) {
  const lit = { color: "var(--color-warning)", filter: "drop-shadow(0 0 3px currentColor)" };
  row.querySelector("svg")?.animate(
    [
      { opacity: delay ? 0.6 : 0, transform: "scale(.8)" },
      { ...lit, opacity: 1, transform: "scale(1.16)", offset: 0.22 },
      { ...lit, transform: "scale(1)", offset: 0.45 },
      { filter: "none", transform: "scale(1)" },
    ],
    { id: "idea-light", duration: 940, delay, fill: "backwards" },
  );
  if (!fresh) return;
  row.querySelector("span")?.animate(
    [
      { opacity: 0, transform: "translateY(3px)" },
      { opacity: 1, transform: "none" },
    ],
    { id: "idea-text", duration: 320, delay: 65, fill: "backwards", easing: ease },
  );
}

function revealTopic(row: HTMLElement) {
  const strokes = (top: number, middle: number, bottom: number) =>
    `polygon(0 0, 100% 0, 100% 28%, ${top}% 28%, ${top}% 43%, ${middle}% 43%, ${middle}% 62%, ${bottom}% 62%, ${bottom}% 100%, 0 100%)`;
  const star = strokes(55, 55, 55);
  row
    .querySelector(".idea-topic-icon svg:first-child")
    ?.animate(
      [
        { opacity: 0, transform: "scale(.8)" },
        { opacity: 1, transform: "scale(1.12)", filter: "drop-shadow(0 0 2px currentColor)", offset: 0.4 },
        { opacity: 1, transform: "scale(1)", offset: 0.68 },
        { opacity: 0 },
      ],
      { id: "idea-star", duration: 340, delay: 85 },
    );
  row
    .querySelector(".idea-topic-icon svg:last-child")
    ?.animate(
      [
        { clipPath: star, opacity: 0 },
        { clipPath: star, opacity: 1, offset: 0.2 },
        { clipPath: strokes(100, 55, 55) },
        { clipPath: strokes(100, 100, 55) },
        { clipPath: strokes(100, 100, 100) },
      ],
      { id: "idea-strokes", duration: 440, delay: 300, fill: "backwards" },
    );
  row.animate([{ opacity: 0 }, { opacity: 1 }], {
    id: "idea-title",
    duration: 320,
    delay: 85,
    fill: "backwards",
    easing: ease,
  });
}

function move(row: HTMLElement, from: Position, to: Position) {
  const x = from.x - to.x;
  const y = from.y - to.y;
  const raised = x ? { zIndex: "1", backgroundColor: "var(--color-surface)" } : {};
  row.animate(
    [
      { ...raised, transform: `translate(${x}px, ${y}px)` },
      { ...raised, transform: "none" },
    ],
    { id: "idea-move", duration: x ? 380 : 290, easing: ease },
  );
}

export function useIdeaMotion(
  points: Point[],
  topics: Topic[],
  query: string,
  folds: Record<string, boolean>,
  mode: string,
) {
  const tree = useRef<HTMLUListElement>(null);
  const previous = useRef<Snapshot | null>(null);
  useLayoutEffect(() => {
    const root = tree.current;
    const before = previous.current;
    if (query || document.hidden || root?.closest("[hidden]")) {
      if (before) {
        for (const animation of root?.getAnimations({ subtree: true }) ?? []) {
          if (animation.id.startsWith("idea-")) animation.cancel();
        }
      }
      previous.current = null;
      return;
    }
    if (before?.points === points && before.topics === topics && before.folds === folds && before.mode === mode) return;
    const setting = document.documentElement.dataset.reducedMotion;
    const reduced = setting ? setting === "true" : window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const animate =
      before && before.folds === folds && before.mode === mode && !reduced && root?.getClientRects().length;
    const knownPoints = new Set(before?.points.map((p) => p.id));
    const knownTopics = new Set(before?.topics.map((t) => t.id));
    const positions = new Map<string, Position>();
    const rows = root?.querySelectorAll<HTMLElement>(".idea-leaf, .idea-branch") ?? [];
    const changes = [];
    const arrivals: HTMLElement[] = [];
    for (const row of rows) {
      const { point, group, topic } = row.dataset;
      const key = JSON.stringify(point ? [point, group] : [topic]);
      const to = { x: row.offsetLeft, y: row.offsetTop };
      positions.set(key, to);
      if (!animate) continue;
      const from = before.positions.get(key) ?? (group && before.positions.get(JSON.stringify([point, null])));
      if (from) {
        if (from.x !== to.x || from.y !== to.y) changes.push(() => move(row, from, to));
      }
      if (
        point &&
        row.dataset.child !== "true" &&
        (!knownPoints.has(point) || row.dataset.members?.split(" ").some((id) => !knownPoints.has(id)))
      )
        arrivals.push(row);
      else if (topic && !knownTopics.has(topic)) changes.push(() => revealTopic(row));
    }
    previous.current = { positions, folds, points, topics, mode };
    for (const play of changes) play();
    // DOM order follows the tree. Only the bulbs wait, never the labels or actions.
    const interval = Math.min(180, 1800 / Math.max(1, arrivals.length - 1));
    arrivals.forEach((row, index) => lightPoint(row, index * interval, !knownPoints.has(row.dataset.point!)));
  });
  return tree;
}
