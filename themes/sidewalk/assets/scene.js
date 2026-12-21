// B102. Orthographic camera and depth ordering. No images or remote map tiles.
import {project, inverse, clamp, surface, shape, composite} from './projection.js';
import {terrain, haze} from './terrain.js';
import {building} from './buildings.js';
import {prop} from './props.js';
import {walker, leadMarker, paintContact} from './walker.js';
import {animateWalker, steerStrike, WALKER_HEIGHT} from './gait.js';
import {layoutOf, nearby, route, inFloor, acrossDoor} from './streets.js';
import {prepareInterior, drawInteriorFloor, drawCutWall} from './interior.js';
import {depthPass, depthAt, addLot, addRoom, addDoor, addPane, addCar, addActor} from './depth.js';
import {sightline, hitDoor, drawDoor, drawThreshold, advanceDoor} from './doors.js';
import {advanceCar, carShadow, coversCar, hitCar, drawCar, updateCar} from './vehicle.js';
import {createMinimap} from './minimap.js';
import {createSky} from './sky.js';
import {createAir} from './air.js';
import {streetShadows} from './shadows.js';
import {groundWeather} from './surfaces.js';
import {markCollapse} from './survival/infected.js';
import {paintWindow} from './survival/breach.js';
import {drawObject, nightGround, wash} from './lighting.js';

function object(lot) {
  const {model, w, d, x, y} = lot;
  const [u, v] = project(x, y);
  const pad = model === 10 || ((model === 15 || model === 16) && lot.tone >= 4) ? 68 : model === 15 ? 36 : 24;
  const top = model <= 7 ? 184 : model === 10 || model === 16 ? 136 : model === 15 ? 120 : 60;
  const left = Math.ceil(d * 16) + pad;
  const width = Math.ceil((w + d) * 16 + 2 * pad);
  const height = Math.ceil(top + (w + d) * 8 + 14);
  return {
    ...lot,
    left,
    top,
    width,
    height,
    u: Math.round(u - left),
    v: Math.round(v - top),
    X: x + w,
    Y: y + d,
    opacity: 1,
  };
}

// Create artwork only when that part of the map enters the viewport.
function sprite(lot) {
  const c = surface(lot.width, lot.height);
  c.translate(lot.left, lot.top);
  if (lot.model <= 7) building(c, lot);
  else prop(c, lot);
  return c.canvas;
}

function cables(lots) {
  const poles = lots.filter((l) => l.model === 16);
  const links = [];
  for (const a of poles)
    for (const axis of ['x', 'y']) {
      const opposite = axis === 'x' ? 'y' : 'x';
      const b = poles
        .filter((b) => Math.abs(b[opposite] - a[opposite]) < 0.25 && b[axis] > a[axis] + 1)
        .sort((r, s) => r[axis] - s[axis])[0];
      if (!b || b[axis] - a[axis] > 29) continue;
      links.push([project(a.x + 0.12, a.y + 0.12, 6.1), project(b.x + 0.12, b.y + 0.12, 6.1)]);
    }
  return links;
}

function drawLines(c, links, self) {
  // Clear a small area around the walker when there are wires overhead.
  const x = self.u,
    y = self.v - 24;
  const ink = c.createRadialGradient(x, y, 24, x, y, 85);
  ink.addColorStop(0, '#20273100');
  ink.addColorStop(1, '#202731ad');
  c.lineWidth = 0.85;
  c.strokeStyle = ink;
  for (const [[ax, ay], [bx, by]] of links) {
    const sag = Math.abs(bx - ax) * 0.095;
    for (const offset of [-9, 8]) {
      c.beginPath();
      c.moveTo(ax + offset, ay);
      c.quadraticCurveTo((ax + bx) / 2 + offset, (ay + by) / 2 + sag, bx + offset, by);
      c.stroke();
    }
  }
}

