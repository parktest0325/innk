// B103, B104, B105. One copy of the authoritative layout feeds the scene,
// the minimap and the local walk to a doorway or a parked car.
import {clamp} from './projection.js';

const names = ['', '한빛슈퍼', '우리약국', '단독주택', '한빛빌라', '골목분식', '정비소', '주민센터'];
export const distance = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
export const isSolid = (l) => l.model < 30 && ![17, 20, 21].includes(l.model);

import {elevations} from './facade.js';
import {paneOf} from './survival/breach.js';

export function layoutOf(records) {
  const blocks = new Map();
  const lots = [],
    buildings = new Map();
  const row = (r) => ({...r, x: r.x / 100, y: r.y / 100, w: r.w / 100, d: r.d / 100});
  for (const record of records) {
    if (record.kind !== 'lot' && record.kind !== 'building') continue;
    const l = row(record);
    lots.push(l);
    if (l.kind === 'building') {
      l.items = [];
      l.pane = paneOf(l);
      l.name = names[l.model];
      l.door /= 100;
      l.gate = {kind: 'door', id: l.id, x: l.x + (l.side ? l.w : l.door), y: l.y + (l.side ? l.door : l.d)};
      l.faces = elevations(l);
      l.angle = l.open ? 1 : 0;
      l.changed = -Infinity;
      l.battered = -Infinity;
      l.landing = (n) => ({x: l.gate.x + (l.side ? n : 0), y: l.gate.y + (l.side ? 0 : n)});
      if (!l.block || blocks.has(l.block)) throw new Error('Invalid block');
      blocks.set(l.block, l);
      buildings.set(l.id, l);
    }
  }
  for (const record of records)
    if (record.kind === 'fixture') {
      const home = blocks.get(record.block);
      if (!home) throw new Error('Missing building');
      home.items.push(row(record));
    }
  lots.sort((a, b) => a.id - b.id);
  for (const home of buildings.values()) home.items.sort((a, b) => a.id - b.id);
  const extent = lots.find((l) => l.model === 30);
  if (!extent) throw new Error('Missing town bounds');
  const passages = lots.filter((o) => o.pane || o.model === 12 || o.model === 22);
  return {lots, buildings, extent, passages};
}

export function nextToDoor(p, building, inside) {
  const gx = p.x - building.gate.x,
    gy = p.y - building.gate.y;
  const across = building.side ? gy : gx;
  const depth = (building.side ? gx : gy) * (inside ? -1 : 1);
  return depth >= -0.02 && depth <= 1.67 && Math.abs(across) <= 1.1;
}

export function localPoint(car, x, y) {
  const u = x - car.x,
    v = y - car.y;
  return [car.cos * u + car.sin * v, car.cos * v - car.sin * u];
}
export function nextToCar(p, v, pad = 1.34) {
  const [a, b] = localPoint(v, p.x, p.y);
  return Math.abs(a) < v.length / 2 + pad && Math.abs(b) < v.width / 2 + pad;
}
export function nearby(p, town, vehicles) {
  if (p.car) return p.car;
  if (p.room) {
    const r = town.buildings.get(p.room);
    return r?.wood && nextToDoor(p, r, true) ? r : null;
  }
  for (const r of town.buildings.values()) if (r.wood && nextToDoor(p, r, false)) return r;
  let nearest;
  for (const v of vehicles.values())
    if (!v.driver && nextToCar(p, v) && (!nearest || distance(p, v) < distance(p, nearest))) nearest = v;
  return nearest;
}
function seats(v) {
  const spots = [];
  for (const [a, b] of [
    [0.28, -v.width / 2 - 0.69],
    [0.28, v.width / 2 + 0.69],
    [-0.94, -v.width / 2 - 0.69],
    [-0.94, v.width / 2 + 0.69],
    [v.length / 2 + 0.69, 0],
    [-v.length / 2 - 0.69, 0],
  ]) {
    spots.push({x: v.x + v.cos * a - v.sin * b, y: v.y + v.sin * a + v.cos * b});
  }
  return spots;
}

