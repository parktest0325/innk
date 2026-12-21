// Run with tools/test_depth.py in the disposable site's browser.
async function testDepth([screenshots, seed, packed]) {
  const {addActor, addCar, depthPass} = await import('/assets/depth.js');
  const {doorWidth, doorHeight, glassTop, glassWidth} = await import('/assets/facade.js');
  const {hitDoor} = await import('/assets/doors.js');
  const {project} = await import('/assets/projection.js');
  const {player, people, me, field, town, sky, draw, canvas, c, objects, vehicles, layers, lock, hit} =
    window.renderLab;
  const checks = [],
    captures = {};
  function check(ok, message) {
    if (!ok) throw Error(message);
  }
  const close = (a, b) => Math.abs(a - b) < 0.0001;
  const name = (r) => r.name + ' #' + r.block;
  const buildings = [...town.buildings.values()];
  const mart = buildings.find((r) => r.model === 1);
  check(buildings.length === 35, 'B135 incomplete map');
  let windows = 0,
    bays = 0;
  // B135. Convert every elevation back to the wire coordinates, including
  // the mirrored right-hand face. Test the actual bounds, not just centres.
  for (const r of buildings) {
    check(r.faces.filter((f) => f.gate !== null).length === 1, name(r) + ' duplicate door');
    check(r.faces.filter((f) => f.paneAt !== null).length === 1, name(r) + ' duplicate pane');
    for (const f of r.faces) {
      const coords = (s) => (f.side ? [r.x + r.w, r.y + r.d - s] : [r.x + s, r.y + r.d]);
      const areas = [];
      function reserve(id, a, b, z, h) {
        check(
          a >= -0.001 && b <= f.length + 0.001 && b > a && z >= 0 && z + h <= f.h + 0.001,
          name(r) + ' outside ' + id + ' ' + [a, b, z, h]
        );
        for (const q of areas) {
          const dx = Math.min(q.b, b) - Math.max(q.a, a);
          const dy = Math.min(q.z + q.h, z + h) - Math.max(q.z, z);
          check(
            dx < 0.001 || dy < 0.001,
            name(r) + ' overlap ' + q.id + ' with ' + id + ' ' + [a, b, z, h, dx, dy]
          );
        }
        areas.push({id, a, b, z, h});
      }
      for (const [id, d, pt] of [
        ['door', f.gate, r.gate],
        ['pane', f.paneAt, r.pane],
      ]) {
        if (d === null) continue;
        const [x, y] = coords(d);
        check(close(pt.x, x) && close(pt.y, y), name(r) + ' ' + id + ' moved');
        const w = (id === 'door' ? doorWidth(r.model) : glassWidth) / 2;
        reserve(id, d - w, d + w, 0, id === 'door' ? doorHeight(r.model) : glassTop);
      }
      if (f.mailbox) reserve('address', 2.05, 2.92, 0.42, 1.86);
      if (f.drinks) reserve('cooler', 3.27, 5.16, 0, 1.84);
      if (f.unit) reserve('AC', 0.46, 1.28, 2.27, 0.85);
      for (const p of f.windows) {
        reserve('window', p.x - 0.09, p.x + p.w + 0.09, f.h - p.y - p.h - 0.1, p.h + 0.2);
        windows++;
      }
      for (const p of f.bays) {
        reserve('shop', p.x, p.x + p.w, 0, 2.28);
        bays++;
      }
    }
  }
  check(windows > 100 && bays > 8, 'B135 missing decoration');
  checks.push(
    'B135: 35 doors, 35 panes, ' + windows + ' other windows and ' + bays + ' shop bays on 70 walls'
  );
  // B136. Sample both long and short edges at different orientations.
  // Move off each side of the enclosure along its outward normal. Its
  // dot product with the view direction determines which side faces us.
  const q = depthPass();
  const car = {kind: 'vehicle', id: 7, x: 0, y: 0, length: 4.6, width: 2.1};
  let samples = 0,
    counter = 0;
  for (let step = 0; step < 32; step++) {
    const cos = Math.cos((step * Math.PI) / 16),
      sin = Math.sin((step * Math.PI) / 16);
    Object.assign(car, {cos, sin});
    for (const [dx, dy] of [
      [1, 0],
      [0, 1],
      [-1, 0],
      [0, -1],
    ])
      for (const t of [-0.9, -0.6, 0, 0.6, 0.9]) {
        const a = dx * 2.63 + t * dy,
          b = dy * 1.38 + t * dx * 2.3;
        const [u, v] = project(a * cos - b * sin, a * sin + b * cos);
        const toward = dx * (cos + sin) + dy * (cos - sin);
        q.clear();
        const body = addCar(q, car);
        if (Math.abs(u) >= body.foot.du || Math.abs(toward) < 0.001) continue;
        const person = addActor(q, {u, v, kind: 'infected', id: 1}, 0);
        q.sort();
        check(person.order > body.order === toward > 0, 'car edge ' + [step, dx, dy, t, u, v]);
        if (v * toward < 0) counter++;
        samples++;
      }
  }
  check(samples > 200 && counter > 0, 'B136 no off-centre cases');
  checks.push(
    'B136: ' + samples + ' vehicle edge cases, including ' + counter + ' where centre order is reversed'
  );
  // An exact tie should be deterministic even if snapshots arrive in
  // different orders. All 100 actors overlap at least one other pair.
  const crowd = Array.from({length: 100}, (_, i) => ({
    kind: i % 3 ? 'player' : 'infected',
    id: 10 + i,
    u: i % 6,
    v: (i % 32) * 0.92 + (i % 2) * 0.05,
    hp: 30,
  }));
  function pack(actors) {
    q.clear();
    for (const p of actors) addActor(q, p, 0);
    const rows = q.sort();
    for (let i = 1; i < rows.length; i++)
      check(Math.round(rows[i - 1].item.v) <= Math.round(rows[i].item.v), 'flipped feet ' + i);
    return rows.map((n) => n.id).join(',');
  }
  check(pack(crowd) === pack(crowd.reverse()), 'same row changed with insertion order');
  checks.push('B136: 100 bodies, reversed insertion, whole pixel ties and stable IDs');
  // Never round the individual feet before comparing their depth.
  // A 0.18px separation with parallel motion used to change the winner
  // twice per pixel, every time one heel crossed a raster boundary.
  for (let i = 0; i < 120; i++) {
    const v = i / 17;
    q.clear();
    const a = addActor(q, {kind: 'player', id: 8, u: 3, v}, 0);
    const b = addActor(q, {kind: 'player', id: 2, u: 7, v: v + 0.18}, 0);
    q.sort();
    check(a.order < b.order, 'parallel visitors changed order ' + i);
  }
  checks.push('B136: 120 fractional steps with a constant difference in depth');
  // Compare the projected cabin and bonnet with real painted silhouettes.
  // Skip the small empty spaces below the chassis between the wheels.
  const {drawCar, hitCar} = await import('/assets/vehicle.js');
  const {vehicleFoot} = await import('/assets/depth.js');
  const probe = document.createElement('canvas');
  probe.width = 160;
  probe.height = 144;
  const tile = probe.getContext('2d', {willReadFrequently: true});
  let outlines = 0;
  for (const model of [13, 14]) {
    const sample = [...vehicles.values()].find((v) => v.model === model);
    check(sample, 'no vehicle ' + model);
    for (let i = 0; i < 72; i++) {
      const turn = (i * Math.PI) / 36;
      const v = {...sample, x: 0, y: 0, u: 80, v: 86, foot: null, cos: Math.cos(turn), sin: Math.sin(turn)};
      vehicleFoot(v);
      tile.clearRect(0, 0, 160, 144);
      drawCar(tile, v, false, {night: 0, lights: 0, cover: 0});
      const data = tile.getImageData(0, 0, 160, 144).data;
      for (let x = 5; x < 155; x += 3) {
        let top = 0;
        while (top < 144 && data[(x + top * 160) * 4 + 3] < 128) top++;
        if (top >= 143) continue;
        check(hitCar(v, x + 0.5, top + 2.5), 'car missed visible panel ' + [model, i, x, top]);
        // A steep outline can span several rows inside one antialiased
        // pixel. The pick boundary must stay within its actual 2D rim.
        let limit = 0;
        while (limit < 144 && !hitCar(v, x + 0.5, limit + 0.5)) limit++;
        let covered = false;
        for (let k = x - 1; k <= x + 1; k++)
          for (let j = limit; j <= limit + 2; j++) covered ||= data[(k + j * 160) * 4 + 3] > 20;
        check(covered, 'outside painted rim ' + [model, i, x, top, limit]);
        outlines++;
      }
    }
  }
  checks.push('B136: ' + outlines + ' visible roof and bonnet columns on two car models at 72 angles');
  // Drive the real scene for the rest of this synchronous browser task.
  // Keep sky, interpolation time and the camera fixed for pixel comparisons.
  const van = vehicles.values().next().value;
  const z0 = field.visible.find((z) => z.kind === 'infected');
  const loot = field.visible.find((z) => z.kind === 'supply');
  const actors = [];
  const pin = (p, x, y, room = 0) => {
    const [u, v] = project(x, y);
    return Object.assign(p, {x, y, startX: x, startY: y, u, v, vx: 0, vy: 0, room, stamp: now});
  };
  const position = (x, y, r = 0) => pin(player, x, y, r);
  const remote = (id, x, y, r = 0) => {
    const p = pin({...player, id, gait: undefined, lookX: 1, lookY: 0}, x, y, r);
    people.set(id, p);
    return p;
  };
  const biters = (id, x, y, r = 0) => {
    const z = pin({...z0, id, mode: 0, breed: 1, focus: 0, roaming: false}, x, y, r);
    actors.push(z);
    return z;
  };
  function reset() {
    actors.length = 0;
    vehicles.clear();
    people.clear();
    people.set(me, player);
    for (const r of buildings) {
      r.open = false;
      r.changed = -Infinity;
    }
    position(0, 0);
  }
  function putCar(angle = 0) {
    pin(van, 0, 0);
    Object.assign(van, {angle, heading: angle, turn: 0, speed: 0, opacity: 1});
    vehicles.set(van.id, van);
  }
  function advance(frames = 1) {
    for (let i = 0; i < frames; i++) {
      lock(player);
      draw((now += 100));
    }
  }
  function node(item, type) {
    const n = layers.result.find((n) => n.item === item && (!type || n.type === type));
    check(n, 'missing ' + (type || item?.kind) + ' ' + item?.id);
    return n;
  }
  function order(item, type) {
    return node(item, type).order;
  }
  function grab(title, pt, width = 256, height = 168, up = 25) {
    if (!screenshots) return;
    const [u, v] = project(pt.x, pt.y);
    const ctx = document.createElement('canvas').getContext('2d');
    ctx.canvas.width = width * 2;
    ctx.canvas.height = height * 2;
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(
      canvas,
      Math.round(u - renderLab.view.x - width / 2),
      Math.round(v - renderLab.view.y - height / 2 - up),
      width,
      height,
      0,
      0,
      ctx.canvas.width,
      ctx.canvas.height
    );
    captures[title] = ctx.canvas.toDataURL();
  }
  let now = performance.now() + 20;
  const sun = {
    ...sky.sample(now),
    lights: 0,
    night: 0,
    grey: 0,
    amber: 0,
    rain: 0,
    snow: 0,
    wet: 0,
    cover: 0,
    flash: 0,
  };
  sky.sample = () => sun;
  field.frame = () => {
    field.visible.length = 0;
    field.visible.push(...actors);
    return false;
  };
  field.effects = () => false;
  reset();
  const a = biters(201, 0.22, 0.21);
  const b = biters(202, -0.26, -0.22);
  const item = pin({...loot, id: 203, kind: 'supply', item: 2, amount: 1}, 0, 0);
  actors.push(item);
  advance(6);
  check(order(a) > order(player) && order(player) > order(b) && order(item) < order(player), 'actor sorting');
  check(hit(0, -13) === a && hit(0, -13, true) === a, 'front zombie must win');
  actors.reverse();
  pin(b, 0.4, 0.4);
  advance();
  check(hit(0, -13) === b && hit(0, -13, true) === b, 'pointer did not follow new order');
  const friend = remote(89, 0.66, 0.66);
  advance();
  check(order(friend) > order(b) && hit(0, -13, true) === friend, 'aim missed front visitor');
  grab('actors', player);
  // B139, B140. Click actual projected body parts on the street, at
  // several stages of the fall and rise. The upright head box must clear.
  const {fallPose} = await import('/assets/survival/fall.js');
  const {STOMP, SLAM, contactMs} = await import('/assets/combat.js');
  let picks = 0;
  for (let dir = 0; dir < 16; dir++) {
    const theta = (dir * Math.PI) / 8;
    reset();
    const z = biters(515, 1, -1);
    Object.assign(z, {lookX: Math.cos(theta), lookY: 0.5 * Math.sin(theta)});
    for (const [mode, age] of [
      [11, 230],
      [11, 700],
      [12, 160],
      [12, 675],
      [12, 1080],
    ]) {
      z.mode = mode;
      z.since = now + 100 - age;
      advance();
      const f = fallPose(z, now);
      for (const joint of [f.head, f.hip, f.near.foot, f.back.toe, f.near.wrist]) {
        const [x, y] = f.at(joint);
        check(hit(z.u + x, z.v + y, true) === z, 'floor part missed ' + [dir, mode, age, x, y]);
        picks++;
      }
      if (mode === 11 && age === 700) check(hit(z.u, z.v - 28, true) !== z, 'picked air above ankle');
    }
  }
  checks.push('B139: ' + picks + ' projected body hits from 16 bearings and 5 floor phases');
  for (const move of [STOMP, SLAM]) {
    reset();
    const z = biters(221, 0.86, 0.86);
    Object.assign(z, {lookX: 0, lookY: -1, mode: 11, since: now - 800});
    Object.assign(player, {
      gait: null,
      move,
      gear: move === SLAM ? 4096 : 0,
      lookX: 0,
      lookY: 1,
      swingTarget: z.id,
      swingDistance: Math.hypot(z.x, z.y),
      actAt: now + 100 - contactMs[move],
    });
    advance();
    check(order(z) > order(player), 'lost lower body foreground');
    grab(move === SLAM ? 'downward' : 'stomp', player);
  }
  Object.assign(player, {gait: null, move: 0, gear: 0, swingTarget: null, lookX: 0, lookY: 1});
  // With all four images aligned we can identify the true area of
  // intersection. Whose pixels survived when both sprites were present?
  function overlap(x, y, front) {
    reset();
    position(4, 4);
    function frame() {
      lock(player);
      draw(now);
      const [u, v] = project(x, y);
      return c.getImageData(
        Math.round(u - renderLab.view.x) - 14,
        Math.round(v - renderLab.view.y) - 42,
        28,
        45
      ).data;
    }
    advance(6);
    const empty = frame();
    const z = biters(303, x, y);
    const one = frame();
    actors.pop();
    putCar();
    const two = frame();
    actors.push(z);
    const both = frame();
    const diff = (a, b, i) =>
      Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2]);
    let area = 0,
      good = 0;
    for (let i = 0; i < both.length; i += 4) {
      if (diff(one, empty, i) < 55 || diff(two, empty, i) < 55 || diff(one, two, i) < 45) continue;
      area++;
      if (diff(front ? one : two, both, i) < diff(front ? two : one, both, i)) good++;
    }
    check(area > 12 && good / area > 0.73, 'covered pixels ' + [x, y, front, good, area]);
    check(order(z) > order(van) === front, 'van order');
    const selected = hit(z.u, z.v - 10);
    check(selected === (front ? z : van), 'picked ' + selected?.kind + ' at van ' + front);
    check(hit(z.u, z.v - 10, true) === (front ? z : null), 'aim through van');
    return [good, area];
  }
  const rear = overlap(1.55, -1.38, false),
    front = overlap(-1.55, 1.38, true);
  remote(83, 1.55, -1.38);
  advance();
  grab('bumper', van);
  checks.push(
    'B136: rear ' +
      rear.join('/') +
      ', front ' +
      front.join('/') +
      ' intersection pixels and matching click/aim'
  );
  // Real intersections where invisible margins of unrelated props
  // used to take the nearer person out of the candidate list first.
  for (const [ax, ay, bx, by] of [
    [-1.25, -1.125, -0.9375, -0.8125],
    [1.1875, 1.3125, 1.5, 1.625],
    [-1.25, -2.625, -0.9375, -2.3125],
    [-3.375, 6.25, -3.0625, 6.5625],
    [-4.5625, -14.6875, -4.25, -14.375],
    [-7.375, -25, -7.0625, -24.6875],
    [-25.0625, -6.9375, -24.75, -6.625],
    [-5.4375, 5.6875, -5.25, 6.125],
    [-16.125, -5.75, -15.6875, -5.5625],
    [-18.0625, -6.4375, -17.625, -6.25],
    [-20.375, -10.5, -20.1875, -10.0625],
  ]) {
    reset();
    position(bx, by);
    const other = remote(81, ax, ay);
    advance(2);
    check(order(player) > order(other), 'intersection ' + [bx, by]);
    pin(other, bx, by);
    position(ax, ay);
    advance();
    check(order(player) < order(other), 'visitor coming forward ' + [bx, by]);
    people.delete(other.id);
    const z = biters(513, bx, by);
    advance();
    check(order(player) < order(z), 'zombie ahead ' + [bx, by]);
    pin(z, ax, ay);
    position(bx, by);
    advance();
    check(order(player) > order(z), 'zombie behind ' + [bx, by]);
  }
  checks.push('B136: correct in both directions at 11 street positions for visitors and zombies');
  // A closed facade must cover exterior zombies behind the building,
  // skip unseen interior visitors, and retain the one real pane.
  reset();
  const r = mart;
  const shell = objects.find((l) => l.id === r.id);
  const p = r.pane;
  const behind = biters(405, r.x + 3, r.y - 0.53);
  const outside = biters(406, p.x + 0.57, p.y);
  const visitor = remote(91, r.x + 2, r.y + 3, r.id);
  const centre = {x: r.x + r.w * 0.5, y: r.y + r.d * 0.5};
  position(p.x + 2.5, p.y + 1);
  advance(8);
  check(
    order(behind) < order(shell) && order(shell) < order(r, 'pane') && order(r, 'pane') < order(outside),
    'wall and pane'
  );
  check(!layers.result.some((n) => n.item === visitor), 'visitor visible through a solid roof');
  check(
    hit(behind.u, behind.v - 17) === r && !hit(behind.u, behind.v - 17, true),
    'back zombie stole roof click'
  );
  check(hit(outside.u, outside.v - 17) === outside, 'visible zombie not clickable');
  grab('outside', centre, 318, 244, 48);
  Object.assign(sun, {night: 1, lights: 1});
  advance();
  grab('night', centre, 318, 244, 48);
  Object.assign(sun, {night: 0, lights: 0});
  position(p.x - 0.57, p.y, r.id);
  for (let i = 0; i < 6; i++) {
    advance();
    check(
      layers.result.filter((n) => n.item === r && n.type === 'pane').length === 1,
      'pane duplicated in cutaway'
    );
    check(order(player) < order(r, 'pane') && order(r, 'pane') < order(outside), 'wrong side of glass');
    check(order(r, 'floor') < order(visitor), 'floor covers visitor');
  }
  check(!layers.result.some((n) => n.item === shell), 'roof still visible while inside');
  const pane = node(r, 'pane').foot;
  check(close(p.u, pane.u) && close(p.v, pane.v), 'pane moved on transition');
  grab('inside', centre, 318, 224, 22);
  const solid = p.strength;
  for (const strength of [1, 0, solid]) {
    p.strength = strength;
    advance();
    check(node(r, 'pane').foot === pane, 'fracture moved window');
    if (!strength) grab('broken', centre, 318, 224, 22);
  }
  // At the shelf and the gate the sorting column is the column of the
  // actor. An outside shoulder can cross a jamb without the feet doing so.
  const shelf = r.art.parts.find((i) => i.model === 1 && i.d > 3 && i.w >= 1);
  const x = shelf.x + shelf.w / 2,
    y = shelf.y + shelf.d / 2;
  position(x - 0.93, y - 0.93, r.id);
  pin(visitor, x + 0.93, y + 0.93, r.id);
  advance(6);
  check(order(player) < order(shelf) && order(shelf) < order(visitor), 'shelf front and rear');
  grab('shelf', centre, 318, 224, 22);
  check(shelf.opacity < 0.5, 'shelf hid player');
  pin(visitor, x - 0.93, y - 0.93, r.id);
  position(x + 0.93, y + 0.93, r.id);
  advance(6);
  check(
    order(visitor) < order(shelf) && order(shelf) < order(player) && shelf.opacity === 1,
    'shelf crossing'
  );
  reset();
  for (const room of [mart, buildings.find((o) => o.side)]) {
    room.open = true;
    room.from = 0;
    room.changed = now;
    const pt = room.landing(2.41);
    position(pt.x, pt.y);
    let last = -1;
    for (let i = 1; i <= 4; i++) {
      now = room.changed + i * 80;
      lock(player);
      draw(now);
      const g = room.leaf,
        f = node(room, 'door').foot;
      check(
        close(g.u + (g.width * g.du) / 2, f.u) && close(g.v + (g.width * g.dv) / 2, f.v),
        'door origin drift'
      );
      check(hitDoor(room, f.u, f.v - 18), 'leaf miss at ' + room.angle);
      check(room.angle > last, 'stalled hinge');
      last = room.angle;
    }
    advance(6);
    const f = node(room, 'door').foot;
    check(hit(f.u, f.v - 18) === room.gate, 'open door click');
    const inside = room.landing(-0.61),
      outside = room.landing(0.61);
    const top = remote(103, inside.x, inside.y, room.id);
    const bottom = biters(401, outside.x, outside.y);
    advance();
    check(order(top) < order(bottom), 'two sides of the threshold');
    grab('gate-' + room.model, room.gate);
    reset();
  }
  checks.push('B135, B136: cutaway, damage, opaque roof, shelf, both hinges and actors across the threshold');
  // When the observer is far enough away to see an opaque roof, an
  // incoming infected still carries room=0 until the server lands it.
  reset();
  position(p.x + 4, p.y + 2);
  const crossing = biters(708, p.x + 0.37, p.y);
  crossing.mode = 8;
  crossing.focus = r.id;
  crossing.crossing = 0.31;
  advance(8);
  check(order(crossing) > order(r, 'pane'), 'climber hidden before reaching pane');
  pin(crossing, p.x - 0.32, p.y);
  crossing.crossing = 0.74;
  advance();
  check(order(crossing) < order(shell), 'climber over opaque shell');
  check(hit(crossing.u, crossing.v - 18) !== crossing, 'climber behind glass stole pointer');
  // The same rule works in reverse while room still has its old value.
  pin(crossing, p.x + 0.37, p.y, r.id);
  advance();
  check(order(crossing) > order(r, 'pane'), 'climber still hidden after exit');
  const fence = objects.find((o) => o.model === 12 && Math.abs(o.x - 6.3) < 0.01);
  const fx = fence.x + fence.w * 0.5,
    fy = fence.y + fence.d * 0.5;
  reset();
  position(fx - 2, fy + 2);
  const jumper = remote(701, fx, fy - 0.36);
  jumper.pose = 4;
  jumper.poseAt = now - 400;
  const hungry = biters(702, fx + 0.67, fy + 0.36);
  hungry.mode = 9;
  hungry.crossing = 0.56;
  advance();
  check(order(jumper) < order(fence) && order(fence) < order(hungry), 'vault layering');
  pin(jumper, fx, fy + 0.36);
  pin(hungry, fx + 0.67, fy - 0.36);
  advance();
  check(order(jumper) > order(fence) && order(fence) > order(hungry), 'fence crossing');
  grab('low-wall', jumper);
  checks.push('B136: remote window vault behind a solid roof and reverse low-wall crossings');
  // Stand just either side of the front wall of every building. The
  // frame before, during and after a vault must contain one survivor.
  let doors = 0;
  for (const r of buildings) {
    const p = r.pane;
    const move = (d, room) => position(p.x + (p.side ? d : 0), p.y + (p.side ? 0 : d), room);
    move(0.54, 0);
    advance(5);
    check(order(player) > order(r, 'pane'), name(r) + ' facade covered player outside');
    player.pose = 5;
    player.link = r.id;
    player.poseAt = now;
    for (let frame = 1; frame <= 13; frame++) {
      const d = 0.54 - frame * 0.084;
      move(d, d < 0 ? r.id : 0);
      advance();
      check(layers.result.filter((n) => n.item === player).length === 1, name(r) + ' vault lost body');
      if (Math.abs(d) > 0.03) check(order(player) > order(r, 'pane') === d > 0, name(r) + ' vault side ' + d);
    }
    player.pose = 0;
    player.link = 0;
    move(-0.54, r.id);
    advance(3);
    check(order(player) < order(r, 'pane'), name(r) + ' wall behind indoor player');
    const g = node(r, 'door').foot;
    const [u, v] = project(r.gate.x, r.gate.y);
    check(close(g.u, u) && close(g.v, v), name(r) + ' door and gate disagree');
    doors++;
  }
  checks.push(
    'B135, B136: ' + doors + ' closed door anchors and ' + doors * 13 + ' vault frames with a single survivor'
  );
  // B136. A deterministic street crowd used to pull a nearer torso behind
  // a distant actor through the padding around a wall or weapon. Generate
  // legal positions around the actual buildings, not a blank stage.
  const {addLot, addDoor, addPane, addRoom, footprint, depthAt} = await import('/assets/depth.js');
  const {prepareInterior} = await import('/assets/interior.js');
  const {advanceDoor} = await import('/assets/doors.js');
  const {random} = await import('/assets/projection.js');
  // B136. Two actual failures from the 100-connection supermarket.
  // The inner pedestrian's feet can project lower than a pedestrian
  // in front of the hinge. A third person outside the tip can also
  // connect two sides of the open door indirectly.
  for (const r of buildings) {
    Object.assign(r, {open: true, battered: -Infinity, changed: 0, from: 0});
    advanceDoor(r, 350, false);
    q.clear();
    addRoom(q, r, prepareInterior(r));
    addDoor(q, r);
    const f = r.leaf.foot,
      sign = r.side ? -1 : 1;
    const walker = (id, dx, dy, room = 0) =>
      addActor(q, {kind: 'player', id, hp: 80, u: f.u + sign * f.du * dx, v: f.v + dy * f.du}, room);
    const inside = walker(401, 1.87, -0.11, r.id);
    const front = walker(402, 0.68, -0.24);
    const back = walker(403, 0.02, -0.05);
    const edge = walker(404, 1.12, -0.14);
    const rows = q.sort(),
      leaf = rows.find((n) => n.type === 'door');
    check(
      inside.order < leaf.order && back.order < leaf.order && leaf.order < front.order,
      'market hinge or room reversal ' + name(r)
    );
    check(inside.order < edge.order, 'indoor pedestrian above pavement ' + name(r));
    const a = edge.order < back.order ? edge : back,
      b = a === edge ? front : edge;
    check(window.doorBetween(rows, a, b), 'missing cycle around the door ' + name(r));
  }
  checks.push('B136: indoor, left, right and corner pedestrians at all 35 open panels');
  // B136. Interpolated feet land much closer to a threshold than
  // server centimetres. A tolerance for coincident pieces of masonry
  // must not draw the wall on top of someone on the pavement.
  let thresholdSamples = 0;
  for (const r of buildings) {
    for (const along of [-0.55, 0, 0.55]) {
      for (const normal of [-0.005, -0.0003, -0.000001, 0, 0.000001, 0.0003, 0.005]) {
        const x = r.gate.x + (r.side ? normal : along),
          y = r.gate.y + (r.side ? along : normal);
        const [u, v] = project(x, y);
        q.clear();
        addRoom(q, r, prepareInterior(r));
        addDoor(q, r);
        addPane(q, r);
        const body = addActor(q, {id: 400, kind: 'player', hp: 90, x, y, u, v}, normal <= 0 ? r.id : 0);
        const rows = q.sort(),
          face = rows.find((n) => n.type === 'wall' && n.part === +r.side);
        check(
          body.order > face.order === normal > 0,
          'threshold ' + [r.id, along, normal, body.order, face.order]
        );
        thresholdSamples++;
      }
    }
  }
  checks.push('B136: ' + thresholdSamples + ' interpolated threshold samples');
  // B136. First failing layout from a real 100-person walk. A foot at
  // -6.1 m and a wall at -12.9 + 6.8 m are the same screen depth. The
  // visitor on the pavement has to follow the wall and their neighbour.
  for (const offset of [-Number.EPSILON * 4, 0, Number.EPSILON * 4]) {
    q.clear();
    addRoom(q, mart, prepareInterior(mart));
    addDoor(q, mart);
    const visitor = (id, x, y, room = 0) => {
      const [u, v] = project(x, y);
      return addActor(q, {kind: 'player', id, hp: 90, x, y, u, v}, room);
    };
    const front = visitor(69, -8.46, -5.53);
    const edge = visitor(93, -7.86, -6.1 + offset);
    const through = visitor(94, -7.86, -6.1 + offset, mart.id);
    const wall = q.sort().find((n) => n.type === 'wall' && !n.part);
    check(
      wall.next.includes(edge) &&
        through.next.includes(wall) &&
        through.order < wall.order &&
        wall.order < front.order &&
        front.order < edge.order,
      'exact pavement edge ' + [offset, through.order, wall.order, front.order, edge.order]
    );
  }
  checks.push('B136: street and indoor ties at the same wall, open hinge, two exterior walkers');
  // B136. Seed 9516, scene 2796, reduced to a garage corner, a low
  // garden wall and four bodies. The prone body is 0.142 px beyond
  // the left edge of the floor but overlaps the visitor's shoulders.
  {
    const garage = buildings.find((r) => r.x === 17.8 && r.y === -12.3);
    const fence = objects.find((l) => l.x === 12.1 && l.y === -6.55);
    const at = (id, x, y, room, mode, move) => {
      const [u, v] = project(x, y);
      return addActor(q, {id, x, y, u, v, kind: id % 3 ? 'player' : 'infected', hp: 60, mode, move}, room);
    };
    for (const change of [-0.008, 0, 0.009, 0.014]) {
      q.clear();
      addRoom(q, garage, prepareInterior(garage));
      addLot(q, fence);
      const a = at(385, 18.36177, -7.56087, garage.id, 0, 0);
      const b = at(360, 17.32765 + change, -7.46348, 0, 11, 0);
      at(379, 15.0315, -5.95164, 0, 0, STOMP);
      at(477, 15.68799, -5.89173, 0, 0, STOMP);
      const floor = q.sort().find((n) => n.type === 'floor');
      check(
        b.order < floor.order && floor.order < a.order,
        'rear corner crossed a floor ' + [change, b.order, floor.order, a.order]
      );
    }
  }
  checks.push('B136: edge of the garage and prone body in the rear street');
  const rng = random(seed),
    lots = objects.filter((o) => o.model !== 24);
  const contains = (l, x, y, pad) =>
    x > l.x - pad && x < l.x + l.w + pad && y > l.y - pad && y < l.y + l.d + pad;
  const layouts = 5000;
  let corners = 0,
    bodies = 0,
    compared = 0,
    grounded = 0;
  function explain(a, b) {
    const label = (v) =>
      [v.type, v.id, v.order, v.divider, v.room, v.foot.u.toFixed(2), v.foot.v.toFixed(2)].join(':');
    const q = [[a]],
      seen = new Set([a]);
    for (const trail of q) {
      const c = trail.at(-1);
      if (c === b) return trail.map(label).join(' -> ');
      for (let k = 0; k < c.next.length; k += 2) {
        const n = c.next[k];
        if (c.next[k + 1] && !seen.has(n)) {
          seen.add(n);
          q.push(trail.concat(n));
        }
      }
    }
    return [label(a), label(b), 'unforced'].join(' -> ');
  }
  for (let it = 0; it < layouts; it++) {
    const ref = lots[it % lots.length],
      cx = ref.x + rng() * ref.w,
      cy = ref.y + rng() * ref.d;
    const [cu, cv] = project(cx, cy);
    q.clear();
    for (const l of lots) {
      const f = footprint(l);
      if (Math.abs(f.u - cu) > 350 + f.du || Math.abs(f.v - cv) > 280 + f.dv) continue;
      const r = town.buildings.get(l.id);
      if (r) {
        const open = it % 3 === 0;
        Object.assign(r, {open, battered: -Infinity, changed: 0, from: 0});
        advanceDoor(r, open ? (it % 17) * 20 : 325, false);
        if (open) addRoom(q, r, prepareInterior(r));
        addDoor(q, r);
        addPane(q, r);
        if (open) continue;
      }
      addLot(q, l, r);
    }
    const cars = [];
    for (let j = 0; j < 2; j++) {
      const a = rng() * 6.28;
      const v = {
        id: 29 + j,
        x: cx - 3 + rng() * 6,
        y: cy - 3 + rng() * 6,
        length: 4.6,
        width: 2.1,
        cos: Math.cos(a),
        sin: Math.sin(a),
      };
      if (
        lots.some((l) => contains(l, v.x, v.y, 2.4)) ||
        cars.some((c) => Math.hypot(c.x - v.x, c.y - v.y) < 5.1)
      )
        continue;
      addCar(q, v);
      cars.push(v);
    }
    const before = bodies;
    for (let i = 0; i < (packed ? 1000 : 70) && bodies - before < 100; i++) {
      // In the middle of a closed block, widen the patch to reach
      // streets on both sides. Preserve the original sparse sequence.
      const d = i < 190 ? 4.2 : 8.4;
      const x = cx - d + rng() * (d * 2),
        y = cy - d + rng() * (d * 2);
      const [u, v] = project(x, y);
      const r = lots.find((l) => l.model < 8 && contains(l, x, y, 0));
      if (
        r &&
        (it % 3 || !contains(r, x, y, -0.32) || r.items.some((l) => contains(l, x - r.x, y - r.y, 0.32)))
      )
        continue;
      if (!r && lots.some((l) => contains(l, x, y, 0.32))) continue;
      if (
        cars.some(
          (c) =>
            Math.abs((x - c.x) * c.cos + (y - c.y) * c.sin) < 2.65 &&
            Math.abs((y - c.y) * c.cos - (x - c.x) * c.sin) < 1.4
        )
      )
        continue;
      // B139. Mix prone infected and recovering bodies through the
      // original layout sequence without changing its random positions.
      const mode = i % 15 === 0 ? 11 : i % 15 === 6 ? 12 : i % 9 === 3 ? 10 : 0;
      if (mode >= 11) grounded++;
      addActor(
        q,
        {
          x,
          y,
          u,
          v,
          id: 300 + i,
          kind: i % 3 ? 'player' : 'infected',
          hp: 60,
          gear: i % 5 === 1 ? 8192 : 0,
          mode,
          move: i % 5 === 1 ? SLAM : i % 7 === 2 ? STOMP : 0,
        },
        r?.id
      );
      bodies++;
    }
    if (packed) check(bodies - before === 100, 'could not fill street ' + it);
    const sequence = q.sort();
    for (const back of sequence) {
      for (let k = 0; k < back.next.length; k += 2) {
        const front = back.next[k];
        if (back.next[k + 1] === 0) continue;
        compared++;
        if (
          front.order <= back.order &&
          back.next[k + 1] === 3 &&
          window.doorBetween(sequence, front, back)
        ) {
          corners++;
          continue;
        }
        if (front.order <= back.order) throw Error('layout ' + it + ' reversed ' + explain(front, back));
      }
      if (back.type !== 'actor') continue;
      // Independently inspect every pair of close bodies, even if no
      // sorting edge was recorded. A door between them takes precedence.
      for (let j = back.order + 1; j < sequence.length; j++) {
        const front = sequence[j];
        if (
          front.type !== 'actor' ||
          back.bottom <= front.top ||
          front.bottom <= back.top ||
          Math.abs(front.item.u - back.item.u) > 20
        )
          continue;
        if (back.divider && back.divider === -front.divider) {
          const hinge = sequence.find((n) => n.type === 'door' && n.id === Math.abs(back.divider));
          if (!(back.order < hinge.order && hinge.order < front.order))
            throw Error('lost separating door ' + it);
        } else if (back.room !== front.room) {
          const inside = back.room ? back : front;
          const outside = back.room ? front : back;
          const boundary = sequence.find((n) => n.type === 'floor' && n.room === inside.room).item;
          const x = outside.item.x,
            y = outside.item.y;
          const sideX = x < boundary.x,
            sideY = y < boundary.y,
            lowerX = x > boundary.x + boundary.w,
            lowerY = y > boundary.y + boundary.d;
          if ((sideX && lowerY) || (sideY && lowerX)) {
            // Outside the corner, neither of the exposed wall segments
            // crosses these feet. Use the nearer limit of the footprint.
            const f = footprint(boundary),
              bound = depthAt(f, outside.item.u);
            if (outside.item.v > bound !== outside.order > inside.order)
              throw Error('corner ' + it + ' v ' + bound + ' ' + explain(back, front));
          } else if (lowerX || lowerY) {
            if (outside.order <= inside.order)
              throw Error('exterior behind interior ' + it + ' ' + explain(back, front));
          } else if (outside.order >= inside.order)
            throw Error('back street above floor ' + it + ' ' + explain(back, front));
        } else if (back.item.v > front.item.v && !window.doorBetween(sequence, back, front)) {
          throw Error('body reversal ' + [it, explain(back, front)]);
        }
      }
    }
  }
  checks.push(
    'B136: ' +
      layouts +
      ' seeded layouts, ' +
      bodies +
      ' placements (' +
      grounded +
      ' down or rising), ' +
      compared +
      ' body and support relations, ' +
      corners +
      ' door corner cycles'
  );
  return {checks, captures};
}