function mask(l) {
  const {width: w, height: h} = l.img;
  // Only read an object's pixels once, on the first overlap. Sample at 3px
  // intervals so a sprite's transparent margins never dim the whole building.
  const stride = Math.ceil(w / 3);
  if (!l.mask) {
    const data = l.img.getContext('2d').getImageData(0, 0, w, h).data;
    l.mask = new Uint8Array(stride * Math.ceil(h / 3));
    let k = 0;
    for (let j = 0; j < h; j += 3) for (let i = 0; i < w; i += 3) l.mask[k++] = data[(j * w + i) * 4 + 3];
  }
  return stride;
}

function covers(l, u, v, height, radius = 7) {
  const x = u - l.u,
    y = v - l.v;
  const {width: w, height: h} = l.img;
  if (x < -radius - 1 || y < 0 || x > w + radius + 1 || y > h + height + 4) return false;
  const stride = mask(l);
  const left = Math.max(0, Math.floor((x - radius) / 3));
  const right = Math.min(stride - 1, Math.ceil((x + radius) / 3));
  for (let j = Math.max(0, Math.floor((y - height) / 3)); j * 3 < Math.min(h, y - 3); j++) {
    for (let i = left; i <= right; i++) if (l.mask[j * stride + i] > 85) return true;
  }
  return false;
}

// These markers visualize the authoritative bounds, never change collision.
function exits(lots, extent) {
  const signs = [];
  for (const l of lots) {
    if (l.model === 31) {
      for (const x of [extent.x - 0.5, extent.x + extent.w + 0.3])
        signs.push({model: 24, x, y: l.y, w: 0.2, d: l.d});
    } else if (l.model === 32) {
      for (const y of [extent.y - 0.5, extent.y + extent.d + 0.3])
        signs.push({model: 24, x: l.x, y, w: l.w, d: 0.2});
    }
  }
  return signs;
}

// B103–B105, B136. Mark the point on the same floor as the feet.
// The amber line continues behind a tyre or a boot, never across a face.
function drawTarget(c, target, room, focus) {
  const p = target.kind === 'building' ? target.landing(room ? -0.19 : 0.29) : target;
  const [u, v] = project(p.x, p.y);
  const car = target.kind === 'vehicle';
  c.save();
  c.translate(u, v);
  c.lineWidth = 1.35;
  c.strokeStyle = '#ffe399';
  c.beginPath();
  if (car) {
    const {cos, sin, length, width} = target;
    const x = length / 2 + 0.19,
      y = width / 2 + 0.19;
    for (const [a, b] of [
      [-x, -y],
      [x, -y],
      [x, y],
      [-x, y],
    ])
      c.lineTo(...project(cos * a - sin * b, sin * a + cos * b));
    c.closePath();
  } else c.ellipse(0, 0, 15, 7.05, 0, 0, 2 * Math.PI);
  c.stroke();
  c.restore();
  if (room || (Math.abs(u - focus.u) <= 16 && Math.abs(v - focus.v) <= 24)) return null;
  return {u, v: v - (car ? 61 : 49)};
}

function targetArrow(c, {u, v}) {
  shape(
    c,
    '#ffda85',
    [
      [u - 5, v],
      [u + 5, v],
      [u, v + 6],
    ],
    '#302928',
    1.25
  );
}

function standing(p) {
  return p.kind === 'player' && p.hp && p.pose !== 2 && p.pose !== 3;
}

