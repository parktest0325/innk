// B136. Ground footprints in the same isometric projection as the artwork.
// Each span is the projection of a rectangle, or a line for a hinged door.
// Keep the two projected edges: the depth of a long object changes across it.
import {UNIT, clamp} from './projection.js';
import {glassWidth} from './facade.js';

export function span(shape, x, y, ax, ay, bx = 0, by = 0) {
  const a = (ax - ay) * UNIT,
    b = (bx - by) * UNIT;
  shape.u = (x - y) * UNIT;
  shape.v = (x + y) * UNIT * 0.5;
  shape.a = Math.abs(a);
  shape.b = Math.abs(b);
  shape.du = (shape.a + shape.b) * 0.5;
  shape.dv = (Math.abs(ax + ay) + Math.abs(bx + by)) * UNIT * 0.25;
  shape.sa = shape.a < 0.001 ? 0 : ((ax + ay) * UNIT * 0.5) / a;
  shape.sb = shape.b < 0.001 ? 0 : ((bx + by) * UNIT * 0.5) / b;
  return shape;
}
export function footprint(box) {
  return (box.foot ??= span({}, box.x + box.w * 0.5, box.y + box.d * 0.5, box.w, 0, 0, box.d));
}
export function vehicleFoot(car) {
  const {x, y, cos, sin, length, width} = car;
  return span((car.foot ??= {}), x, y, cos * length, sin * length, -sin * width, cos * width);
}

// A vertical screen column cuts through the two opposed outlines of the
// footprint. Average the near and far intersections. A standing actor has
// just one sample, at the feet. No pixel reads or polygon intersections.
export function depthAt(f, column) {
  if (!f.du) return f.v;
  const u = clamp(column - f.u, -f.du, f.du);
  const left = u + f.du;
  const da = (Math.min(f.a, left) + Math.max(0, left - f.b) - f.a) * 0.5;
  return f.v + da * f.sa + (u - da) * f.sb;
}

function foremost(a, b) {
  // A single stable tie breaker for both the normal and the fallback pass.
  return a.rank - b.rank || a.id - b.id || a.part - b.part;
}
function onFacade(n) {
  return n.type === 'wall' || n.type === 'pane' || (n.type === 'door' && n.item.angle === 0);
}
const bodyOverlap = 20;
// B136. An actor whose centre just misses a room corner can still
// overlap an occupant. Keep the physical floor and the adjoining
// outside wall ahead of weapon and clothing margins, on both sides.
// Do not lengthen a wall towards the middle of the room or a doorway.
function overlapsCorner(actor, surface) {
  if (actor.type !== 'actor' || actor.room || (surface.type !== 'floor' && surface.type !== 'wall'))
    return false;
  const f = surface.type === 'floor' ? surface.foot : footprint(surface.item);
  const extension = Math.abs(actor.foot.u - f.u) - f.du;
  return (
    extension >= 0 &&
    extension <= bodyOverlap &&
    Math.abs(actor.foot.u - surface.foot.u) <= surface.foot.du + bodyOverlap
  );
}
function pair(a, b) {
  // A floor can extend below its own front wall on screen. Its occupants
  // are always between the floor and the outer shell during a cutaway.
  if (a.room && a.room === b.room && a.plane !== b.plane) return a.plane - b.plane;
  const p = a.foot,
    q = b.foot;
  if (!p.du && !q.du) {
    // Compare unrounded feet. Rounding each sprite independently flips
    // parallel walkers back and forth as they cross pixel boundaries.
    return p.v - q.v || foremost(a, b);
  }
  const u =
    (Math.max(p.u - (p.du || 0), q.u - (q.du || 0)) + Math.min(p.u + (p.du || 0), q.u + (q.du || 0))) * 0.5;
  const d = depthAt(p, u) - depthAt(q, u);
  // Feet can be a fraction of a centimetre outside the threshold
  // between network samples. Only static artwork needs a pixel tie.
  const tolerance = a.type === 'actor' || b.type === 'actor' ? 1e-8 : 0.01;
  if (Math.abs(d) > tolerance) return d;
  // B136. A visitor on the pavement can share the exact projected line
  // with a facade. The indoor case has already been placed by its plane.
  // Do not create wall -> passerby -> visitor -> wall via the rank tie.
  if (a.type === 'actor' && onFacade(b)) return 1;
  if (b.type === 'actor' && onFacade(a)) return -1;
  return foremost(a, b);
}

