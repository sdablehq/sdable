import { R, projectTerrain } from "./geometry.ts";
import { createPen } from "./pen.mjs";
const { ceil, floor, sin, cos, min, max, abs, PI } = Math;
export function drawTerrain(opt) {
  const {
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
  } = projectTerrain(opt);
  const svg = [];
  const { stroke, pave, draw, reduce } = createPen(svg, opt);
  const fading = (opt.soft ?? 68) / 100;
  const rough = (opt.sketch ?? 100) / 100;
  const turquoise = opt.teal;
  const emphasis = (opt.emphasis ?? 82) / 100;
  function visible(u, v, z) {
    const y = py(v, z),
      x = px(u),
      col = u / sx + halfX,
      ix = floor(col),
      iy = ceil(halfY - v / sy) - 1;
    if (ix >= 0 && ix < nx - 1 && iy >= 0) {
      const k = min(ny - 1, iy) * nx + ix,
        top = horizon[k] + (horizon[k + 1] - horizon[k]) * (col - ix);
      if (y > top + 0.12) return null;
    }
    return [x, y];
  }
  // Both directions share a single continuous surface and the same visibility test.
  function warpGrid() {
    const face = opt.face ?? 1.42 + (20 * PI) / 180 - yaw;
    const spacing = opt.spacing || 220;
    const reach = opt.reach || 8400,
      farY = py(-reach, zbase);
    const near = min(distance - 10, max(2320, (H - Y) / (scale * sp + (H - Y) / distance) + 440));
    const left = (center + (opt.banner ? 485 : 5)) / scale,
      right = (W - center + 5) / scale;
    const limit = max(left, right) * (1 + reach / distance);
    const floorLines = [],
      sections = [];
    const m = cos(face),
      s = sin(face);
    const steps = ceil((limit * abs(s) + max(reach, near) * abs(m)) / spacing) + 1;
    for (let i = -steps; i <= steps; i++) {
      const c = i * spacing + 16,
        ends = [];
      function edge(u, v) {
        if (v >= -reach - 0.01 && v <= near + 0.01 && u >= -left * q(v) - 0.01 && u <= right * q(v) + 0.01)
          ends.push(u * m + v * s);
      }
      if (abs(s) > 1e-8) for (const v of [-reach, near]) edge((m * v - c) / s, v);
      for (const x of [-left, right]) {
        const v = (c + s * x) / (m + (s * x) / distance);
        edge(x * q(v), v);
      }
      if (ends.length < 2) continue;
      const start = min(...ends),
        end = max(...ends),
        count = ceil((end - start) / 4);
      let path = [],
        strong = [];
      function flush() {
        if (path.length > 1) floorLines.push(reduce(path, 0.15));
        if (strong.length > 1) sections.push(strong);
        path = [];
        strong = [];
      }
      for (let k = 0; k <= count; k++) {
        const t = start + ((end - start) * k) / count,
          v = t * s + c * m,
          u = (t * m - c * s) / q(v),
          z = surface(u, v),
          dz = z - zbase;
        const p = visible(u, v, z);
        if (!p || p[1] > H + 6) {
          flush();
          continue;
        }
        if (dz < 125) path.push(p);
        else if (path.length) {
          floorLines.push(reduce([...path, p], 0.15));
          path = [];
        }
        if (dz > 29) strong.push([p[0], p[1], dz]);
        else if (strong.length) {
          sections.push(strong);
          strong = [];
        }
      }
      flush();
    }
    const far = R(farY);
    const grad = (id, stops) =>
      '<linearGradient id="' +
      id +
      '" gradientUnits="userSpaceOnUse" x1="0" y1="' +
      far +
      '" x2="0" y2="424">' +
      stops
        .map(
          ([u, k]) =>
            '<stop offset="' +
            u +
            '" stop-color="' +
            (id === "seaglass" ? turquoise : "white") +
            '" stop-opacity="' +
            k +
            '"/>',
        )
        .join("") +
      "</linearGradient>";
    svg.push(
      "<defs>" +
        grad("near", [
          [0, 0],
          [0.14, 0.1 * (1 - fading)],
          [0.36, 0.39 * (1 - fading * 0.98)],
          [0.7, 0.57 * (1 - fading * 0.46)],
          [1, 0.48],
        ]) +
        grad("seaglass", [
          [0, 0],
          [0.14, 0.14 * (1 - fading)],
          [0.36, 0.59 * (1 - fading * 0.98)],
          [0.7, 0.57 * (1 - fading * 0.46) * (1 + emphasis)],
          [1, 0.48 * (1 + emphasis)],
        ]) +
        grad("far", [
          [0, 0],
          [0.29, 0.24],
          [0.62, 0.22],
          [0.91, 0],
        ]) +
        '<filter id="defocus" x="-2%" width="104%" y="-5%" height="110%"><feGaussianBlur stdDeviation="' +
        (0.15 + fading * 1.78) +
        '"/></filter></defs>',
    );
    {
      pave(floorLines, "plane");
    }
    svg.push('<g mask="url(#relief)">');
    for (const seq of sections) stroke(seq, 1.1, "", 0.14);
    svg.push("</g>");
  }
  // Trace the transverse grid by joining interpolated crossings on adjacent cells.
  function iso(step, weight) {
    const face = opt.face ?? 1.42 + (20 * PI) / 180 - yaw,
      reach = opt.reach || 8400,
      spacing = opt.spacing || 220;
    const cols = 641,
      rows = 561,
      world = (i, j) => {
        const x = (i - 320) * 10,
          v = (j - 280) * 10;
        return [
          x < -2550 ? -2550 + (x + 2550) * 10 : x < 2550 ? x : 2550 + (x - 2550) * 3,
          max(
            -reach,
            v < -2250 ? -2250 + ((v + 2250) * max(0, reach - 2250)) / 550 : v > 2250 ? 2250 + (v - 2250) * 5.5 : v,
          ),
        ];
      };
    const vals = new Float32Array(cols * rows);
    for (let i = 0; i < vals.length; i++) {
      const [u, v] = world(i % cols, floor(i / cols)),
        z = surface(u, v);
      const r = u * q(v) * cos(face) + v * sin(face);
      vals[i] = z * 0.62 + ((12 - r) * step) / spacing;
    }
    const bins = new Map();
    for (let j = 0; j < rows - 1; j++)
      for (let i = 0; i < cols - 1; i++) {
        const k = i + j * cols,
          vs = [k, k + 1, k + cols + 1, k + cols, k],
          zs = [vals[k], vals[k + 1], vals[k + cols + 1], vals[k + cols], vals[k]];
        for (let z = ceil(min(...zs) / step) * step; z <= max(...zs); z += step) {
          const ids = [];
          if (!bins.has(z)) bins.set(z, new Map());
          const edges = bins.get(z);
          for (let t = 0; t < 4; t++) {
            if (zs[t] >= z === zs[t + 1] >= z) continue;
            const l = vs[t],
              r = vs[t + 1],
              id = 2 * min(l, r) + (abs(l - r) > 1 ? 1 : 0);
            if (!edges.has(id)) {
              const p = world(l % cols, floor(l / cols)),
                q = world(r % cols, floor(r / cols)),
                s = (z - zs[t]) / (zs[t + 1] - zs[t]);
              const u = p[0] + s * (q[0] - p[0]),
                v = p[1] + s * (q[1] - p[1]);
              const h = surface(u, v),
                pt = visible(u, v, h);
              if (pt) pt.push(h - zbase);
              edges.set(id, { p: pt, next: [] });
            }
            ids.push(id);
          }
          while (ids.length > 1) {
            const i = ids.pop(),
              j = ids.pop();
            edges.get(i).next.push(j);
            edges.get(j).next.push(i);
          }
        }
      }
    svg.push('<g mask="url(#relief)">');
    const plains = [];
    for (const [z, edges] of bins) {
      const ends = [...edges.keys()].filter((i) => edges.get(i).next.length === 1);
      while (edges.size) {
        while (ends.length && !edges.has(ends[0])) ends.shift();
        const closed = !ends.length,
          start = closed ? edges.keys().next().value : ends.shift();
        let i = start,
          points = [];
        while (edges.has(i)) {
          const { next, p } = edges.get(i);
          points.push(p);
          edges.delete(i);
          i = next.find((id) => edges.has(id));
        }
        if (closed) points.push(points[0]);
        {
          let path = [];
          for (let p of [...points, null])
            if (p && p[2] < 125) path.push(p);
            else {
              if (path.length > 1) plains.push(reduce(path, 0.13));
              path = [];
            }
        }
        draw(
          points.map((p) => (p && p[2] > 29 ? p : null)),
          weight,
          "",
          0.14,
        );
      }
    }
    svg.push("</g>");
    if (plains.length) pave(plains, "plains");
  }
  function outline() {
    draw(rim, 1.95, "", 0.23);
  }
  function construction() {
    if (!rough) return;
    let paths = [];
    const ref = (x, y, dx, dy) => paths.push("M" + R(x) + " " + R(y) + "l" + R(dx) + " " + R(dy));
    for (const [e, d] of peaks) {
      const [world, v] = transform(e, d),
        u = world / q(v),
        x = px(u),
        y = py(v, surface(u, v)),
        z = py(v, zbase);
      ref(x, y - 34, 0, z - y + 60);
      ref(x - 80, y, 145, 0);
      for (const h of [y, z]) {
        ref(x - 5, h, 10, 0);
        ref(x, h - 5, 0, 10);
      }
    }
    svg.push(
      '<path stroke-width=".76" opacity="' +
        rough * 0.39 +
        '" stroke-dasharray="60 3 3 3 17 3 75 9" d="' +
        paths.join("") +
        '"/>',
    );
  }
  svg.push(
    '<defs><radialGradient id="fall"><stop stop-color="white"/><stop offset=".61" stop-color="white"/><stop offset="1" stop-color="white" stop-opacity="0"/></radialGradient><mask id="relief" maskUnits="userSpaceOnUse" x="0" y="0" width="900" height="424"><ellipse cx="430" cy="177" rx="' +
      R(268 * zoom) +
      '" ry="' +
      R(163 * max(1, zoom)) +
      '"  fill="url(#fall)" stroke="none"/></mask></defs>',
  );
  warpGrid();
  construction();
  iso(34, 1.38);
  outline();
  const banner = opt.banner,
    left = banner ? -480 : 0;
  const defs =
    "<defs>" +
    '<linearGradient id="fade" gradientUnits="userSpaceOnUse" x1="' +
    left +
    '" x2="900"><stop stop-color="#fff" stop-opacity="' +
    (banner ? 0.04 : 0.38) +
    '"/><stop offset="' +
    (banner ? 0.3 : 0.13) +
    '" stop-color="#fff" stop-opacity="' +
    (banner ? 0.12 : 1) +
    '"/><stop offset="' +
    (banner ? 0.47 : 0.3) +
    '" stop-color="white"/><stop offset=".90" stop-color="white"/><stop offset="1" stop-color="white" stop-opacity=".44"/></linearGradient>' +
    '<mask id="haze" maskUnits="userSpaceOnUse" x="' +
    left +
    '" y="0" width="' +
    (900 - left) +
    '" height="424"><rect x="' +
    left +
    '" width="' +
    (900 - left) +
    '" height="424" fill="url(#fade)"/></mask></defs>';
  return (
    defs +
    '<g mask="url(#haze)" opacity="' +
    opt.pressure / 100 +
    '"><g stroke="white" stroke-linecap="round" stroke-linejoin="round" fill="none">' +
    svg.join("") +
    "</g></g>"
  );
}