// A short, on-demand grid search in the browser. Static occupancy is cached.
// A path is only a series of suggestions; the server checks every step.
// A 10 cm indoor grid keeps aisles open. At 25 cm rounding the shelf
// edges outwards can seal a passage wide enough for the server's walker.
function grid(rect, obstacles, margin, step = 0.25) {
  const cols = Math.ceil(rect.w / step) + 1,
    rows = Math.ceil(rect.d / step) + 1;
  const size = cols * rows;
  const xAt = (i) => rect.x + (i % cols) * step;
  const yAt = (i) => rect.y + Math.floor(i / cols) * step;
  const index = (x, y) =>
    clamp(Math.round((x - rect.x) / step), 0, cols - 1) +
    cols * clamp(Math.round((y - rect.y) / step), 0, rows - 1);
  const point = (i) => ({x: xAt(i), y: yAt(i)});
  const walls = new Uint8Array(size);
  const paint = (mask, x, y, w, d, test) => {
    const first = index(x, y),
      last = index(x + w, y + d);
    const span = (last % cols) - (first % cols);
    for (let i = first; i <= last; i += cols)
      for (let j = i; j <= i + span; j++) {
        if (!test || test(xAt(j), yAt(j))) mask[j] = 1;
      }
  };
  // Leave a solid rim so adjacent-cell probes never wrap at the edges.
  const rim = Math.max(margin - step / 2, step / 2);
  paint(walls, rect.x, rect.y, rect.w, rim);
  paint(walls, rect.x, rect.y, rim, rect.d);
  paint(walls, rect.x, rect.y + rect.d - rim, rect.w, 2 * rim);
  paint(walls, rect.x + rect.w - rim, rect.y, 2 * rim, rect.d);
  const pad = margin ? 0.27 : 0.31;
  for (const b of obstacles)
    paint(
      walls,
      b.x - pad,
      b.y - pad,
      b.w + 2 * pad,
      b.d + 2 * pad,
      margin
        ? (x, y) => x >= b.x - pad && x <= b.x + b.w + pad && y >= b.y - pad && y <= b.y + b.d + pad
        : null
    );
  return {size, step, cols, point, index, walls, paint};
}
function findPath(g, vehicles, start, goals, interact) {
  const {size, step, cols, point, index, paint} = g;
  const blocked = g.walls.slice();
  for (const v of vehicles)
    paint(blocked, v.x - 3.4, v.y - 3.4, 6.8, 6.8, (x, y) => nextToCar({x, y}, v, 0.4));
  function closest(p, reach) {
    let best,
      dist = Infinity;
    const origin = index(p.x, p.y);
    for (let dy = -reach; dy <= reach; dy++)
      for (let dx = -reach; dx <= reach; dx++) {
        const idx = origin + dy * cols + dx;
        if (!blocked[idx] && idx >= 0 && idx < size) {
          const d = distance(point(idx), p);
          if (d < dist) {
            dist = d;
            best = idx;
          }
        }
      }
    return dist <= (reach + 0.85) * step ? best : undefined;
  }
  const from = closest(start, 4);
  // B120. Search all eligible pickups or doorways in one traversal.
  // A large nearest-point radius is useful only for free ground clicks.
  const ends = new Map();
  for (const goal of goals) {
    const index = closest(goal, interact || goal.stock ? 1 : 7);
    if (index !== undefined && !ends.has(index)) ends.set(index, goal);
  }
  if (from === undefined || !ends.size) return null;
  const queue = new Int32Array(size),
    prev = new Int32Array(size);
  let end,
    tail = 1;
  prev[from] = from;
  queue[0] = from;
  const offsets = [1, -1, cols, -cols, cols + 1, cols - 1, 1 - cols, -1 - cols];
  for (let head = 0; head < tail; head++) {
    const i = queue[head];
    if (ends.has(i)) {
      end = i;
      break;
    }
    for (const di of offsets) {
      const j = i + di;
      if (blocked[j] || prev[j]) continue;
      if (Math.abs(di) > 1 && Math.abs(di) !== cols) {
        const vertical = Math.sign(di) * cols;
        if (blocked[i + vertical] || blocked[j - vertical]) continue;
      }
      prev[j] = i;
      queue[tail++] = j;
    }
  }
  if (end === undefined) return null;
  const path = [];
  for (let pos = end; pos !== from; pos = prev[pos]) path.push(point(pos));
  path.push(point(from));
  // Compress a corridor into a single click command, with turns only at corners.
  const visible = (a, b) => {
    const n = Math.ceil((distance(a, b) * 3) / step);
    for (let i = 1; i < n; i++)
      if (blocked[index(a.x + ((b.x - a.x) * i) / n, a.y + ((b.y - a.y) * i) / n)]) return false;
    return true;
  };
  const steps = [];
  let source = start;
  for (let i = path.length - 1; i >= 0;) {
    let next = i;
    while (next > 0 && visible(source, path[next - 1])) next--;
    if (distance(source, path[next]) > 0.04) steps.push(path[next]);
    source = path[next];
    i = next - 1;
  }
  return {steps, goal: ends.get(end)};
}
// B134. Movement and combat see the same opening. The server still
// tests each step, including a closing door or moving obstacle.
export function acrossDoor(town, a, b) {
  if (a.room === b.room) return true;
  if (a.room && b.room) return false;
  const home = town.buildings.get(a.room || b.room);
  if (!home?.open) return false;
  const {gate, side} = home;
  const n = side ? 'x' : 'y',
    along = side ? 'y' : 'x';
  const d = b[n] - a[n];
  if (!d) return false;
  const f = clamp((gate[n] - a[n]) / d, 0, 1);
  return Math.abs(a[along] - gate[along] + (b[along] - a[along]) * f) <= 0.6;
}
export const inFloor = (r, p) => p.x >= r.x && p.x <= r.x + r.w && p.y >= r.y && p.y <= r.y + r.d;