// Broad phase: the horizontal sweep only links intersecting screen bounds.
// Sort the actual dependencies, so a fence behind one actor cannot pull
// that actor out from in front of a different visitor. Reuse nodes and
// adjacency lists, including in crowded rooms.
export function depthPass() {
  const pool = [],
    active = [],
    ready = [],
    leaves = [],
    result = [];
  function clear() {
    active.length = ready.length = leaves.length = result.length = 0;
  }
  function add(type, item, foot, room, rank, left, top, right, bottom, plane = 0, part = 0) {
    const i = active.length;
    const n = (pool[i] ??= {next: []});
    n.type = type;
    n.item = item;
    n.foot = foot;
    n.room = room || 0;
    n.plane = plane;
    n.id = item.id || 0;
    n.rank = rank;
    n.part = part;
    n.left = left;
    n.top = top;
    n.right = right;
    n.bottom = bottom;
    n.count = n.hard = n.fixed = n.corner = 0;
    n.divider = 0;
    if (type === 'door' && item.angle > 0) leaves.push(n);
    n.order = -1;
    n.next.length = 0;
    active.push(n);
    return n;
  }
  const fringe = 0,
    support = 1,
    fixed = 2,
    corner = 3;
  function link(back, front, priority) {
    // Break a hinge loop only on the way to its rear walker. Breaking
    // both ways can reorder a whole line of pedestrians in front of
    // the leaf, some of whom never overlapped the far side.
    if (priority === corner && (front.divider >= 0 || back.divider)) priority = fixed;
    back.next.push(front, priority);
    front.count++;
    if (priority === fixed) front.fixed++;
    if (priority === support) front.hard++;
    if (priority === corner) front.corner++;
  }
  // Only a swung door can separate two outside walkers this closely.
  // Avoid a direct dependency across the leaf. The two edges to that
  // same panel already give the order of all three sprites.
  function doorSide(n) {
    const p = n.foot;
    for (const leaf of leaves) {
      if (leaf.top >= n.bottom || leaf.bottom <= n.top || Math.abs(p.u - leaf.foot.u) > leaf.foot.du)
        continue;
      n.divider = pair(n, leaf) <= 0 ? -leaf.id : leaf.id;
      return;
    }
  }
  function earlier(a, b) {
    return (
      a.hard - b.hard || a.corner - b.corner || a.count - b.count || a.foot.v - b.foot.v || foremost(a, b)
    );
  }
  function sort() {
    if (leaves.length) for (const n of active) if (n.type === 'actor' && !n.room) doorSide(n);
    active.sort((a, b) => a.left - b.left || foremost(a, b));
    for (let i = 0; i < active.length; i++) {
      const a = active[i];
      for (let j = i + 1; j < active.length; j++) {
        const b = active[j];
        if (b.left >= a.right) break;
        if (b.top >= a.bottom || a.top >= b.bottom) continue;
        const p = a.foot,
          q = b.foot;
        const gap = Math.abs(p.u - q.u);
        let priority;
        if (a.type === 'actor' && b.type === 'actor') {
          if (a.divider && a.divider === -b.divider) continue;
          // A raised weapon, reaching arm or cast shadow extends beyond
          // the body. Do not let those margins reverse two closer torsos.
          // Across rooms the floor, wall and hinge decide. Feet alone
          // can place a visitor just inside in front of the exterior.
          // A third walker beyond the end of a leaf can bridge its two
          // sides. Keep the feet order there unless it forms a cycle
          // through a physical support (door -> A -> B -> C -> door).
          if (a.room !== b.room || gap > bodyOverlap) priority = fringe;
          else priority = a.divider === b.divider ? fixed : corner;
        } else if (a.room && a.room === b.room && a.plane !== b.plane) priority = fixed;
        else
          priority =
            gap <= (p.du || 0) + (q.du || 0) || overlapsCorner(a, b) || overlapsCorner(b, a)
              ? support
              : fringe;
        if (pair(a, b) <= 0) link(a, b, priority);
        else link(b, a, priority);
      }
    }
    for (const n of active) if (n.count === 0) ready.push(n);
    while (result.length < active.length) {
      let n = ready.pop();
      if (!n) {
        // Room layers and overlapping bodies form an acyclic subgraph
        // (monotonic plane, then feet and ID). Never discard these edges.
        // Among its free nodes, relax overhangs before physical supports.
        for (const candidate of active) {
          if (candidate.order !== -1 || candidate.fixed) continue;
          if (!n || earlier(candidate, n) < 0) n = candidate;
        }
      }
      n.order = result.length;
      result.push(n);
      for (let i = 0; i < n.next.length; i += 2) {
        const child = n.next[i];
        if (child.order !== -1) continue;
        const priority = n.next[i + 1];
        if (priority === fixed) child.fixed--;
        if (priority === support) child.hard--;
        if (priority === corner) child.corner--;
        if (--child.count === 0) ready.push(child);
      }
    }
    return result;
  }
  function reset() {
    clear();
    pool.length = 0;
  }
  return {clear, reset, add, sort, result};
}

