// B134. Only the jamb belongs to the static facade. The same hinged leaf
// is drawn from the street and the cutaway, using the server's latch.
import {clamp, project, rectangle as fill, shape, UNIT, RISE} from './projection.js';
import {shop, doorWidth, doorHeight} from './facade.js';

export function updateDoor(r, row, initial, now, me, cue, notice) {
  const changed = r.open !== row.open,
    damaged = row.wood < r.wood;
  r.wood = row.wood;
  r.open = row.open;
  r.gate.name = !r.wood ? '부서진 문' : r.open ? '문 닫기' : '문 열기';
  if (initial) {
    r.angle = +r.open;
    r.battered = r.changed = -Infinity;
    r.revealed = false;
    return;
  }
  if (!changed && !damaged) return;
  if (changed) {
    r.from = r.angle;
    r.changed = now;
  }
  if (damaged) r.battered = now;
  const here = me.room === r.id;
  if (!me.room || here)
    cue(
      damaged ? (r.wood ? 'knock' : 'splinter') : r.open ? 'doorOpen' : 'doorClose',
      {...r.gate, room: me.room},
      here
    );
  if (damaged && here) notice(r.wood ? '무언가 문을 두드려요' : '출입문이 부서졌어요');
}

// Reveal a floor on approach through an open entrance. Looking through
// a side wall must not give away an unopened room.
export function sightline(r, eye) {
  if (!r.open || eye.room || eye.car) return false;
  const x = eye.x - r.gate.x,
    y = eye.y - r.gate.y;
  const depth = r.side ? x : y;
  return depth >= -0.35 && depth <= 4.6 && Math.abs(r.side ? y : x) <= 1.18 + depth * 0.55;
}

function leaf(r) {
  const width = doorWidth(r.model);
  const a = (r.angle * Math.PI) / 2;
  const along = Math.cos(a),
    out = Math.sin(a);
  const x = r.gate.x - (r.side ? 0 : width / 2),
    y = r.gate.y - (r.side ? width / 2 : 0);
  const [u, v] = project(x, y);
  const du = (r.side ? -1 : 1) * UNIT * (along - out),
    dv = (UNIT * (along + out)) / 2;
  return {width, u, v, du, dv, x, y, dx: width * (r.side ? out : along), dy: width * (r.side ? along : out)};
}

