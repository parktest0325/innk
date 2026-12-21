// B102. All map dimensions use metres. x runs down-right, y down-left.
// Affine transforms keep surfaces, signs and sidewalks in the same projection.
export const UNIT = 16,
  RISE = 19.6;
export const project = (x, y, z = 0) => [(x - y) * UNIT, ((x + y) * UNIT) / 2 - z * RISE];
export const inverse = (u, v) => [(u * 0.5 + v) / UNIT, (v - u * 0.5) / UNIT];
export const clamp = (value, min, max) => Math.max(min, Math.min(max, value));

export function surface(width, height) {
  const c = document.createElement('canvas');
  c.width = Math.ceil(width);
  c.height = Math.ceil(height);
  return c.getContext('2d', {willReadFrequently: true});
}

// B142. A single feathered contact patch at any zoom, also indoors.
let shade;
export function contactShade(c, x, y, rx, ry, alpha = 1) {
  if (!shade) {
    const brush = surface(64, 32);
    brush.scale(32, 16);
    const g = brush.createRadialGradient(1, 1, 0, 1, 1, 1);
    g.addColorStop(0, '#061221c5');
    g.addColorStop(0.36, '#07172491');
    g.addColorStop(0.77, '#0c162733');
    g.addColorStop(1, '#0c162700');
    brush.fillStyle = g;
    brush.fillRect(0, 0, 2, 2);
    shade = brush.canvas;
  }
  const prev = c.globalAlpha;
  c.globalAlpha = prev * alpha;
  c.drawImage(shade, x - rx, y - ry, rx * 2, ry * 2);
  c.globalAlpha = prev;
}

export function random(seed) {
  let n = seed >>> 0;
  return () => {
    n = (Math.imul(1664525, n) + 1013904223) >>> 0;
    return n / 4294967296;
  };
}

export function rectangle(c, fill, x, y, w, h) {
  c.fillStyle = fill;
  c.fillRect(x, y, w, h);
}

export function shape(c, fill, points, line = null, width = 1) {
  c.beginPath();
  for (const p of points) c.lineTo(p[0], p[1]);
  if (fill) {
    c.closePath();
    c.fillStyle = fill;
    c.fill();
  }
  if (line) {
    c.lineWidth = width;
    c.strokeStyle = line;
    c.stroke();
  }
}

export function disk(c, color, x, y, radius, vertical = radius) {
  c.fillStyle = color;
  c.beginPath();
  c.ellipse(x, y, radius, vertical, 0, 0, Math.PI * 2);
  c.fill();
}

export function poly(c, fill, points, line = null, width = 1) {
  shape(
    c,
    fill,
    points.map(([x, y, z]) => project(x, y, z)),
    line,
    width
  );
}

export function box(c, x, y, z, w, d, h, front, side, top, edge = '#20282c92') {
  const X = x + w,
    Y = y + d,
    Z = z + h;
  poly(
    c,
    front,
    [
      [x, Y, z],
      [X, Y, z],
      [X, Y, Z],
      [x, Y, Z],
    ],
    edge,
    0.7
  );
  poly(
    c,
    side,
    [
      [X, Y, z],
      [X, y, z],
      [X, y, Z],
      [X, Y, Z],
    ],
    edge,
    0.7
  );
  poly(
    c,
    top,
    [
      [x, y, Z],
      [X, y, Z],
      [X, Y, Z],
      [x, Y, Z],
    ],
    edge,
    0.7
  );
}

// Draw in a wall's own coordinate system (metres from its top-left corner).
export function face(c, side, x, y, z, draw) {
  c.save();
  c.translate(...project(x, y, z));
  c.transform(UNIT, side ? -UNIT / 2 : UNIT / 2, 0, RISE, 0, 0);
  draw();
  c.restore();
}

export function ground(c, draw) {
  c.save();
  c.transform(UNIT, UNIT / 2, -UNIT, UNIT / 2, 0, 0);
  draw();
  c.restore();
}

// B136. A faded vehicle or leaf is one object. Blending its individual
// panels would leave opaque seams, tyres and handles over the survivor.
// Reuse one local buffer, and skip it completely for opaque objects.
let veil;
export function composite(c, foot, alpha, paint, ...args) {
  if (alpha >= 1) return paint(c, ...args);
  if (alpha <= 0) return;
  const tile = (veil ??= surface(176, 160));
  const u = Math.round(foot.u) - 88,
    v = Math.round(foot.v) - 100;
  tile.setTransform(1, 0, 0, 1, -u, -v);
  tile.clearRect(u, v, 176, 160);
  tile.save();
  paint(tile, ...args);
  tile.restore();
  c.save();
  c.globalAlpha *= alpha;
  c.drawImage(tile.canvas, u, v);
  c.restore();
}