// Bound the rendered extent separately from ground support. For example
// the crown of a tree is wide but the trunk determines its depth.
export function addLot(queue, l, r) {
  const f = footprint(l);
  const pad =
    l.model === 10
      ? 54
      : l.model === 15 || l.model === 16
        ? l.tone >= 4
          ? 55
          : l.model === 15
            ? 29
            : 13
        : l.model === 11
          ? 16
          : 11;
  const left = f.u - f.du - pad,
    right = f.u + f.du + pad;
  return queue.add('solid', l, f, r?.id, 50, left, l.v, right, l.v + l.height, 2);
}
export function addRoom(queue, r, art) {
  const f = footprint(r);
  queue.add('floor', r, f, r.id, 0, f.u - f.du - 4, art.v - 70, f.u + f.du + 4, art.v + f.dv * 2 + 6, -2);
  for (const i of art.parts) {
    const q = footprint(i);
    queue.add('fixture', i, q, r.id, 25, q.u - q.du - 4, i.v, q.u + q.du + 4, i.v + i.img.height);
  }
  for (const wall of r.faces) {
    const w = wall.side ? 0 : r.w,
      d = wall.side ? r.d : 0;
    const side = +wall.side;
    const shape = (wall.foot ??= span({}, r.x + r.w - w / 2, r.y + r.d - d / 2, w, 0, 0, d));
    queue.add(
      'wall',
      r,
      shape,
      r.id,
      45,
      shape.u - shape.du - 3,
      shape.v - shape.dv - 54,
      shape.u + shape.du + 3,
      shape.v + shape.dv + 5,
      1,
      side
    );
  }
}
// The sill is a line on the near wall. It remains one drawing through
// the full cutaway transition, even while the roof is fading.
export function addPane(queue, r) {
  const p = r.pane;
  const f = (p.foot ??= span({}, p.x, p.y, p.side ? 0 : glassWidth, p.side ? glassWidth : 0));
  queue.add('pane', r, f, r.id, 54, f.u - f.du - 3, f.v - f.dv - 58, f.u + f.du + 3, f.v + f.dv + 4, 3);
}
export function addDoor(queue, r) {
  if (!r.wood) return;
  const g = r.leaf;
  const f = (g.foot ??= span({}, g.x + g.dx * 0.5, g.y + g.dy * 0.5, g.dx, g.dy));
  queue.add('door', r, f, r.id, 56, f.u - f.du - 3, f.v - f.dv - 50, f.u + f.du + 3, f.v + f.dv + 3, 3);
}
export function addCar(queue, v) {
  const f = vehicleFoot(v);
  return queue.add('car', v, f, 0, 35, f.u - f.du - 4, f.v - f.dv - 47, f.u + f.du + 4, f.v + f.dv + 7);
}
export function addActor(queue, p, room) {
  const loot = p.kind === 'supply';
  const player = p.kind === 'player';
  // B139. Include prone hands and feet throughout the get-up phase.
  const low = p.pose === 2 || p.pose === 3 || (p.mode >= 11 && p.mode <= 13) || p.hp === 0;
  const rank = loot ? 10 : p.kind === 'relay' ? 15 : low ? 18 : player ? 40 : 30;
  const reach = p.gear >>> 12 || p.winding || p.move || p.pose === 1 || p.mode === 10;
  const w = loot ? 13 : low ? 36 : p.kind === 'relay' ? 19 : reach ? (player ? 30 : 24) : 16;
  return queue.add(
    'actor',
    p,
    p,
    room,
    rank,
    p.u - w,
    p.v - (loot ? 24 : 62),
    p.u + w,
    p.v + (low ? 20 : 12)
  );
}