export function createScene(canvas, button, display, chat, field) {
  const c = canvas.getContext('2d', {alpha: false});
  const minimap = createMinimap(button);
  const sky = createSky(document.querySelector('#sky'));
  const air = createAir(document.querySelector('#air'));
  const surfaces = groundWeather();
  const shadows = streetShadows();
  let view, skyNow;
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  let floor,
    objects = [],
    lines = [],
    town,
    me,
    zoom = 1,
    last = 0,
    marker,
    hover;
  let camX = 0,
    camY = 0,
    viewX = 0,
    viewY = 0,
    scale = 1;
  let still = false,
    layout;
  const shelters = [];
  const layers = depthPass(),
    contacts = [];
  const people = new Map(),
    vehicles = new Map();
  const self = () => people.get(me);
  const room = () => town?.buildings.get(field.remains(self())?.room ?? self()?.room);
  const active = () => nearby(self(), town, vehicles);
  const size = () => {
    const w = canvas.clientWidth,
      h = canvas.clientHeight;
    const scale = clamp(Math.min(w / 1010, h / 430), 0.94, 1.69) * zoom;
    const width = Math.max(1, Math.round(w / scale));
    const height = Math.max(1, Math.round(h / scale));
    if (canvas.width === width && canvas.height === height) return;
    canvas.width = width;
    canvas.height = height;
    c.imageSmoothingEnabled = false;
  };
  size();

  function update(msg) {
    if (msg.type === 'welcome') {
      me = msg.id;
      layers.reset();
      people.clear();
      vehicles.clear();
      hover = marker = null;
      const records = msg.entities
        .filter((r) => r.kind === 'lot' || r.kind === 'building' || r.kind === 'fixture')
        .sort((a, b) => a.id - b.id);
      const signature = JSON.stringify(records);
      if (layout !== signature) {
        town = layoutOf(records);
        floor = terrain(town.lots);
        lines = cables(town.lots);
        const solid = town.lots.filter((l) => l.model < 30 && ![20, 21].includes(l.model));
        objects = solid.concat(exits(town.lots, town.extent)).map(object);
        layout = signature;
      } else
        for (const l of objects) {
          l.opacity = 1;
          l.cutaway = 0;
        }
    }
    const stamp = performance.now();
    for (const row of msg.entities) {
      if (row.kind === 'sky') sky.update(row, stamp);
      if (row.kind === 'vehicle') updateCar(vehicles, row, stamp);
      if (row.kind !== 'player') continue;
      const {id, x, y, vx, vy, room} = row;
      const p = people.get(id) ?? {id, kind: 'player', x: x / 100, y: y / 100, lookX: 0, lookY: 1};
      if (!row.hp && p.hp !== 0) markCollapse(p, stamp);
      if (row.hp && !p.hp) p.fellAt = undefined;
      // B126–B130. A pose transition is a physical constraint, not
      // a velocity estimate. Non-motion patches never restart a vault.
      if (p.pose !== row.pose || p.link !== row.link) {
        p.poseAt = stamp;
        if (row.pose && row.pose !== 6) {
          p.actAt = p.windingMove = p.move = 0;
          p.winding = false;
          p.strike = null;
        }
      }
      p.pose = row.pose;
      p.link = row.link;
      p.hp = row.hp;
      p.effort = row.effort;
      p.sprinting = !!(row.effort & 128);
      p.gear = row.gear;
      p.body = row.body;
      p.virus = row.virus;
      p.vials = row.vials;
      p.sneaking = !!(row.gear & 8);
      p.kills = row.kills;
      if (p.car) {
        p.gait = null;
        p.x = x / 100;
        p.y = y / 100;
      }
      const dx = vx || vy ? vx : x / 100 - (p.startX ?? p.x);
      const dy = vx || vy ? vy : y / 100 - (p.startY ?? p.y);
      if (dx || dy) {
        p.lookX = dx - dy;
        p.lookY = (dx + dy) / 2;
      }
      Object.assign(p, {room, startX: x / 100, startY: y / 100, vx: vx / 100, vy: vy / 100, stamp});
      people.set(id, p);
    }
    for (const id of msg.removed) people.delete(id);
    for (const p of people.values()) p.car = null;
    for (const car of vehicles.values()) {
      const driver = people.get(car.driver);
      if (driver) driver.car = car;
    }
    if (msg.type === 'welcome') {
      const p = self().car ?? self();
      [camX, camY] = project(p.x, p.y);
      scale = 1;
      last = 0;
    }
    // B111–B121. Floor loot and enemies have lifetimes separate from visitors.
    field.sync(msg, people, self(), vehicles, town, stamp);
    return people.size;
  }
  // B108. Cut the facade away in the same world. Only driving changes zoom.
  function camera(focus, follow, ease) {
    let x = focus.u,
      y = focus.v,
      targetScale = 1;
    if (focus.kind === 'vehicle') {
      targetScale = 0.94 - Math.abs(focus.speed) * 0.009;
      const [u, v] = project(focus.cos * focus.speed, focus.sin * focus.speed);
      x += u * 0.28;
      y += v * 0.28;
    }
    scale = ease(scale, targetScale, follow, 0.0007);
    camX = ease(camX, x, follow, 0.05);
    camY = ease(camY, y, follow, 0.05);
    const w = canvas.width / scale,
      h = canvas.height / scale;
    viewX = Math.round(w * 0.5 - camX);
    viewY = Math.round(h * 0.565 - camY);
    c.setTransform(scale, 0, 0, scale, scale * viewX, scale * viewY);
    return [w, h];
  }

  function roofAt(l, u, v) {
    if (!l.img || l.kind !== 'building' || l.opacity < 0.48 || l.cutaway > 0.45) return false;
    const x = Math.floor(u - l.u),
      y = Math.floor(v - l.v);
    if (x < 0 || y < 0 || x >= l.width || y >= l.height) return false;
    const stride = mask(l);
    return l.mask[Math.floor(y / 3) * stride + Math.floor(x / 3)] > 80;
  }
  // B136. Pick from the last painted frame, front to back. An enemy
  // behind a solid roof cannot steal a click from the building.
  function hit(u, v, aim = false) {
    if (self().car) return null;
    for (let i = layers.result.length - 1; i >= 0; i--) {
      const n = layers.result[i],
        o = n.item;
      if (u < n.left || u > n.right || v < n.top || v > n.bottom) continue;
      if (n.type === 'actor' && field.hit(o, u, v, aim)) return o;
      if (n.type === 'door' && hitDoor(o, u, v)) return aim ? null : o.gate;
      if (n.type === 'solid' && roofAt(o, u, v)) return aim ? null : town.buildings.get(o.id);
      if (n.type === 'car' && o.opacity > 0.62 && hitCar(o, u, v)) return aim ? null : o;
    }
    return null;
  }

  function locate(cx, cy, aim = false) {
    const bounds = canvas.getBoundingClientRect();
    const u = ((cx - bounds.left) * canvas.width) / bounds.width / scale - viewX;
    const v = ((cy - bounds.top) * canvas.height) / bounds.height / scale - viewY;
    const [a, b] = inverse(u, v);
    const l = town.extent;
    return {u, v, target: hit(u, v, aim), point: {x: clamp(a, l.x, l.x + l.w), y: clamp(b, l.y, l.y + l.d)}};
  }

  function draw(t) {
    const player = self();
    if (!floor || !player) return;
    const dt = last ? clamp((t - last) / 1000, 0, 0.1) : 0.1;
    last = t;
    const blend = 1 - Math.exp(-dt * 18);
    let animate = false;
    function ease(a, b, weight, tolerance) {
      if (Math.abs(b - a) < tolerance) return b;
      animate = true;
      return a + (b - a) * weight;
    }
    for (const p of people.values()) {
      if (p.car) continue;
      const crossing = p.pose === 4 || p.pose === 5;
      p.crossing = crossing ? clamp((t - p.poseAt) / (p.pose === 4 ? 1160 : 1380), 0, 1) : 0;
      const elapsed = crossing
        ? p.crossing * p.crossing * (3 - 2 * p.crossing)
        : clamp((t - p.stamp) / 1000, 0, 0.92);
      if ((p.vx || p.vy) && elapsed < 0.92) animate = true;
      const px = p.x,
        py = p.y;
      p.x = ease(p.x, p.startX + p.vx * elapsed, crossing ? 1 : blend, 0.003);
      p.y = ease(p.y, p.startY + p.vy * elapsed, crossing ? 1 : blend, 0.003);
      [p.u, p.v] = project(p.x, p.y);
      // B141. Align the body and weapon on the wind / impact clock.
      if (p.strike) steerStrike(p, t);
      if (animateWalker(p, dt, Math.hypot(p.x - px, p.y - py), still)) animate = true;
    }
    for (const v of vehicles.values()) if (advanceCar(v, t, ease, blend)) animate = true;
    const home = room(),
      focus = player.car ?? field.remains(player) ?? player;
    const follow = reduced.matches ? 1 : 1 - Math.exp(-dt * 9);
    const [W, H] = camera(focus, follow, ease);
    view = {x: -viewX, y: -viewY, w: W, h: H, scale};
    // B134. Same camera, actors and world coordinates across the threshold.
    shelters.length = 0;
    for (const r of town.buildings.values()) {
      r.revealed =
        r === home ||
        (!home &&
          (sightline(r, focus) || (focus.pose === 5 && focus.link === r.id && focus.crossing > 0.28)));
      if (r.revealed) shelters.push(r);
    }
    if (field.frame(t, dt, view, still, hover)) animate = true;
    skyNow = sky.sample(t);
    c.fillStyle = haze;
    c.fillRect(-viewX, -viewY, W, H);
    c.drawImage(floor, floor.width / 2 - viewX, floor.height / 2 - viewY, W, H, -viewX, -viewY, W, H);

    const visibleCars = [...vehicles.values()].filter(
      (v) => v.u + viewX >= -96 && v.v + viewY >= -96 && v.u + viewX < W + 96 && v.v + viewY < H + 96
    );
    // B109, B110. Ground effects are occluded in exactly the same way as the street.
    surfaces(c, town, people, vehicles, skyNow, view, t * 0.001);
    nightGround(c, objects, skyNow, view);
    const near = player.hp ? active() : null;
    const highlight = hover ?? near;
    const mark =
      (highlight?.kind === 'door' || highlight?.kind === 'building' || highlight?.kind === 'vehicle') &&
      !player.car &&
      (!home || hover);
    let arrow;
    function groundMarks() {
      if (mark) arrow = drawTarget(c, highlight, home, focus);
      if (marker && marker.until > t) {
        animate = true;
        const [u, v] = project(marker.x, marker.y);
        const sz = 9 + ((marker.until - t) % 440) / 90;
        c.globalAlpha = clamp((marker.until - t) / 240, 0, 1);
        shape(
          c,
          '#80ffe644',
          [
            [u - sz, v],
            [u, v - sz * 0.5],
            [u + sz, v],
            [u, v + sz * 0.5],
          ],
          '#87ffdd',
          1.5
        );
        c.globalAlpha = 1;
      }
    }
    // B136. Project all visible ground supports before painting. In
    // particular a door or a shelf never flushes a half-sorted actor list.
    layers.clear();
    let focusNode;
    const floors = [];
    for (const l of objects) {
      const x = l.u + viewX,
        y = l.v + viewY;
      if (x > W || y > H || x + l.width < 0 || y + l.height < 0) continue;
      if (l.kind === 'building') {
        const r = town.buildings.get(l.id);
        l.cutaway = ease(l.cutaway ?? 0, r.revealed ? 1 : 0, reduced.matches ? 1 : blend, 0.012);
        r.cutaway = l.cutaway;
        if (advanceDoor(r, t, reduced.matches)) animate = true;
        if (r.cutaway > 0) {
          floors.push(r);
          addRoom(layers, r, prepareInterior(r));
        }
        addDoor(layers, r);
        addPane(layers, r);
        if (l.cutaway === 1) {
          r.opacity = l.opacity = 1;
          continue;
        }
        addLot(layers, l, r);
      } else addLot(layers, l);
      l.img ??= sprite(l);
    }
    for (const v of visibleCars) {
      const node = addCar(layers, v);
      if (v === focus) focusNode = node;
    }
    let visitors = 0;
    function submit(p) {
      if (
        p.car ||
        p.pose === 7 ||
        p.u < view.x - 36 ||
        p.u > view.x + W + 36 ||
        p.v < view.y - 24 ||
        p.v > view.y + H + 76
      )
        return;
      // The wire room can change a few frames before/after the feet.
      // A distant observer sees the vault until the solid shell hides it.
      const crossing = p.mode === 8 ? p.focus : p.pose === 5 ? p.link : 0;
      const insideId = p.room || crossing;
      const indoors = insideId && town.buildings.get(insideId);
      let room = 0;
      if (indoors && inFloor(indoors, p)) {
        if (!indoors.revealed && !indoors.cutaway && !crossing) return;
        room = indoors.id;
      } else {
        for (const r of floors)
          // B136. On the exact front edge prefer the wire side. Decimal
          // centimetres can differ by an ulp from the computed endpoint.
          if (inFloor(r, p) && p.x < r.x + r.w - 1e-9 && p.y < r.y + r.d - 1e-9) {
            room = r.id;
            break;
          }
      }
      const node = addActor(layers, p, room);
      if (p === focus) focusNode = node;
      if (p.kind === 'player') visitors++;
    }
    for (const p of people.values()) submit(p);
    for (const p of field.visible) submit(p);
    const crowded = visitors > 18;
    // B142. Cast onto the street before room floors and the depth pass.
    const ordered = layers.sort();
    shadows(c, objects, visibleCars, ordered, skyNow, view, t, reduced.matches, crowded);
    for (const v of visibleCars) carShadow(c, v, skyNow);
    if (!home) groundMarks();
    contacts.length = 0;
    for (const node of ordered) {
      const l = node.item;
      const nearer = focusNode && node.order > focusNode.order;
      switch (node.type) {
        case 'actor':
          c.save();
          c.translate(Math.round(l.u), Math.round(l.v));
          if (standing(l)) {
            const hit = walker(c, l, t, l.id === me, still, reduced.matches, crowded);
            if (hit) contacts.push(hit);
          } else {
            field.paint(c, l, t, reduced.matches);
            // B140. A nearer body can cover the far attacker's boots.
            // Repaint only their contact and preserve every wall and
            // passer-by in the normal draw order.
            if (contacts.length && l.kind === 'infected' && (!l.hp || (l.mode >= 11 && l.mode <= 13)))
              for (const hit of contacts)
                if (hit.id === l.id && acrossDoor(town, hit.p, l)) paintContact(c, hit, l);
          }
          c.restore();
          break;
        case 'car': {
          const covered = nearer && !player.car && coversCar(l, focus);
          l.opacity = ease(l.opacity ?? 1, covered ? 0.48 : 1, blend, 0.008);
          composite(c, node.foot, l.opacity, drawCar, l, l.driver === me, skyNow);
          break;
        }
        case 'floor':
          drawInteriorFloor(c, l);
          drawThreshold(c, l, l.cutaway);
          if (l === home) groundMarks();
          break;
        case 'fixture': {
          const covered =
            nearer &&
            node.room === focusNode.room &&
            covers(l, Math.round(focus.u), Math.round(focus.v), WALKER_HEIGHT, 6);
          c.globalAlpha = l.opacity = ease(l.opacity ?? 1, covered ? 0.39 : 1, blend, 0.008);
          c.drawImage(l.img, l.u, l.v);
          c.globalAlpha = 1;
          break;
        }
        case 'wall': {
          c.globalAlpha = l.cutaway;
          drawCutWall(c, l, node.part);
          c.globalAlpha = 1;
          break;
        }
        case 'pane': {
          const p = l.pane;
          const shade = nearer && Math.abs(focus.u - p.u) < 21 && focus.v > p.v - 43 && focus.v < p.v + 10;
          p.opacity = ease(p.opacity ?? 1, shade ? 0.46 : 1, blend, 0.008);
          const alpha = (1 - l.cutaway) * l.opacity + l.cutaway * p.opacity;
          composite(c, node.foot, alpha, paintWindow, l, skyNow, t, l.cutaway, reduced.matches);
          break;
        }
        case 'door': {
          const f = node.foot;
          const shade =
            nearer &&
            Math.abs(focus.u - f.u) < f.du + 8 &&
            focus.v > f.v - f.dv - 44 &&
            focus.v < f.v + f.dv + 3;
          l.doorOpacity = ease(l.doorOpacity ?? 1, shade ? 0.42 : 1, blend, 0.008);
          const alpha = (1 - l.cutaway) * l.opacity + l.cutaway * l.doorOpacity;
          composite(c, f, alpha, drawDoor, l, skyNow.night * (1 - l.cutaway));
          break;
        }
        case 'solid': {
          const r = l.kind === 'building' && town.buildings.get(l.id);
          const fade =
            l.id !== home?.id &&
            ((nearer &&
              covers(
                l,
                Math.round(focus.u),
                Math.round(focus.v),
                player.car ? 50 : WALKER_HEIGHT + 3,
                player.car ? focus.foot.du * 0.78 : !r && player.gear >>> 12 ? 23 : 7
              )) ||
              (!r &&
                home?.pane &&
                depthAt(node.foot, home.pane.u) > home.pane.v &&
                covers(l, home.pane.u, home.pane.v, 55, 19)));
          l.opacity = ease(l.opacity, fade ? 0.24 : 1, blend, 0.008);
          c.globalAlpha = l.opacity * (1 - (l.cutaway ?? 0));
          drawObject(c, l, skyNow);
          if (r) {
            r.opacity = l.opacity;
            if (!l.cutaway) drawThreshold(c, r, 0);
          }
          c.globalAlpha = 1;
          break;
        }
      }
    }
    drawLines(c, lines, focus);
    wash(c, skyNow, view);
    if (field.effects(c, t, player, view, reduced.matches)) animate = true;
    if (arrow) targetArrow(c, arrow);
    if (focusNode && focus === player && standing(player)) leadMarker(c, player);

    chat.paint(c, people, canvas.clientWidth, canvas.clientHeight, t, home);
    display(player, home, near, hover);
    minimap(town, people, vehicles, player, focus, home, field);
    return animate;
  }

  function choose(target, point, guide = false) {
    if (!self().hp || self().pose || (!target && !point)) return null;
    if (!self().car && target?.driver) return {occupied: true};
    // B120. At a door, rendering still interpolates from the street for
    // a few frames. Plan the next leg from the confirmed landing instead.
    const player = self();
    const start =
      guide && !player.vx && !player.vy
        ? {x: player.startX, y: player.startY, room: player.room, car: player.car}
        : player;
    const result =
      target && target.kind !== 'building' && target.kind !== 'vehicle' && target.kind !== 'door'
        ? field.plan(target, (goal) => route(town, start, vehicles, null, goal), guide)
        : route(town, start, vehicles, target, point);
    const final = result?.steps?.at(-1);
    marker = final ? {...final, until: performance.now() + 1400} : null;
    return result;
  }
  return {
    update,
    draw,
    // B109. The next label change can fall between idle lighting updates.
    // B133. Only a visible patrol needs the intermediate street frames.
    get idleInterval() {
      return field.roaming && !reduced.matches ? 75 : 1000;
    },
    get nextClock() {
      return skyNow.nextClock;
    },
    paintAir(t) {
      if (!view || !skyNow) return false;
      // B110. Keep particles falling on the browser clock across forecast
      // changes. Reduced motion suppresses lightning, not precipitation.
      const age = skyNow.age + Math.max(0, t - last) * 0.001;
      air(view, {...skyNow, age}, shelters, reduced.matches, t * 0.001);
      return !still && (skyNow.flakes > 0 || skyNow.showers > 0);
    },
    resize: size,
    get ready() {
      return people.has(me);
    },
    get player() {
      return self();
    },
    scale(change) {
      const old = zoom;
      zoom = clamp(Math.round((zoom + change) * 100) / 100, 0.72, 1.9);
      if (old !== zoom) size();
      return zoom;
    },
    highlight(clientX, clientY) {
      const next = clientX == null ? null : locate(clientX, clientY).target;
      if (hover === next) return false;
      hover = next;
      canvas.style.cursor = next ? 'pointer' : '';
      return true;
    },
    nearDoor() {
      const near = active();
      return near?.kind === 'building' ? near : null;
    },
    plan(cx, cy) {
      const {target, point} = cx == null ? {target: active()} : locate(cx, cy);
      return choose(target, point);
    },
    planTo(target) {
      return choose(target, null, true);
    },
    aim(cx, cy) {
      return locate(cx, cy, true).target;
    },
    recenter() {
      [camX, camY] = project(self().x, self().y);
    },
    clear() {
      hover = marker = null;
      canvas.style.cursor = '';
    },
    stop() {
      for (const p of people.values()) {
        p.startX = p.x;
        p.startY = p.y;
        p.vx = p.vy = 0;
      }
      for (const v of vehicles.values()) {
        v.startX = v.x;
        v.startY = v.y;
        v.heading = v.angle;
        v.speed = v.turn = 0;
      }
      still = true;
    },
    resume() {
      still = false;
    },
  };
}
