import { R, eased } from "./geometry.ts";
const { round, ceil, floor, sin, cos, min, max, hypot, abs } = Math;
export function createPen(svg, opt) {
  function pathStr(pts) {
    return "M" + pts.map(([x, y]) => R(x) + " " + R(y)).join("L");
  }
  function reduce(pts, eps = 0.18) {
    if (pts.length < 3) return pts;
    let [a, b] = pts[0],
      [c, d] = pts.at(-1),
      len = hypot(c - a, d - b),
      idx = 0,
      dist = eps;
    for (let i = 1; i < pts.length - 1; i++) {
      const [x, y] = pts[i],
        gap = len === 0 ? hypot(x - a, y - b) : abs((x - a) * (d - b) - (y - b) * (c - a)) / len;
      if (gap > dist) {
        idx = i;
        dist = gap;
      }
    }
    if (idx === 0) return [pts[0], pts.at(-1)];
    return reduce(pts.slice(0, idx + 1), eps)
      .slice(0, -1)
      .concat(reduce(pts.slice(idx), eps));
  }
  const spacingMean = opt.spacingMean ?? 108;
  const fleck = opt.fleck ?? 14;
  const groundPen = (opt.groundPen ?? 94) / 100;
  const emphasis = (opt.emphasis ?? 82) / 100;
  // Keep ink changes independent of the pencil drawing.
  const reserved = new Set();
  const cell = 6;
  const key = (x, y) => floor(x / cell) + 4096 * floor(y / cell);
  let serial = 0;
  const anchors = new Set();
  const pencil = max(0, min(1, (opt.pencil ?? 49) / 100));
  function prepare(points, width, opacity, extra, kind) {
    const arc = [0];
    for (let i = 1; i < points.length; i++)
      arc.push(arc[i - 1] + hypot(points[i][0] - points[i - 1][0], points[i][1] - points[i - 1][1]));
    const L = arc.at(-1),
      visible = [];
    if (kind !== "main" && extra) {
      const pattern = extra
        .match(/stroke-dasharray="([^"]+)"/)[1]
        .split(" ")
        .map(Number);
      let pos = -Number(extra.match(/stroke-dashoffset="([^"]+)"/)[1]);
      for (let i = 0; pos < L; i++) {
        const end = pos + pattern[i % pattern.length];
        if (!(i % 2) && end > 0) visible.push([max(0, pos), min(end, L)]);
        pos = end;
      }
    } else visible.push([0, L]);
    return { points, width, opacity, extra, kind, arc, L, visible, hits: [] };
  }
  function piece(line, start, end) {
    const { points: p, arc } = line;
    let j = 1;
    function at(s) {
      while (j < p.length - 1 && arc[j] < s) j++;
      const a = p[j - 1],
        b = p[j],
        t = (s - arc[j - 1]) / (arc[j] - arc[j - 1] || 1);
      return [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
    }
    const first = at(start),
      k = j,
      last = at(end);
    return [first, ...p.slice(k, j), last];
  }
  function place(line, start, end, space = reserved) {
    const pts = piece(line, start, end),
      cells = [];
    for (let k = 1; k < pts.length; k++) {
      const [x, y] = pts[k - 1],
        dx = pts[k][0] - x,
        dy = pts[k][1] - y;
      const count = max(1, ceil(hypot(dx, dy) / 3));
      for (let l = 0; l <= count; l++) {
        const id = key(x + (dx * l) / count, y + (dy * l) / count);
        if (space.has(id)) return false;
        cells.push(id);
      }
    }
    for (const id of cells) for (let x = -1; x <= 1; x++) for (let y = -1; y <= 1; y++) space.add(id + x + 4096 * y);
    if (space === reserved) line.hits.push({ start, end, pts });
    return true;
  }
  // One budget per stroke. Move some accents onto actual ink in a nearby trace.
  // Assign short, separated teal runs to the main stroke or one of its sketch layers.
  function distribute(layers) {
    let state = (Math.imul(++serial, 2654435761) ^ Math.imul(opt.seed ?? 43, 1597334677)) >>> 0;
    if (!fleck) return;
    let alt = state ^ 0x64df31be;
    function random() {
      state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
      return state / 4294967296;
    }
    function choose() {
      alt = (Math.imul(alt, 1664525) + 1013904223) >>> 0;
      return alt / 4294967296;
    }
    const main = layers.find((p) => p.kind === "main"),
      L = main.L;
    const other = layers.filter((p) => p !== main && p.opacity > 0.025 && p.L > 5);
    function offset(start, end) {
      const [x, y] = piece(main, start, end)[0],
        span = end - start;
      const trials = [];
      for (const line of other) {
        if (line.kind === "trial") {
          const [a, b] = line.points;
          const far = choose() < 0.5 ? 0 : 1;
          const len = min(line.L * 0.65, span * (0.92 + choose() * 0.35));
          const s = far ? line.L - len : 0;
          const [u, v] = far ? b : a;
          const gap = hypot(x - u, y - v);
          if (gap < 72) trials.push({ line, s, e: s + len, rank: gap * 0.49 + choose() * 22 });
        } else {
          const mid = (((start + end) * 0.5) / L) * line.L;
          for (const [a, b] of line.visible) {
            if (b - a < 4 || mid < a - 32 || mid > b + 32) continue;
            const len = min(span, b - a);
            const s = max(a, min(b - len, mid - len * 0.5));
            const gap = abs(mid - s - len * 0.5);
            trials.push({ line, s, e: s + len, rank: gap + (line.kind === "echo" ? 9 : 3) + choose() * 36 });
          }
        }
      }
      return trials.sort((a, b) => a.rank - b.rank).some((t) => place(t.line, t.s, t.e));
    }
    const scale = 0.82 + 0.36 * random();
    let start = 2 + spacingMean * scale * random() ** 1.28;
    while (start < L - 4) {
      const span = fleck * (0.36 + 1.5 * random() ** 1.35);
      const end = min(L - 1, start + span);
      if (place(main, start, end, anchors)) {
        if (!other.length || choose() >= pencil || !offset(start, end)) place(main, start, end);
      }
      start = end + scale * spacingMean * (0.38 + 1.25 * random() ** 1.22);
    }
  }
  function paint(line, ground) {
    const { points, width, opacity, extra, kind, L, hits } = line;
    const base =
      '<path d="' +
      pathStr(points) +
      '" stroke-width="' +
      width.toFixed(2) +
      '" opacity="' +
      min(1, opacity).toFixed(2) +
      '" ';
    if (!hits.length) return base + extra + "/>";
    hits.sort((a, b) => a.start - b.start);
    const gaps = [];
    let cursor = 0;
    for (const [a, b] of line.visible) {
      let s = a;
      for (const hit of hits) {
        if (hit.end <= a || hit.start >= b) continue;
        gaps.push([s, hit.start]);
        s = hit.end;
      }
      gaps.push([s, b]);
    }
    const pattern = [];
    for (const [a, b] of gaps) {
      if (R(b) <= R(a)) continue;
      if (pattern.length) pattern.push(max(0, R(R(a) - cursor)));
      else if (R(a) > 0) pattern.push(0, R(a));
      pattern.push(R(R(b) - R(a)));
      cursor = R(b);
    }
    pattern.push(ceil(L - cursor + 4));
    const whiteInk = pattern.length > 1 ? base + 'stroke-dasharray="' + pattern.join(" ") + '"/>' : "";
    const secondary = kind !== "main";
    const o = secondary ? min(0.86, opacity * (1 + 1.45 * emphasis)) : min(1, opacity * (1 + 0.6 * emphasis));
    const w = width * (1 + (secondary ? 0.78 : 0.52) * emphasis);
    const hi =
      'data-ink="' +
      kind +
      '" stroke="' +
      (ground ? "url(#seaglass)" : opt.teal) +
      '" stroke-width="' +
      w.toFixed(2) +
      '" opacity="' +
      o.toFixed(2) +
      '"';
    return whiteInk + '<path d="' + hits.map((h) => pathStr(h.pts)).join("") + '" ' + hi + "/>";
  }
  function pave(list, id) {
    const savedSeed = penSeed;
    penSeed = id === "plane" ? 1438 : 8733;
    const whole = '<path id="' + id + '" d="' + list.map(pathStr).join("") + '"/>';
    svg.push(
      "<defs>" +
        whole +
        '</defs><use href="#' +
        id +
        '" stroke="url(#far)" stroke-width="1.25" filter="url(#defocus)"/><g stroke="url(#near)">',
    );
    for (const path of list) stroke(path, 1.25, "floor", 0.14);
    svg.push("</g>");
    penSeed = savedSeed;
  }
  let penSeed = 491;
  function rand() {
    penSeed = (Math.imul(1664525, penSeed) + 1013904223) >>> 0;
    return penSeed / 4294967296;
  }
  // The ground and both peaks share the same drafting technique.
  function stroke(points, w, attrs, threshold) {
    if (points.length < 2) return;
    const ground = attrs === "floor",
      rough = ground ? groundPen : (opt.sketch ?? 100) / 100;
    const edge = w > 1.86,
      side = w < 1.18;
    const line = reduce(points, threshold);
    const L = line.reduce((s, p, i) => (i ? s + hypot(p[0] - line[i - 1][0], p[1] - line[i - 1][1]) : 0), 0);
    if (L < 2) return;
    const strokeAlpha = ground ? 0.97 : edge ? 1 : side ? 0.7 : 0.84;
    const seed = rand() * 6.28;

    const amp = rough * (ground ? 1.05 : 1.3);
    const pts = [],
      arc = [];
    let t = 0;
    for (let i = 0; i < line.length - 1; i++) {
      const [x, y] = line[i],
        dx = line[i + 1][0] - x,
        dy = line[i + 1][1] - y;
      const len = hypot(dx, dy),
        parts = max(1, ceil(len / (ground ? 6 : 4)));
      for (let j = 0; j < parts; j++) {
        if (i === 0 || j > 0 || len > 0.18) {
          const f = j / parts;
          pts.push([x + f * dx, y + f * dy]);
          arc.push(t + f * len);
        }
      }
      t += len;
    }
    pts.push(line.at(-1));
    arc.push(t);
    const trace = (offset, scale) =>
      pts.map(([x, y], i) => {
        const d = arc[i] * (ground ? 0.84 + seed * 0.054 : 1),
          r = seed + offset;
        const dx = 0.97 * sin(d / 26 + r) + 0.57 * sin(d / 7.3 + r * 1.6) + 0.48 * (rand() - 0.5);
        const dy = 1.19 * sin(d / 19 + r * 1.34) + 0.36 * sin(d / 5.1 + r) + 0.45 * (rand() - 0.5);
        const taper = ground ? 0.45 + 0.55 * eased((y - 105) / 174) : 1;
        return [x + dx * amp * scale * taper, y + dy * amp * scale * taper];
      });
    const layers = [];
    function put(p, width, o, extra = "", kind = "main") {
      layers.push(prepare(reduce(p, kind === "main" && ground ? 0.19 : 0.14), width, o, extra, kind));
    }
    const primary = trace(0, 0.78);
    const early = pts[0],
      late = pts.at(-1);
    function extend(a, b) {
      const d = hypot(a[0] - b[0], a[1] - b[1]) || 1,
        l = rough * (3 + rand() * 24);
      return [a[0] + (l * (a[0] - b[0])) / d, a[1] + (l * (a[1] - b[1])) / d];
    }
    if (L > 43 && rough > 0.01) {
      const ghost = trace(3, 2.65);
      ghost.unshift(extend(early, pts[min(3, pts.length - 1)]));
      ghost.push(extend(late, pts[max(0, pts.length - 4)]));
      put(
        ghost,
        0.77,
        rough * 0.49,
        'stroke-dasharray="85 18 30 14 54 31" stroke-dashoffset="' + R(seed * 31) + '"',
        "ghost",
      );
      if (!ground || rand() > 0.23) {
        let idx = 0;
        while (idx < pts.length - 4) {
          const start = idx;
          idx += 1;
          let span = max(0.55, rough) * (ground ? 68 : 43) * (rand() + 0.65);
          while (idx < pts.length - 1 && arc[idx] - arc[start] < span) idx++;
          if (idx > start + 2 && rand() > 0.22) {
            const p = pts[start],
              q = pts[idx];
            put([extend(p, q), extend(q, p)], 0.76, rough * (0.18 + rand() * 0.24), "", "trial");
          }
        }
      }
    }
    if (rough > 0.01) {
      const dash =
        'stroke-dasharray="42 .7 13 1.8 65 .4 72 .1 26 .7 33 1.5" stroke-dashoffset="' + round(seed * 30) + '"';
      put(primary, w * 0.82, strokeAlpha * (0.83 + 0.17 * rand()), dash);
    } else put(primary, w * 0.82, strokeAlpha * (0.84 + 0.16 * rand()));
    if (L > 23 && (rough > 0 || !ground))
      put(
        trace(5, 1.2),
        w * 0.63,
        rough * (edge ? 0.62 : 0.34),
        'stroke-dasharray="19 27 43 15 48 5 68 30" stroke-dashoffset="' + R(seed * 10) + '"',
        "echo",
      );
    distribute(layers);
    for (const line of layers) svg.push(paint(line, ground));
  }
  function draw(pts, w, attrs = "", threshold = 0.2) {
    let curr = [];
    for (const p of pts)
      if (p) curr.push(p);
      else {
        stroke(curr, w, attrs, threshold);
        curr = [];
      }
    stroke(curr, w, attrs, threshold);
  }
  return { stroke, pave, draw, reduce };
}
