// B116. All cues are synthesized after an explicit sound-button gesture.
// No decoding, audio device or network request is needed in the default mode.
export function soundBoard(button) {
  let ctx, bus, noise, mixer, room;
  const audible = () => enabled && !document.hidden && ctx.state === 'running';
  let enabled = false,
    next = 0;
  const voices = new Set();
  const tune = (source, start, life, level, pan) => {
    if (voices.size >= 18 || !(level > 0)) return;
    const amp = ctx.createGain();
    const stereo = ctx.createStereoPanner();
    stereo.pan.value = Math.max(-1, Math.min(1, pan));
    amp.gain.setValueAtTime(0.0001, start);
    amp.gain.exponentialRampToValueAtTime(level, start + 0.006);
    amp.gain.exponentialRampToValueAtTime(0.0001, start + life);
    source.connect(amp).connect(stereo).connect(bus);
    voices.add(source);
    source.onended = () => {
      voices.delete(source);
      source.disconnect();
      amp.disconnect();
      stereo.disconnect();
    };
    source.start(start);
    source.stop(start + life + 0.01);
  };
  function play(key, pan = 0, volume = 1) {
    if (!audible() || !(volume > 0)) return;
    const t = ctx.currentTime;
    if (t < next && volume < 0.8) return;
    next = t + 0.045;
    const tone = (hz, end, duration, level, delay = 0, type = 'sine') => {
      const osc = ctx.createOscillator();
      osc.type = type;
      osc.frequency.setValueAtTime(hz, t + delay);
      osc.frequency.exponentialRampToValueAtTime(end, t + delay + duration);
      tune(osc, t + delay, duration, volume * level, pan);
    };
    const rustle = (rate, duration, level) => {
      const s = ctx.createBufferSource();
      s.buffer = noise;
      s.playbackRate.value = rate;
      tune(s, t, duration, volume * level, pan);
    };
    switch (key) {
      case 'low':
        tone(103, 56, 0.23, 0.42);
        tone(95, 53, 0.29, 0.31, 0.24);
        break;
      case 'pickup':
        tone(475, 544, 0.09, 0.33);
        tone(826, 880, 0.19, 0.27, 0.059);
        break;
      case 'drop':
        tone(350, 220, 0.18, 0.26);
        rustle(0.7, 0.19, 0.22);
        break;
      case 'horn':
        for (const delay of [0, 0.23]) {
          tone(345, 335, 0.21, 0.23, delay, 'triangle');
          tone(432, 417, 0.21, 0.21, delay, 'triangle');
        }
        break;
      // B134. The latch, hinge and split frame have separate cues.
      case 'doorOpen':
        tone(830, 347, 0.073, 0.21, 0, 'triangle');
        tone(226, 299, 0.19, 0.12, 0.062, 'triangle');
        rustle(0.6, 0.1, 0.13);
        break;
      case 'doorClose':
        tone(158, 60, 0.16, 0.46, 0.165, 'triangle');
        tone(780, 313, 0.067, 0.2, 0.203, 'triangle');
        rustle(0.32, 0.21, 0.16);
        break;
      case 'vault':
        rustle(0.68, 0.26, 0.42);
        tone(170, 64, 0.16, 0.25, 0.22, 'triangle');
        break;
      case 'bell':
        for (let i = 0; i < 5; i++) tone(1530, 1320, 0.17, 0.21, i * 0.16, 'triangle');
        break;
      case 'vial':
        tone(810, 810, 0.19, 0.23);
        tone(1215, 1215, 0.29, 0.18, 0.085);
        tone(1620, 1620, 0.35, 0.12, 0.16);
        break;
      case 'heal':
        tone(393, 440, 0.28, 0.2);
        tone(631, 660, 0.33, 0.21, 0.12);
        break;
      case 'win':
        [523, 659, 784, 1047].forEach((n, i) => tone(n, n, 0.67, 0.25, i * 0.15, 'triangle'));
        break;
      case 'pin':
        tone(523, 529, 0.12, 0.19);
        tone(786, 782, 0.15, 0.14, 0.104);
        break;
      case 'radio':
        tone(500, 500, 0.2, 0.28);
        tone(750, 750, 0.35, 0.24, 0.2);
        rustle(0.67, 0.67, 0.15);
        break;
    }
  }
  // B143. Gameplay positions stay in the world coordinate system. No
  // spatial pass, sample cache or sound fetch before the first opt-in.
  play.at = (key, me, p, buildings, own, delay = 0) => {
    if (!audible() || !p) return;
    if (room?.event(key, me, p, buildings, own, delay)) return;
    if ((p.room || 0) !== (me.room || 0)) return;
    const listener = me.car ?? me,
      dx = p.x - listener.x,
      dy = p.y - listener.y;
    const d = Math.hypot(dx, dy);
    if (d < 18 || own) play(key, (dx - dy) * 0.052, own ? 1 : 0.66 * (1 - d / 18));
  };
  play.update = (me, zombies, buildings) => {
    if (audible()) room?.update(me, zombies, buildings);
  };
  play.clear = () => {
    room?.clear();
    for (const source of voices) {
      source.stop();
      source.disconnect();
    }
    voices.clear();
    next = 0;
  };
  function state() {
    button.setAttribute('aria-pressed', String(enabled));
    button.title = enabled ? '효과음 끄기' : '효과음 켜기';
    button.setAttribute('aria-label', button.title);
  }
  button.addEventListener('click', async () => {
    try {
      if (!ctx) {
        ctx = new AudioContext({latencyHint: 'interactive'});
        bus = ctx.createGain();
        bus.gain.value = 0.28;
        mixer = ctx.createDynamicsCompressor();
        mixer.threshold.value = -12;
        mixer.knee.value = 9;
        mixer.ratio.value = 4;
        mixer.attack.value = 0.004;
        mixer.release.value = 0.17;
        bus.connect(mixer);
        mixer.connect(ctx.destination);
        noise = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * 0.6), ctx.sampleRate);
        const data = noise.getChannelData(0);
        let last = 0;
        for (let i = 0; i < data.length; i++) data[i] = last = 0.55 * last + 0.45 * (Math.random() * 2 - 1);
      }
      enabled = !enabled;
      if (enabled) {
        await ctx.resume();
        if (!room) {
          const {acoustics} = await import('./acoustics.js');
          room ??= acoustics(ctx, mixer, voices);
        }
        if (enabled && !document.hidden) room.warm();
        play('pickup');
      } else {
        play.clear();
        room?.pause();
        await ctx.suspend();
      }
    } catch {
      enabled = false;
      play.clear();
      ctx?.suspend().catch(() => {});
      button.disabled = true;
    }
    state();
    document.getElementById('streets').focus({preventScroll: true});
  });
  document.addEventListener('visibilitychange', () => {
    if (!ctx || !enabled) return;
    if (document.hidden) {
      play.clear();
      room?.pause();
    } else room?.warm();
    (document.hidden ? ctx.suspend() : ctx.resume()).catch(() => {
      enabled = false;
      state();
    });
  });
  return play;
}
