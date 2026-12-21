// Run in a disposable site via tools/test_senses.py.
async function senses() {
  const {animateWalker, prepareStrike, steerStrike} = await import('/assets/gait.js');
  const {contactMs} = await import('/assets/combat.js');
  const {streetShadows, sunCast} = await import('/assets/shadows.js');
  const check = (ok, msg) => {
    if (!ok) throw Error(msg);
  };
  const results = [];
  const rad = Math.PI / 180;
  const turn = (x) => Math.atan2(Math.sin(x), Math.cos(x));
  const actor = (a) => ({
    id: 81,
    kind: 'player',
    u: 128,
    v: 94,
    x: 0,
    y: 0,
    hp: 100,
    gear: 0,
    vx: 0,
    vy: 0,
    pose: 0,
    lookX: Math.cos(a),
    lookY: Math.sin(a) * 0.5,
  });
  // B141. Fixed time from the actual wind event, not a frame counter.
  let poses = 0,
    peak = 0;
  for (const move of [1, 2, 3, 7, 8])
    for (const delta of [-180, -179, -131, -36, 82, 174, 179, 180]) {
      for (let start = -180; start < 180; start += 15) {
        const p = actor(start * rad);
        animateWalker(p, 0.016, 0, false);
        const goal = (start + delta) * rad;
        Object.assign(p, {lookX: Math.cos(goal), lookY: Math.sin(goal) * 0.5, move, actAt: 0});
        prepareStrike(p);
        for (let ms = 0; ms <= contactMs[move] + 75; ms += 8) {
          const before = p.gait.angle;
          steerStrike(p, ms);
          animateWalker(p, 0.008, 0, false);
          const diff = turn(p.gait.angle - before);
          check(Number.isFinite(diff) && Math.abs(diff) < 0.157, 'angular jump ' + [move, ms, diff]);
          if (move === 3) peak = Math.max(peak, Math.abs(diff));
          if (ms >= contactMs[move])
            check(Math.abs(turn(p.gait.angle - goal)) < 0.00001, 'not facing target');
          check(
            p.gait.feet.some((f) => f.planted && f.z < 0.001),
            'both feet slipped'
          );
          poses++;
        }
      }
    }
  results.push(
    'B141: ' +
      poses +
      ' steps around the angle seam, peak bat turn ' +
      (peak / rad).toFixed(2) +
      ' degrees per 8ms'
  );
  // B141. A pursuer sidesteps while the hitter pivots to the rear.
  const fighter = actor(0),
    foe = {x: -1, y: 1, hp: 50};
  animateWalker(fighter, 0.016, 0, false);
  Object.assign(fighter, {lookX: -2, lookY: 0, move: 3, actAt: 0});
  prepareStrike(fighter, foe);
  for (let t = 0; t <= 400; t += 10) {
    foe.x = -1 - t / 1200;
    foe.y = 1 - t / 1200;
    steerStrike(fighter, t);
    animateWalker(fighter, 0.01, 0, false);
  }
  check(
    Math.abs(turn(fighter.gait.angle - Math.atan2(foe.x + foe.y, foe.x - foe.y))) < 0.01,
    'moving rear aim'
  );
  const locked = fighter.gait.angle;
  foe.x = 1;
  foe.y = -1;
  fighter.vx = 1;
  fighter.vy = -1;
  steerStrike(fighter, 580);
  animateWalker(fighter, 0.032, 0.024, false);
  check(Math.abs(turn(fighter.gait.angle - locked)) < 0.001, 'retarget after contact');
  steerStrike(fighter, 714);
  animateWalker(fighter, 0.032, 0.024, false);
  check(fighter.strike.out, 'missing recovery arc');
  fighter.vx = -2;
  fighter.vy = -2;
  steerStrike(fighter, 748);
  animateWalker(fighter, 0.034, 0.044, false);
  check(!fighter.strike && fighter.lookY < 0, 'held recovery key');
  results.push('B141: tracked one moving target, locked at contact and redirected during recovery');
  const sky = {hour: 12, grey: 0, night: 0, lights: 0, wet: 0};
  const morning = sunCast({...sky, hour: 7}),
    noon = sunCast(sky),
    evening = sunCast({...sky, hour: 18});
  check(
    morning.u < 0 &&
      noon.u > 0 &&
      evening.v < 0 &&
      Math.hypot(noon.u, noon.v) < Math.hypot(evening.u, evening.v),
    'sun vector'
  );
  check(sunCast({...sky, grey: 0.9, wet: 1}).alpha < noon.alpha * 0.34, 'cloud');
  const cast = streetShadows();
  const canvas = document.createElement('canvas'),
    c = canvas.getContext('2d', {willReadFrequently: true});
  canvas.width = 256;
  canvas.height = 190;
  const p = actor(0);
  animateWalker(p, 0.02, 0, false);
  const node = {type: 'actor', item: p, room: 0},
    view = {x: 0, y: 0, w: 256, h: 190};
  const props = [];
  const snapshot = (items, weather = sky, scene = props, t = 100) => {
    c.clearRect(0, 0, 256, 190);
    cast(c, scene, [], items, weather, view, t, false, false);
    const bytes = c.getImageData(0, 0, 256, 190).data;
    let peak = 0,
      total = 0,
      u = 0,
      v = 0;
    for (let i = 3; i < bytes.length; i += 4) {
      const a = bytes[i];
      peak = Math.max(a, peak);
      total += a;
      u += a * ((i >> 2) % 256);
      v += a * Math.floor(i / 1024);
    }
    return {peak, total, u: u / total, v: v / total};
  };
  const one = snapshot([node]),
    crowd = snapshot(Array(100).fill(node));
  check(
    one.total > 3700 && one.u > p.u && one.v > p.v && crowd.peak === one.peak && one.peak < 85,
    'B142 shared mask ' + JSON.stringify({one, crowd})
  );
  check(!snapshot([{...node, room: 3}]).total, 'exterior shadow indoors');
  const dark = {...sky, hour: 23, night: 1, lights: 1};
  check(!snapshot([node], dark).total, 'no moon shadow');
  const lit = snapshot([node], dark, [{x: 8, y: 2, w: 0.2, d: 0.2, tone: 0, model: 15}]);
  check(lit.total > 2500, 'no local light');
  const fallen = {...p, kind: 'infected', mode: 11, since: 0, breed: 1};
  const down = snapshot([{...node, item: fallen}], sky, props, 1200);
  check(down.total > 0 && Math.abs(down.u - one.u) > 5, 'down shadow');
  results.push(
    'B142: 1 / 100 overlapping, peak opacity ' +
      one.peak +
      '/255, daylight, cloud, indoor, lamp and prone geometry'
  );
  window.testSpatial = async () => {
    const {acoustics, locate} = await import('/assets/survival/acoustics.js');
    const {synthesize} = await import('/assets/survival/foley.js');
    const out = [];
    // B143. Actual AudioParams on one playing source. Keep its output
    // off the device while moving it through the listener and a wall.
    const ctx = new AudioContext(),
      sink = ctx.createGain(),
      voices = new Set();
    sink.gain.value = 0;
    sink.connect(ctx.destination);
    const engine = acoustics(ctx, sink, voices);
    const me = actor(0),
      z = {...actor(0), id: 123, x: -10, y: 0, room: 0, breed: 2};
    const pack = new Map([[z.id, z]]),
      rooms = new Map([[9, {open: false, glass: 3}]]);
    const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
    await ctx.resume();
    const before = sounds.log.length;
    engine.update(me, pack, rooms);
    const v = sounds.log[before];
    const read = () => [v.amp.gain.value, v.pan.pan.value, v.filter.frequency.value];
    const far = read();
    await sleep(100);
    z.x = 1;
    engine.update(me, pack, rooms);
    await sleep(210);
    const near = read();
    check(
      v.key === 'growl' && near[0] > far[0] * 5 && far[1] < -0.45 && near[1] > 0.25,
      'distance or pan ' + [far, near]
    );
    z.room = 9;
    engine.update(me, pack, rooms);
    await sleep(175);
    const wall = read();
    check(wall[0] < near[0] * 0.43 && wall[2] < near[2] * 0.38, 'closed wall ' + [wall, near]);
    rooms.get(9).open = true;
    engine.update(me, pack, rooms);
    await sleep(142);
    const open = read();
    check(open[0] > wall[0] * 1.9 && open[2] > wall[2] * 1.9, 'opening');
    z.hp = 0;
    engine.update(me, pack, rooms);
    await sleep(215);
    check(!voices.has(v.player) && !locate(me, {x: 16, y: 0}, rooms, 16), 'retired or out of range');
    out.push(
      'B143: same growl, 10m to 1m ' +
        far[0].toFixed(3) +
        ' to ' +
        near[0].toFixed(3) +
        ', pan ' +
        far[1].toFixed(2) +
        ' to ' +
        near[1].toFixed(2) +
        ', lowpass ' +
        Math.round(wall[2]) +
        ' to ' +
        Math.round(open[2]) +
        ' Hz'
    );
    for (const key of ['growl', 'hit', 'punch', 'shove', 'shatter', 'glass', 'stomp', 'slam']) {
      const a = synthesize(key, 0),
        b = synthesize(key, 1);
      check(
        a.every((x) => Number.isFinite(x) && Math.abs(x) <= 0.95) &&
          a.some((x, i) => Math.abs(x - b[i]) > 0.22),
        key + ' signal'
      );
    }
    for (let i = 0; i < 120; i++) engine.event('hit', me, me, rooms, true, 0);
    check(voices.size === 18, 'voice cap');
    engine.clear();
    for (const source of voices) source.stop();
    await ctx.close();
    out.push('B143: 120 concurrent impacts, 18 voices, retirement, no clipping or repeated PCM');
    return out;
  };
  return results;
}
