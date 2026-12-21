// B109, B110. The room sends a clock sample, the current front and its age.
// Everything between samples (including accumulation) is evaluated locally.
import {clamp} from './projection.js';
export const SUN = 1,
  CLOUDS = 2,
  RAIN = 3,
  STORM = 4,
  SNOW = 5;
const names = ['', '맑음', '흐림', '비', '뇌우', '눈'];
const colours = ['', '#ffd380', '#bac5d7', '#8fd5ff', '#c4bdff', '#e1faff'];
const sun =
  'M10 5.5a4.5 4.5 0 1 0 .01 0M10 1v2m0 14v2M1 10h2m14 0h2M3.6 3.6l1.5 1.5m9.8 9.8 1.5 1.5M3.6 16.4l1.5-1.5m9.8-9.8 1.5-1.5';
const moon = 'M15.9 13a7.6 7.6 0 0 1-9-10A7.8 7.8 0 1 0 15.9 13ZM14 3v4m-2-2h4';
const cloud = 'M6 15a4 4 0 0 1 0-8 6.2 6.2 0 0 1 12 1 3.6 3.6 0 0 1 .1 7z';
const icons = [
  '',
  sun,
  cloud,
  cloud + ' M7 18l-1.5 3.4M13 18l-1.5 3.4M19 18l-1.5 3.4',
  'M7.8 15H6a4 4 0 0 1 0-8 6.2 6.2 0 0 1 12 1 3.6 3.6 0 0 1 .1 7h-1M13 10l-4 7h5l-3 5',
  'M12 2v20M3 7l18 10M3 17L21 7M9 4l3 3 3-3M9 20l3-3 3 3M3 10l4-1-1-4M18 19l-1-4 4-1M6 19l1-4-4-1M18 5l-1 4 4 1',
];
const ease = (a, b, x) => {
  const v = clamp((x - a) / (b - a), 0, 1);
  return v * v * (3 - 2 * v);
};
const rain = (w) => w === RAIN || w === STORM;
const day = 86400;
export function sampleSky(row, elapsed) {
  const {weather, previous, rate, power} = row;
  const age = row.age * 0.001 + elapsed;
  const seconds = (row.seconds + elapsed * rate) % day;
  const hour = seconds / 3600;
  const night = 1 - ease(5.15, 7.1, hour) + ease(17.85, 20.15, hour);
  const amber = Math.max(0, 1 - Math.abs(hour - 6.32) / 1.36, 1 - Math.abs(hour - 18.57) / 1.62);
  const strength = power / 100,
    past = row.previousPower / 100;
  const showers = rain(weather) ? strength : 0;
  const flakes = weather === SNOW ? strength : 0;
  const damp = rain(previous) ? past : 0;
  const oldSnow = previous === SNOW ? past : 0;
  const cover = flakes + (oldSnow - flakes) * Math.exp(-age / (flakes ? 24 : 29)) * (1 - ease(36, 55, age));
  const wet = showers + (damp - showers) * Math.exp(-age / (showers ? 12 : 17)) * (1 - ease(28, 45, age));
  const grey =
    weather === SUN
      ? (1 - strength) * 0.26
      : weather === CLOUDS
        ? strength
        : weather === SNOW
          ? 0.38 * strength
          : 0.96 * strength;
  return {
    weather,
    age,
    seconds,
    hour,
    night,
    amber,
    strength,
    showers,
    flakes,
    grey,
    wet: clamp(
      wet + oldSnow * ease(1, 12, age) * Math.exp(-age / 29) * (1 - ease(36, 55, age)) * (flakes ? 0 : 0.54),
      0,
      1
    ),
    cover,
    lights: Math.max(ease(0.14, 0.85, night), weather === STORM ? 0.66 * strength : 0),
  };
}
function put(node, value) {
  if (node.textContent !== value) node.textContent = value;
}
const digits = (value) => String(Math.floor(value)).padStart(2, '0');
// B109. Round only the label. Sunlight and weather keep their full precision.
const clockStep = 5 * 60;
function clockLabel(seconds) {
  return digits(seconds / 3600) + ':' + digits((seconds / 60) % 60);
}
export function createSky(root) {
  const get = (id) => root.querySelector('#' + id);
  const clock = get('game-time'),
    icon = get('weather-icon'),
    phase = get('phase-icon');
  const conditions = get('conditions'),
    intensity = get('intensity');
  let row, stamp, lastWeather, lastPhase, lastLabel;
  return {
    update(next, t) {
      row = next;
      stamp = t;
    },
    sample(t) {
      if (!row) throw Error('Missing sky');
      const data = sampleSky(row, Math.max(0, (t - stamp) * 0.001));
      const {seconds, weather, night} = data;
      const dark = night >= 0.5;
      const {power} = row;
      if (lastPhase !== dark || lastWeather !== row) {
        root.hidden = false;
        root.toggleAttribute('data-night', dark);
        root.dataset.weather = String(weather);
        root.dataset.power = String(power);
        phase.setAttribute('d', dark ? moon : sun);
        icon.setAttribute('d', weather === SUN && dark ? moon : icons[weather]);
        icon.parentElement.setAttribute('viewBox', weather === SUN ? '0 0 20 20' : '0 0 24 24');
        icon.parentElement.style.color = weather === SUN && dark ? '#bdd2ff' : colours[weather];
        const amount = power === 0 ? '없음' : power < 34 ? '약' : power < 67 ? '중' : '강';
        put(conditions, names[weather]);
        put(intensity, (weather >= RAIN ? amount + ' ' : '') + power + '%');
        root.title = (dark ? '밤' : '낮') + ' · ' + names[weather] + ' · 강도 ' + power + '%';
        lastPhase = dark;
        lastWeather = row;
      }
      const label = Math.floor(seconds / clockStep) * clockStep;
      if (label !== lastLabel) {
        put(clock, clockLabel(label));
        lastLabel = label;
      }
      // Sync idle screens to the same boundary even if they joined between ticks.
      data.nextClock = Math.max(t, stamp) + ((label + clockStep - seconds) * 1000) / row.rate;
      return data;
    },
  };
}
