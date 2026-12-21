// B143. Imported only after an explicit sound gesture. Positions are
// map metres, independent of pixel scale, pan and camera zoom.
import {sampleRate, synthesize} from './foley.js';
const profiles = {
  // peak before the limiter, audible radius in metres
  growl: [0.48, 16],
  shatter: [0.86, 26],
  swing: [0.21, 7],
  shove: [0.62, 10],
  punch: [0.73, 13],
  hit: [0.87, 19],
  slam: [0.95, 21],
  stomp: [0.8, 14],
  grab: [0.48, 8],
  claw: [0.65, 11],
  bite: [0.67, 10],
  fall: [0.53, 12],
  step: [0.22, 8],
  knock: [0.66, 14],
  glass: [0.77, 16],
  snap: [0.71, 14],
  splinter: [0.87, 20],
};

function transmission(id, buildings) {
  if (!id) return 1;
  const room = buildings?.get(id);
  return room?.open ? 0.78 : room?.glass === 0 ? 0.6 : 0.32;
}
export function locate(me, p, buildings, range) {
  const listener = me.car ?? me;
  const dx = p.x - listener.x,
    dy = p.y - listener.y;
  const d2 = dx * dx + dy * dy;
  if (!(d2 < range * range)) return;
  const distance = Math.sqrt(d2),
    r = distance / range;
  const air =
    (p.room || 0) === (me.room || 0) ? 1 : transmission(p.room, buildings) * transmission(me.room, buildings);
  return {
    distance,
    pan: (0.93 * (dx - dy)) / Math.sqrt(2 * d2 + 4),
    gain: (air * (1 - r * r) ** 1.4) / (1 + 0.08 * distance + 0.026 * d2),
    cutoff: (10500 - 6850 * r) * (air === 1 ? 1 : air ** 1.7),
  };
}
export function acoustics(ctx, output, voices) {
  const cache = new Map(),
    murmurs = new Set(),
    last = new Map(),
    previous = new Map();
  let again = new WeakMap(),
    poll = 0,
    next = 0;
  let worker;
  function store(id, pcm) {
    const buffer = ctx.createBuffer(1, pcm.length, sampleRate);
    buffer.copyToChannel(pcm, 0);
    cache.set(id, buffer);
    return buffer;
  }
  function pause() {
    worker?.terminate();
    worker = null;
  }
  function warm() {
    if (worker || typeof Worker === 'undefined') return;
    const jobs = [],
      keys = Object.keys(profiles);
    for (let i = 0; i < 4; i++) {
      for (const key of keys) {
        if (i === 3 && key !== 'growl') continue;
        if (!cache.has(key + i)) jobs.push([key, i]);
      }
    }
    if (!jobs.length) return;
    try {
      const w = (worker = new Worker(new URL('./foley.js', import.meta.url), {type: 'module'}));
      w.onmessage = ({data}) => {
        if (w !== worker) return;
        if (!data) pause();
        else if (!cache.has(data.id)) store(data.id, data.pcm);
      };
      w.onerror = (e) => {
        e.preventDefault();
        if (w === worker) pause();
      };
      w.postMessage(jobs);
    } catch {
      pause();
    }
  }
  function sample(key, index) {
    const id = key + index;
    if (cache.has(id)) return cache.get(id);
    // A contact can arrive before warm-up finishes. Use the first
    // available variation. Never put a growl synthesis in a busy paint.
    if (worker) {
      for (let i = 0; i < 4; i++) {
        const hit = cache.get(key + i);
        if (hit) return hit;
      }
      if (key === 'growl') return;
    }
    return store(id, synthesize(key, index));
  }
  function variation(key) {
    const count = key === 'growl' ? 4 : 3;
    const v = ((previous.get(key) ?? 0) + 1 + Math.floor(Math.random() * (count - 1))) % count;
    previous.set(key, v);
    return v;
  }
  function begin(key, source, pos, own = false, delay = 0, scale = 1) {
    const time = ctx.currentTime;
    const vocal = key === 'growl';
    const [volume] = profiles[key];
    // Leave room for the listener and UI. A large group cannot open
    // a voice per walker or suppress the listener's own next contact.
    if (!pos || voices.size >= (own ? 18 : 12) || (!own && !vocal && last.get(key) > time)) return;
    if (!own && !vocal) last.set(key, time + 0.056);
    const clip = sample(key, variation(key));
    if (!clip) return;
    const player = ctx.createBufferSource(),
      pan = ctx.createStereoPanner(),
      amp = ctx.createGain(),
      filter = ctx.createBiquadFilter();
    player.buffer = clip;
    player.playbackRate.value =
      (0.947 + Math.random() * 0.106) *
      (vocal ? (source.breed === 3 ? 0.82 : source.breed === 2 ? 1.08 : 1) : 1);
    filter.type = 'lowpass';
    filter.Q.value = -3;
    filter.frequency.value = pos.cutoff;
    amp.gain.value = pos.gain * volume * scale;
    pan.pan.value = pos.pan;
    player.connect(filter).connect(amp).connect(pan).connect(output);
    const entry = {source, player, amp, pan, filter};
    if (vocal) murmurs.add(entry);
    voices.add(player);
    player.onended = () => {
      voices.delete(player);
      murmurs.delete(entry);
      player.disconnect();
      amp.disconnect();
      pan.disconnect();
      filter.disconnect();
    };
    player.start(ctx.currentTime + delay);
    if (vocal)
      again.set(
        source,
        time + player.buffer.duration / player.playbackRate.value + (0.69 + 1.98 * Math.random())
      );
    return true;
  }

  // A single update at most every 65 ms for the existing sources.
  // Pick a nearby living voice without sorting the horde or coupling
  // the start of its breath to any combat or damage timer.
  function update(me, zombies, buildings) {
    const time = ctx.currentTime;
    if (
      me.footprint &&
      !me.pose &&
      !me.car &&
      me.hp &&
      me.gait?.effort > 0.38 &&
      !(last.get('foot') > time)
    ) {
      last.set('foot', time + 0.128);
      begin('step', me, locate(me, me, buildings, 8), false, 0, me.sneaking ? 0.16 : me.sprinting ? 1 : 0.65);
    }
    if (poll > time) return;
    poll = time + 0.065;
    const [volume, radius] = profiles.growl;
    for (const v of murmurs) {
      const pos =
        me.hp &&
        v.source.hp &&
        zombies.get(v.source.id) === v.source &&
        locate(me, v.source, buildings, radius);
      v.amp.gain.setTargetAtTime(pos ? volume * pos.gain : 0, time, 0.038);
      if (pos) {
        v.pan.pan.setTargetAtTime(pos.pan, time, 0.049);
        v.filter.frequency.setTargetAtTime(pos.cutoff, time, 0.063);
      } else {
        murmurs.delete(v);
        v.player.stop(time + 0.13);
      }
    }
    if (!me.hp || time < next || murmurs.size >= 2 || voices.size >= 12) return;
    const listener = me.car ?? me;
    let loudest = 0,
      chosen,
      position;
    for (const z of zombies.values()) {
      if (
        !z.hp ||
        Math.abs(z.x - listener.x) >= radius ||
        Math.abs(z.y - listener.y) >= radius ||
        again.get(z) > time
      )
        continue;
      const pos = locate(me, z, buildings, radius);
      if (!pos) continue;
      const weight = pos.gain * (0.85 + Math.random() * 0.3);
      if (weight > loudest) {
        chosen = z;
        loudest = weight;
        position = pos;
      }
    }
    if (chosen && begin('growl', chosen, position)) {
      next = time + 0.64 + Math.random() * 0.64;
    } else next = time + 0.18;
  }
  function event(key, me, p, buildings, own, delay) {
    const profile = profiles[key];
    if (!profile) return false;
    const pos = locate(me, p, buildings, profile[1]);
    begin(key, p, pos, own, delay);
    return true;
  }
  function clear() {
    murmurs.clear();
    last.clear();
    again = new WeakMap();
    poll = next = 0;
  }
  return {event, update, clear, warm, pause};
}
