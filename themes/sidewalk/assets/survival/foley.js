// B143. Short, original mono samples, synthesized on the first sound
// gesture. No recordings, codecs, downloads or per-frame DSP in the game.
const rate = 24000;
const tau = Math.PI * 2;
const sq = (x) => x * x;
const ramp = (x) => (x < 0 ? 0 : x > 1 ? 1 : x * x * (3 - 2 * x));
const lengths = {
  growl: 2.46,
  swing: 0.29,
  shove: 0.53,
  punch: 0.35,
  hit: 0.48,
  slam: 0.59,
  stomp: 0.48,
  grab: 0.48,
  bite: 0.48,
  claw: 0.35,
  fall: 0.62,
  knock: 0.44,
  glass: 0.52,
  shatter: 1.13,
  step: 0.26,
  snap: 0.43,
  splinter: 0.71,
};
export const sampleRate = rate;

// Damped, unit-peak band-pass. The same recurrence gives a short wood
// resonance, a vocal tract formant or a band of turbulent air.
function band(hz, width) {
  const r = Math.exp((-Math.PI * width) / rate),
    a = 2 * r * Math.cos((tau * hz) / rate),
    b = r * r;
  const k = (1 - b) * 0.5;
  let x = 0,
    v = 0,
    y = 0,
    u = 0;
  return (input) => {
    const z = k * (input - v) + a * y - b * u;
    v = x;
    x = input;
    u = y;
    y = z;
    return z;
  };
}

