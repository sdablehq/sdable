import { drawTerrain, type DrawingOptions } from "./mesh.mjs";
import { lockupArtwork, renderLockup, renderMark } from "../lockup.ts";

// The camera and pen seed are shared by every surface. Smaller surfaces may
// need a different pen weight to keep the fine lines legible at 1x.
const mountain: DrawingOptions = {
  pitch: 21,
  yaw: 33,
  zoom: 107,
  height: 106,
  heel: 17,
  sharpness: 66,
  teal: "#45e2d1",
  seed: 43,
  fleck: 14,
  sketch: 100,
  groundPen: 94,
  spacing: 220,
  pressure: 68,
  banner: true,
};

// D3 crops the README drawing without re-sampling or re-seeding the mesh.
// Scale is CSS pixels per drawing unit (0.35 = 1.9x the full 1380-wide view).
const workspace = { centerX: 400.2, centerY: 133.2, scale: 0.35, opacity: 0.408 };
const projects = { pressure: 92, sketch: 70, groundPen: 67, spacing: 262, fleck: 19 };
const guide = { banner: false, pressure: 83, sketch: 94, groundPen: 84 };

function frame(width: number, height: number, box: number[], drawing: string, label = "Twin peaks") {
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="${box.join(" ")}" role="img" aria-label="${label}">
<title>${label}</title>
${drawing}
</svg>\n`;
}

function ink(overrides: Partial<DrawingOptions>, weight: number) {
  const lines: string = drawTerrain({ ...mountain, ...overrides });
  return lines.replace(/stroke-width="([.\d]+)"/g, (_, w) => `stroke-width="${(Number(w) * weight).toFixed(2)}"`);
}

function closeUp(drawing: string) {
  const { centerX, centerY, scale, opacity } = workspace;
  const width = 248 / scale,
    height = 60 / scale;
  return frame(
    248,
    60,
    [centerX - width / 2, centerY - height / 2, width, height],
    `<g opacity="${opacity}">${drawing}</g>`,
  );
}

export function renderBrand() {
  const drawing: string = drawTerrain(mountain);
  const logo = `<g transform="translate(-454 42) scale(1.39) translate(59 85)">${lockupArtwork()}</g>`;
  const paper = '<rect x="-480" width="1380" height="424" fill="#030303"/>';
  return {
    readme: frame(1380, 424, [-480, 0, 1380, 424], paper + drawing + logo, "Sdable"),
    mark: renderMark(),
    lockup: renderLockup(false),
    lockupWhite: renderLockup(true),
    projects: frame(420, 112, [-480, 12, 1380, 368], ink(projects, 1.85)),
    guide: frame(292, 280, [212, 0, 442.17, 424], ink(guide, 1.18)),
    workspace: closeUp(drawing),
  };
}
