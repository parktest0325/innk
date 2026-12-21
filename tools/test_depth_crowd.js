// B136, B139. Inspect each actual paint once, including asynchronous
// network interpolation and frames in the middle of a door opening.
function watchCrowd(observe) {
  // The only valid reason to reverse feet at the tip of an open
  // panel is a chain of ordered bodies through that same physical
  // door. Verify the entire path without taking the priority label
  // as evidence. This also runs on the independent layout sweep.
  function reaches(start, goal) {
    const q = [start],
      seen = new Set(q);
    for (const n of q) {
      if (n === goal) return true;
      for (let k = 0; k < n.next.length; k += 2) {
        const to = n.next[k];
        if (
          n.next[k + 1] &&
          to.order > n.order &&
          to.order <= goal.order &&
          (to.type === 'actor' || to === goal) &&
          !seen.has(to)
        ) {
          seen.add(to);
          q.push(to);
        }
      }
    }
    return false;
  }
  function doorBetween(nodes, start, goal) {
    if (
      start.type !== 'actor' ||
      goal.type !== 'actor' ||
      start.room ||
      goal.room ||
      !!start.divider === !!goal.divider
    )
      return false;
    const id = Math.abs(start.divider || goal.divider);
    const door = nodes.find((n) => n.type === 'door' && n.id === id);
    return (
      door?.item.angle > 0 &&
      start.order < door.order &&
      door.order < goal.order &&
      reaches(start, door) &&
      reaches(door, goal)
    );
  }
  window.doorBetween = doorBetween;
  if (!observe) return;
  const stats = (window.crowdWatch = {frames: 0, corners: 0, moving: 0, visible: 0, links: 0, errors: []});
  let previous;
  function watch() {
    const {layers, people, frame} = window.renderLab;
    if (frame !== previous && people.size === 100) {
      const nodes = layers.result;
      previous = frame;
      stats.frames++;
      let movers = 0,
        visible = 0;
      for (const n of nodes) {
        if (n.type === 'actor' && n.item.kind === 'player') {
          visible++;
          if (n.item.vx || n.item.vy) movers++;
        }
        for (let k = 0; k < n.next.length; k += 2) {
          if (!n.next[k + 1]) continue;
          stats.links++;
          const other = n.next[k];
          if (n.order >= other.order && stats.errors.length < 4) {
            if (n.next[k + 1] === 3 && doorBetween(nodes, other, n)) {
              stats.corners++;
              continue;
            }
            // Preserve the first bad frame for --screenshots. The
            // renderer reuses its graph and discards it next frame.
            window.collision ??= nodes.map((o) => ({
              type: o.type,
              id: o.id,
              part: o.part,
              room: o.room,
              order: o.order,
              divider: o.divider,
              x: o.item.x,
              y: o.item.y,
              f: o.foot === o.item ? null : o.foot,
              angle: o.item.angle,
              model: o.item.model,
              kind: o.item.kind,
              rect: [o.left, o.top, o.right, o.bottom],
              rank: o.rank,
              plane: o.plane,
              u: o.foot.u,
              v: o.foot.v,
              links: o.next.map((entry, i) => (i % 2 ? entry : entry.order)),
            }));
            stats.errors.push([n.type, n.id, n.order, other.type, other.id, other.order, n.next[k + 1]]);
          }
        }
      }
      stats.visible = visible;
      if (movers > 18) stats.moving++;
    }
    if (people.size === 100) requestAnimationFrame(watch);
  }
  requestAnimationFrame(watch);
}