// Join two cached grids at a real threshold. The crossing is an ordinary
// go step that can be stopped or redirected by either a key or a door.
export function route(town, p, vehicles, target, point) {
  if (p.car || Array.isArray(point)) return localRoute(town, p, vehicles, target, point);
  const home = town.buildings.get(p.room);
  const switchDoor = target?.kind === 'door';
  const room = switchDoor ? town.buildings.get(target.id) : target;
  if (home && (room ? room !== home : point && !inFloor(home, point))) {
    if (!home.open) return {blocked: true};
    const exit = through(town, p, vehicles, home);
    if (!exit) return null;
    const tail = route(town, {...home.landing(0.79), room: 0}, vehicles, target, point);
    if (!tail || tail.blocked) return tail;
    return {...tail, steps: [...exit, ...tail.steps]};
  }
  if (!home && !room && point) {
    for (const r of town.buildings.values()) {
      if (!r.open || !inFloor(r, point)) continue;
      const enter = through(town, p, vehicles, r);
      const tail = localRoute(town, {...r.landing(-0.82), room: r.id}, vehicles, null, point);
      if (!tail || !enter) return null;
      return {...tail, steps: [...enter, ...tail.steps]};
    }
  }
  const path = localRoute(town, p, vehicles, room, point);
  if (switchDoor && path) path.use = {type: 'door', target: room.id, open: !room.open};
  else if (path && room?.kind === 'building') path.passage = true;
  return path;
}
function through(town, p, vehicles, home) {
  const approach = home.landing(p.room ? -0.82 : 0.79);
  const across = home.landing(p.room ? 0.79 : -0.82);
  // B134. A player already in the opening can continue straight ahead.
  // Returning to the approach square would take a visible step backwards.
  if (nextToDoor(p, home, !!p.room) && Math.abs(home.side ? p.y - home.gate.y : p.x - home.gate.x) <= 0.59)
    return [across];
  const leg = localRoute(town, p, vehicles, null, approach);
  if (!leg) return null;
  return [...leg.steps, approach, across];
}
function localRoute(town, p, vehicles, target, point) {
  const room = town.buildings.get(p.room);
  if (p.car) return {steps: [], use: {type: 'use', target: p.car.id, leave: true}};
  const use = target ? {type: 'use', target: target.id, leave: !!room} : null;
  let goals = Array.isArray(point) ? point : [point];
  if (target?.kind === 'vehicle') {
    if (target.driver) return null;
    if (nextToCar(p, target)) return {steps: [], use};
    goals = seats(target);
  } else if (target) {
    if (nextToDoor(p, target, !!room)) return {steps: [], use};
    goals = [target.landing(room ? -0.82 : 0.79)];
  }
  let map;
  if (room) {
    room.grid ??= grid(
      room,
      room.items.map((i) => ({...i, x: i.x + room.x, y: i.y + room.y})),
      0.37,
      0.1
    );
    map = room.grid;
  } else {
    town.grid ??= grid(town.extent, town.lots.filter(isSolid), 0);
    map = town.grid;
  }
  const found = findPath(map, room ? [] : vehicles.values(), p, goals, !!target);
  if (!found) return null;
  const {steps, goal} = found;
  return {steps, use, stock: goal.stock};
}
