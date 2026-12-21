// B139, B140. Sample the animation modules used by this page in Chrome.
async function verifyFloor() {
  const {combatMotion, actionMs, weaponRig, STOMP, SLAM, contactMs} = await import('/assets/combat.js');
  const {skeleton, animateWalker} = await import('/assets/gait.js');
  const {fallPose, markCollapse} = await import('/assets/survival/fall.js');
  const length = (a, b) => Math.hypot(...a.map((v, i) => v - b[i]));
  function check(ok, what) {
    if (!ok) throw Error(what);
  }
  let poses = 0,
    attacks = 0,
    maxArm = 0;
  for (let i = 0; i < 16; i++) {
    const a = (i * Math.PI) / 8;
    const actor = {id: i + 1, lookX: Math.cos(a), lookY: Math.sin(a) * 0.5, hp: 60, since: 0};
    for (const mode of [11, 12, 13]) {
      const duration = mode === 13 ? 3550 : mode === 12 ? 1180 : 1620;
      const p = {...actor, kind: 'infected', mode};
      for (let t = 0; t < duration; t += 6) {
        const b = fallPose(p, t);
        for (const j of [b.near, b.back]) {
          for (const [u, v, n] of [
            [j.root, j.knee, 8.25],
            [j.foot, j.knee, 8.25],
            [j.wrist, j.elbow, 6.25],
            [j.shoulder, j.elbow, 6.25],
          ]) {
            check(Math.abs(length(u, v) - n) < 1e-6 && u[1] >= 0 && v[1] >= 0, 'detached or buried limb');
          }
        }
        const dead = {...p};
        markCollapse(dead, t);
        Object.assign(dead, {hp: 0, mode: 5, since: t});
        const f = fallPose(dead, t);
        check(
          length(b.at(b.head), f.at(f.head)) < 1e-6 && length(b.at(b.hip), f.at(f.hip)) < 1e-6,
          'second collapse on kill'
        );
        poses++;
      }
    }
    for (const move of [SLAM, STOMP]) {
      const p = {
        ...actor,
        u: 0,
        v: 0,
        vx: 0,
        vy: 0,
        body: 0,
        gear: move === SLAM ? 4096 : 0,
        sneaking: i % 2 === 1,
      };
      animateWalker(p, 0.05, 0, true);
      let high = -Infinity;
      for (let ms = 0; ms <= actionMs[move]; ms += 5) {
        const gap = 0.82 + (i % 4) * (move === SLAM ? 0.46 : 0.26);
        const m = combatMotion(move, ms, move === SLAM, gap);
        const r = skeleton(p.gait, false, m);
        const w = weaponRig(r, m, r.pelvis + 12.04 - m.fold, r.lean + (m.club ? 0.76 : 0) + m.drive);
        for (const arm of w.arms) {
          const reach = length(arm.collar, arm.hand);
          check(reach < 14.7, 'overstretched arm');
          maxArm = Math.max(maxArm, reach);
        }
        if (move === SLAM) {
          const tip = w.shaft(20.5);
          high = Math.max(high, tip[2]);
          check(
            tip[2] > 3.4 && Math.abs(length(tip, w.grip) - 20.5) < 1e-6,
            'bat through ground or changing length'
          );
          for (const arm of w.arms) check(length(arm.hand, w.shaft(-1.41 * arm.sign)) < 1e-6, 'lost grip');
          if (ms === contactMs[SLAM]) {
            check(high > 56 && tip[2] < 5.2 && w.axis[2] < -0.46, 'bad vertical path');
            check(Math.abs(tip[1] + m.advance - (gap * 48) / 1.78) < 6, 'missed torso');
          }
        } else {
          const striking = r.legs.find((j) => j.side === -1),
            support = r.legs.find((j) => j.side === 1);
          check(support.heel.every(Number.isFinite), 'lost supporting leg');
          if (ms === 260) check(m.lift > 0.96, 'no knee lift');
          if (ms === contactMs[STOMP]) {
            const target = r.at(-1.26, m.reach - 1.16, 7.14);
            check(length(target, striking.ankle) < 1e-6 && m.plant === 1, 'boot missed');
            check(Math.abs(m.reach + m.advance + 3 - (gap * 48) / 1.78) < 1, 'failed to close distance');
          }
        }
        attacks++;
      }
    }
  }
  return {poses, attacks, maxArm: Number(maxArm.toFixed(3))};
}