// A rough exhale with two interacting glottal pulses. Vocal-tract
// resonances open from a closed throat to a low vowel, then the breath
// runs out. Timing, fry and rasp vary independently of zombie attacks.
function throat(pcm, variant, random) {
  // Individual pitch contours and interrupted breaths, not a loop.
  const [duration, base, openAt, breakAt, second, tilt] = [
    [2.05, 96, 0.38, 0.67, 0.87, 0.95],
    [2.37, 77, 0.59, 0.31, 1.02, 0.88],
    [1.59, 130, 0.29, 0.64, 0.61, 1.14],
    [2.16, 101, 0.69, 0.42, 0.84, 1.05],
  ][variant % 4];
  const body = band(base * 1.43, 94),
    low = band(312 * tilt, 89),
    snarl = band(567 * tilt, 111);
  const dark = band(795 * tilt, 130),
    jaw = band(1130 * tilt, 139),
    mouth = band(2010 * tilt, 237);
  const air = band(2420 * tilt, 1540),
    grit = band(4370 * tilt, 2330),
    chest = band(174, 116);
  const breathLow = band(651, 218),
    breathHigh = band(1350, 510);
  let phase = 0,
    pulse = 0,
    power = 0,
    pitch = 1,
    noise = 0,
    slow = 0,
    fast = 0,
    voiced = 0,
    rough = 0,
    last = 0;
  for (let i = 0, n = Math.floor(duration * rate); i < n; i++) {
    const t = i / rate,
      s = t / duration;
    const white = random() * 2 - 1;
    slow += 0.0036 * (white - slow);
    fast += 0.087 * (white - fast);
    const swell = Math.exp(-sq((s - openAt) * 5.7));
    const secondPeak = Math.exp(-sq((s - (breakAt > 0.5 ? 0.789 : 0.215)) * 10));
    const choke = (variant === 3 ? 0.32 : variant === 0 ? 0.58 : 1) * Math.exp(-sq((s - breakAt) * 19));
    const jawOpen = ramp(
      0.2 + 0.63 * swell + 0.41 * secondPeak + 0.12 * Math.sin(t * 12 + variant) + slow * 0.72
    );
    const freq =
      base *
      (0.87 +
        0.39 * swell +
        0.14 * secondPeak +
        0.043 * Math.sin(16 * t) +
        0.028 * Math.sin(33 * t) -
        0.28 * s);
    phase += (freq * pitch) / rate;
    if (phase >= 1) {
      phase -= 1;
      const scatter = (variant === 1 ? 0.18 : 0.128) + 0.09 * s + 0.14 * choke;
      pitch = 1 + scatter * (2 * random() - 1) - (random() < 0.05 ? 0.48 : 0);
      // A second, looser fold occasionally remains open for a cycle.
      power =
        (++pulse % 2 ? 0.29 + 0.21 * swell + (variant === 3 ? 0.24 : 0) : 1) *
        (0.6 + 0.52 * random()) *
        (random() < 0.09 ? 0.13 : 1);
    }
    const fold =
      phase < 0.28
        ? 1 - Math.cos((phase * tau) / 0.28)
        : phase < 0.46
          ? -1.25 * (1 - Math.cos(((phase - 0.28) * tau) / 0.18))
          : 0;
    const breath = ramp(s * 14) * ramp((1 - s) * 6);
    const rasp = ramp((s - 0.068) * 12) * ramp((0.945 - s) * 5) * (1 - 0.96 * choke);
    voiced += 0.35 * (fold * power - voiced);
    const turbulence = 0.17 + 0.08 * swell + 0.12 * fast + 0.105 * choke;
    const source = voiced * rasp + turbulence * white;
    noise += 0.048 * (white - noise);
    const flutter = 1 + 0.25 * Math.sin(t * 101 + Math.sin(21 * t) * 2.5) + 0.6 * noise;
    const bass = body(source) * 0.49;
    const vowel =
      (low(source) * 1.43 + dark(source) * 1.04) * (1 - jawOpen) +
      (snarl(source) * 1.34 + jaw(source) * 0.91) * jawOpen;
    const hiss =
      air(white) * 0.041 +
      grit(white) * 0.024 +
      breathLow(white) * 0.38 +
      breathHigh(white) * 0.19 +
      chest(white) * 0.56;
    const vocal = Math.tanh((bass + vowel + mouth(source) * 0.48) * flutter * 1.42);
    rough += 0.32 * (vocal - rough);
    last += 0.47 * (rough - last);
    const effort =
      0.28 +
      0.48 * swell +
      (variant === 1 ? 0.35 : 0.21) * secondPeak +
      0.081 * Math.sin(24 * t) +
      slow * 0.86;
    const airNoise =
      0.095 +
      0.38 * choke +
      (variant === 1 ? 0.54 : 0.21) * Math.exp(-sq((s - 0.076) * 13)) +
      0.29 * ramp((s - 0.76) * 8);
    pcm[i] = breath * (s > breakAt ? second : 1) * (last * effort + airNoise * hiss);
  }
}
export function synthesize(key, variant = 0) {
  if (!Object.hasOwn(lengths, key)) return;
  const pcm = new Float32Array(Math.ceil(rate * lengths[key]));
  let seed = 2917 + variant * 92 + key.charCodeAt(0) * 53 + key.length * 387;
  function random() {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  }
  const tuning = 0.94 + random() * 0.12;
  // A transient with a noisy attack, a fast drop in pitch on soft bodies
  // and almost stationary resonances in hard materials.
  function ring(start, hz, life, gain, bend = 0) {
    const at = Math.round(start * rate),
      n = Math.min(pcm.length - at, Math.ceil(life * rate * 7));
    const decay = Math.exp(-1 / (life * rate)),
      slope = Math.exp(-1 / (0.012 * rate));
    let phase = 0,
      env = gain;
    const speed = (tau * hz * tuning) / rate;
    for (let i = 0; i < n; i++) {
      phase += speed * (1 + bend);
      pcm[at + i] += Math.sin(phase) * env * Math.min(1, (i + 1) / 13);
      env *= decay;
      bend *= slope;
    }
  }
  function dust(start, attack, life, hz, width, gain) {
    const at = Math.round(start * rate),
      n = Math.min(pcm.length - at, Math.ceil((life * 7 + attack) * rate));
    const b = band(hz * tuning, width),
      decay = Math.exp(-1 / (life * rate));
    let env = gain * Math.sqrt(24000 / width) * 0.71;
    for (let i = 0; i < n; i++) {
      pcm[at + i] += b(random() * 2 - 1) * env * ramp(i / (attack * rate));
      if (i >= attack * rate) env *= decay;
    }
  }
  function weight(at, gain, pitch = 1) {
    ring(at, 73 * pitch, 0.044, 0.78 * gain, 1.44);
    ring(at + 0.003, 116 * pitch, 0.038, 0.39 * gain, 0.58);
    dust(at, 0.002, 0.046, 142 * pitch, 170, 0.51 * gain);
    dust(at, 0.001, 0.021, 419 * pitch, 320, 0.57 * gain);
  }
  function cloth(at, v) {
    dust(at, 0.016, 0.066, 755, 620, v);
    dust(at + 0.027, 0.02, 0.071, 2870, 2260, v * 0.64);
    dust(at + 0.062, 0.008, 0.042, 1190, 545, v * 0.61);
  }
  function slap(at, v) {
    dust(at, 0.00042, 0.009, 3420, 3820, 0.73 * v);
    dust(at + 0.002, 0.00057, 0.012, 927, 707, 0.83 * v);
    dust(at + 0.009, 0.0017, 0.028, 1880, 930, 0.35 * v);
  }
  function timber(at, v) {
    for (const [hz, life, gain] of [
      [359, 0.039, 0.58],
      [697, 0.029, 0.29],
      [1282, 0.024, 0.19],
      [1984, 0.019, 0.14],
      [2864, 0.014, 0.09],
    ]) {
      ring(at, hz, life, v * gain, 0.045);
    }
    dust(at, 0.001, 0.025, 1254, 698, 0.53 * v);
  }
  function shards(start, count, spread, volume) {
    for (let i = 0; i < count; i++) {
      const t = start + sq(random()) * spread;
      const pitch = 1475 + random() * 4260;
      const life = 0.015 + random() * 0.043;
      const level = volume * (0.065 + random() * 0.143) * (1 - (0.62 * (t - start)) / spread);
      ring(t, pitch, life, level);
      ring(t, pitch * 1.54, life * 0.39, level * 0.56);
      dust(t, 0.0003, 0.005, 4850, 4700, level * 1.5);
    }
  }
  switch (key) {
    case 'growl':
      throat(pcm, variant, random);
      break;
    case 'swing':
      dust(0, 0.083, 0.036, 265, 238, 0.67);
      dust(0.027, 0.051, 0.032, 810, 594, 0.36);
      dust(0.051, 0.031, 0.024, 2300, 2150, 0.16);
      break;
    case 'shove':
      // Two outstretched palms catch a jacket. A scrape and a shoe
      // sliding follow the body weight a fraction of a second later.
      cloth(0, 0.26);
      dust(0, 0.021, 0.099, 378, 218, 0.37);
      dust(0.052, 0.016, 0.069, 1250, 870, 0.27);
      weight(0.036, 0.31, 1.03);
      weight(0.069, 0.29, 0.79);
      cloth(0.113, 0.16);
      dust(0.144, 0.039, 0.063, 302, 162, 0.22);
      dust(0.154, 0.018, 0.064, 1814, 706, 0.099);
      dust(0.21, 0.013, 0.036, 4710, 1140, 0.074);
      break;
    case 'punch':
      slap(0, 0.65);
      weight(0.002, 0.95, 0.92);
      cloth(0.03, 0.09);
      dust(0.011, 0.002, 0.03, 620, 362, 0.33);
      break;
    case 'hit':
    case 'slam':
      timber(0, 1.33);
      slap(0.002, 0.97);
      weight(0.009, 0.91, key === 'slam' ? 0.87 : 1.04);
      ring(0.001, 284, 0.064, 0.4);
      ring(0.002, 789, 0.074, 0.215);
      dust(0.005, 0.001, 0.01, 3200, 2540, 0.4);
      cloth(0.034, 0.21);
      if (key === 'slam') {
        weight(0.076, 0.54, 0.79);
        dust(0.058, 0.012, 0.074, 333, 295, 0.31);
      }
      break;
    case 'stomp':
      slap(0.002, 0.78);
      weight(0.006, 1.19, 0.79);
      weight(0.032, 0.42, 0.9);
      dust(0.009, 0.001, 0.037, 606, 511, 0.73);
      cloth(0.093, 0.16);
      break;
    case 'grab':
    case 'claw':
    case 'bite':
      cloth(0, 0.63);
      slap(0.024, 0.53);
      cloth(0.09, 0.33);
      if (key === 'claw') for (let i = 0; i < 3; i++) dust(0.04 + i * 0.021, 0.004, 0.026, 1966, 630, 0.38);
      else weight(0.04, 0.71);
      if (key === 'bite') for (let i = 0; i < 8; i++) slap(0.065 + random() * 0.132, 0.18 + 0.16 * random());
      break;
    case 'step':
      weight(0.001, 0.86, 1.31);
      slap(0.011, 0.23);
      dust(0.035, 0.004, 0.03, 1735, 1560, 0.15);
      break;
    case 'fall':
      cloth(0, 0.54);
      weight(0.029, 0.76);
      slap(0.029, 0.4);
      weight(0.112, 0.86, 0.78);
      cloth(0.165, 0.37);
      break;
    case 'glass':
    case 'shatter':
      weight(0.002, 0.71);
      slap(0.001, 0.85);
      ring(0, 872, 0.069, 0.32);
      if (key === 'glass') {
        shards(0.003, 6, 0.107, 0.96);
        dust(0.008, 0.001, 0.038, 3380, 2900, 0.23);
      } else {
        dust(0.005, 0.003, 0.076, 3090, 3300, 0.58);
        shards(0.003, 40, 0.172, 1.04);
        dust(0.086, 0.012, 0.124, 1840, 1750, 0.16);
        shards(0.19, 48, 0.53, 1.07);
        shards(0.48, 17, 0.44, 0.76);
        shards(0.83, 4, 0.2, 0.43);
      }
      break;
    case 'knock':
    case 'snap':
    case 'splinter':
      weight(0.002, 0.89);
      timber(0.001, 0.96);
      if (key !== 'knock') {
        for (let i = 0; i < (key === 'snap' ? 6 : 13); i++) {
          const dt = 0.018 + i * 0.018 * random();
          timber(dt, 0.26);
          slap(dt, 0.48);
        }
        if (key === 'splinter') weight(0.254, 0.67, 0.75);
      }
      break;
  }
  // Very short, asymmetrical early reflections. Trim DC and tame peaks
  // once, before caching. Avoid a synthetic loop or a periodic reverb tail.
  let dc = 0,
    peak = 0.001;
  for (let i = 0; i < pcm.length; i++) {
    const x =
      pcm[i] +
      (i >= 283 ? pcm[i - 283] * 0.112 : 0) -
      (i >= 673 ? pcm[i - 673] * 0.084 : 0) +
      (i >= 1047 ? pcm[i - 1047] * 0.052 : 0);
    dc += 0.009 * (x - dc);
    pcm[i] = Math.tanh((x - dc) * 0.89) * Math.min(1, (pcm.length - i) / 240);
    peak = Math.max(peak, Math.abs(pcm[i]));
  }
  for (let i = 0; i < pcm.length; i++) pcm[i] *= 0.94 / peak;
  return pcm;
}

// B143. One short-lived, same-origin module worker per enabled board.
// Put the expensive samples first. Send ownership, not a PCM copy.
if (typeof WorkerGlobalScope !== 'undefined' && self instanceof WorkerGlobalScope) {
  self.onmessage = ({data}) => {
    for (const [key, index] of data) {
      const pcm = synthesize(key, index);
      self.postMessage({id: key + index, pcm}, [pcm.buffer]);
    }
    self.postMessage(null);
    self.close();
  };
}