export function hitDoor(r, u, v) {
  if (!r.wood) return false;
  const g = r.leaf ?? leaf(r);
  if (Math.abs(g.du) < 1.6)
    return Math.abs(u - g.u) < 4 && v < g.v + g.dv * g.width - 5 && v > g.v - doorHeight(r.model) * RISE;
  const d = clamp((u - g.u) / (g.du || 0.001), 0, g.width);
  const dy = g.v + d * g.dv - v;
  // Leave a strip of walkable floor below the handle.
  return Math.abs(u - g.u - d * g.du) < 4 && dy > 5 && dy < RISE * doorHeight(r.model);
}
function debris(c, w) {
  for (let i = 0; i < 8; i++) {
    const x = w * (((i * 7) % 11) / 12),
      y = ((i % 3) - 1) * 0.38;
    shape(c, i % 2 ? '#604739' : '#bc9163', [
      [x, y],
      [x + 0.24, y - 0.2],
      [x + 0.07, y + 0.12],
    ]);
  }
  fill(c, '#443b39', 0.62, 0.39, 0.35, 0.1);
  fill(c, '#b69e70', 0.66, 0.36, 0.18, 0.08);
}
// B136. Sample rotation before sorting. Footprint, drawing and pointer
// selection see the same leaf even halfway through the swing.
export function advanceDoor(r, t, reduced) {
  const progress = reduced ? 1 : clamp((t - r.changed) / 320, 0, 1);
  const hit = reduced ? 1 : clamp((t - r.battered) / 240, 0, 1);
  const shake = hit === 1 ? 0 : Math.sin(hit * 12) * (1 - hit) * 0.072;
  r.angle =
    progress === 1 ? +r.open : r.from + (+r.open - r.from) * (progress * progress * (3 - 2 * progress));
  if (!r.leaf || r.leaf.angle !== r.angle) {
    r.leaf = leaf(r);
    r.leaf.angle = r.angle;
  }
  r.shake = shake;
  return progress < 1 || hit < 1;
}
export function drawThreshold(c, r, cutaway) {
  const g = r.leaf,
    w = g.width;
  c.save();
  c.translate(g.u, g.v);
  const dir = UNIT * (r.side ? -1 : 1);
  c.transform(dir, UNIT / 2, -dir, UNIT / 2, 0, 0);
  if (cutaway > 0) {
    fill(c, '#494544', -0.08, -0.11, w + 0.16, 0.26);
    fill(c, '#d5c29b', -0.08, 0.04, w + 0.16, 0.07);
  }
  if (!r.wood) debris(c, w);
  else if (r.angle > 0.01) {
    const a = (r.angle * Math.PI) / 2;
    const x = Math.cos(a) * w,
      y = Math.sin(a) * w;
    shape(c, '#16212755', [
      [0, 0],
      [x, y],
      [x + 0.42, y + 0.21],
      [0.42, 0.21],
    ]);
  }
  c.restore();
}
export function drawDoor(c, r, night = 0) {
  if (!r.wood) return;
  const {leaf: g, shake} = r,
    w = g.width,
    h = doorHeight(r.model);
  c.save();
  c.translate(g.u, g.v);
  c.translate(shake * UNIT, -h * RISE);
  if (Math.abs(g.du) < 1.6) {
    fill(c, '#60554a', -0.95, 0, 2, h * RISE + g.dv * w);
  } else {
    c.transform(g.du, g.dv, 0, RISE, 0, 0);
    const glass = shop(r.model);
    fill(c, '#202c2e', 0, 0, w, h);
    fill(c, glass ? '#adad9f' : '#836142', 0.045, 0.04, w - 0.09, h - 0.11);
    fill(c, glass ? '#314449' : '#624530', 0.11, 0.12, w - 0.22, h - 0.41);
    if (glass) {
      fill(c, '#516968', 0.17, 0.17, w - 0.34, 1.09);
      fill(c, '#405656', 0.17, 1.4, w - 0.34, 0.6);
      shape(c, '#deefe834', [
        [0.2, 0.98],
        [w * 0.56, 0.18],
        [w * 0.76, 0.18],
        [0.24, 1.23],
      ]);
      fill(c, '#ebd399', 0.31, 0.69, 0.39, 0.26);
      fill(c, '#943f2c', 0.33, 0.71, 0.35, 0.08);
      fill(c, '#eeecd8', 0.18, 1.32, w - 0.36, 0.056);
    } else {
      for (const y of [0.2, 1.34]) {
        fill(c, '#b18a62', 0.21, y, w - 0.42, 0.68);
        fill(c, '#7a5236', 0.26, y + 0.04, w - 0.51, 0.58);
      }
      fill(c, '#d6be93', 0.65, 0.6, 0.11, 0.08);
    }
    fill(c, '#343831', w - 0.31, 1, 0.15, 0.41);
    fill(c, '#f4d59e', w - 0.29, 1.06, 0.077, 0.29);
    fill(c, '#e2ccb0', 0.015, 0.05, 0.042, h - 0.1);
    for (let i = 0; i < 5 - r.wood; i++) {
      const x = i % 2 ? 0.4 : 0.82,
        y = 0.35 + i * 0.4;
      shape(c, '#2b201dec', [
        [x, y],
        [x + 0.45, y + 0.23],
        [x + 0.24, y + 0.18],
        [x + 0.31, y + 0.32],
        [x + 0.1, y + 0.13],
      ]);
    }
    if (night > 0) {
      c.globalAlpha *= night * (glass ? 0.43 : 0.71);
      fill(c, '#0c1c3a', 0, 0, w, h);
    }
  }
  c.restore();
}
