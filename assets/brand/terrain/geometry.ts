// A single height field for the two peaks, their apron and the distant grid.
const { round, ceil, floor, sin, cos, sqrt, min, max, PI } = Math;
export const R = (v: number) => round(v * 10) / 10;
export const eased = (t: number) => (t < 0 ? 0 : t > 1 ? 1 : t * t * (3 - 2 * t));
export function projectTerrain(opt: {
  pitch: number;
  yaw: number;
  zoom: number;
  height: number;
  heel: number;
  sharpness: number;
}) {
  const pitch = (opt.pitch * PI) / 180,
    yaw = (opt.yaw * PI) / 180;
  const zoom = opt.zoom / 100;
  const alt = (3.91 * opt.height) / 100,
    scale = 0.141 * zoom;
  const a = cos(yaw),
    b = sin(yaw),
    cp = cos(pitch),
    sp = sin(pitch);
  const W = 900,
    H = 424,
    Y = 280 + max(0, (zoom * alt) / 3.91 - 1) * 113,
    center = 427;
  const distance = 7300 / zoom;
  const q = (v: number) => 1 - v / distance;
  const transform = (e: number, n: number) => [e * b + n * a, e * a - n * b];
  const zbase = 60;
  const flow = opt.heel / 100;

  const sharp = max(0, min(1, opt.sharpness / 100));
  const detail = sharp ? 2 : 1;
  const apron = 70,
    colsG = (102 + apron * 2) * detail,
    rowsG = (114 + apron * 2) * detail;
  type Peak = [east: number, north: number, height: number];
  const peaks: [Peak, Peak] = [
    [0, 0, -1],
    [0, 0, -1],
  ];
  const field = new Float32Array(colsG * rowsG);
  for (let j = 0; j < rowsG; j++)
    for (let i = 0; i < colsG; i++) {
      const X = i / detail - apron,
        Y = j / detail - apron,
        e = (X - 46.5) * 28.57,
        n = (65 - Y) * 30.76;
      let x = 0.93969 * n + 0.34202 * e,
        v = 0.93969 * e - 0.34202 * n;
      const sq = (t: number) => t * t;
      const tail = 0.62 + 0.66 * flow;
      const bump = (a: number, b: number, w: number, h: number, k = 0, base = false) => {
        const r = sq((x - a - k * (v - b)) / w) + sq((v - b) / h);
        const bell = 1 / (1 + r * (1 + (0.08 * r) / tail));
        if (!sharp) return bell;
        if (base) return bell * (1 - 0.26 * sharp);
        const rounding = 0.025 + 0.32 * (1 - sharp) ** 3;
        const d = sqrt(r + rounding * rounding) - rounding;
        const horn = (1.045 + 0.096 * sharp) / (1 + (1.1 + 1.38 * sharp) * d + ((0.27 + 0.68 * sharp) * r) / tail);
        const mix = 1 - (1 - sharp) ** 2;
        return bell + (horn - bell) * mix;
      };
      x += 36 * sin(v / 155) + 29 * sin(x / 125 + v / 253) + 16 * sin(x / 87 - v / 88);
      v += 68 * sin(x / 205) + 22 * cos(x / 96 + v / 115);
      const right = 581;
      const z =
        297 * bump(right, 0, 450, 475, 0.11) +
        62 * bump(right - 100, 0, 1120 * tail, 1120 * tail, -0.09, true) +
        187 * bump(-566, 80, 364, 400, -0.23);
      const idx = x > 0 ? 1 : 0;
      if (z > peaks[idx][2]) peaks[idx] = [e, n, z];
      field[j * colsG + i] = z * eased((min(i, j, colsG - 1 - i, rowsG - 1 - j) / detail - 2) / 23);
    }
  // surface() bounds the four samples on each axis before interpolation.
  function spline(i: number, t: number) {
    const r = 1 - t;
    return (
      (r * r * r * field[i - 1]! +
        (4 + t * t * (3 * t - 6)) * field[i]! +
        (4 + r * r * (3 * r - 6)) * field[i + 1]! +
        t * t * t * field[i + 2]!) /
      6
    );
  }
  function surface(u: number, v: number) {
    u *= q(v);
    const x = detail * (46.5 + apron + (u * b + v * a) / 28.57),
      y = detail * (65 + apron - (u * a - v * b) / 30.76);
    if (x < 1 || x >= colsG - 2 || y < 1 || y >= rowsG - 2) return zbase;
    const i = floor(x),
      j = floor(y),
      r = x - i,
      s = y - j,
      idx = i + colsG * j,
      t = 1 - s;
    const dz =
      (t * t * t * spline(idx - colsG, r) +
        (4 + s * s * (3 * s - 6)) * spline(idx, r) +
        (4 + t * t * (3 * t - 6)) * spline(idx + colsG, r) +
        s * s * s * spline(idx + 2 * colsG, r)) /
      6;
    return zbase + dz;
  }
  const px = (u: number) => center + u * scale,
    py = (v: number, z: number) => Y + ((sp * v - (z - zbase) * cp * alt) * scale) / q(v);
  const sx = 6,
    sy = 7,
    halfX = ceil((W - center) / scale / sx) + 3,
    halfY = 475;
  const nx = 2 * halfX + 1,
    ny = 2 * halfY + 1;
  // Record the frontmost silhouette per sample to hide lines behind a ridge.
  const horizon = new Float32Array(nx * ny),
    rim = [];
  for (let i = 0; i < nx; i++) {
    const u = (i - halfX) * sx;
    let last = 1e4,
      crest = null,
      steep = 0,
      previous: [number, number, number, number] | null = null;
    for (let j = 0; j < ny; j++) {
      const v = (halfY - j) * sy,
        z = surface(u, v),
        y = py(v, z);
      if (y < last) last = y;
      else if (y - last > steep && z > zbase + 0.05) {
        steep = y - last;
        crest = previous;
      }
      horizon[j * nx + i] = last;
      if (y === last) previous = [px(u), y, v, z];
    }
    rim.push(steep > 1.15 && crest && crest[3] > zbase + 4 ? crest : null);
  }
  return {
    yaw,
    sp,
    zoom,
    scale,
    W,
    H,
    Y,
    center,
    distance,
    q,
    transform,
    zbase,
    peaks,
    surface,
    px,
    py,
    rim,
    sx,
    sy,
    halfX,
    halfY,
    nx,
    ny,
    horizon,
  };
}
