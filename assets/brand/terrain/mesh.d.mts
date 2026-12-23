import type { projectTerrain } from "./geometry.ts";

export type DrawingOptions = Parameters<typeof projectTerrain>[0] & {
  teal: string;
  seed: number;
  fleck: number;
  sketch: number;
  groundPen: number;
  spacing: number;
  pressure: number;
  banner: boolean;
};

export function drawTerrain(options: DrawingOptions): string;
