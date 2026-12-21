// B129. Show the nearest reachable side of a sill or low wall. This
// suggestion never decides passability, durability or the landing point.
export function crossingAt(town, p) {
  const x = p.vx || p.vy ? p.x : p.startX;
  const y = p.vx || p.vy ? p.y : p.startY;
  let choice,
    best = Infinity;
  for (const item of town.passages) {
    let distance;
    if (item.pane) {
      if (p.room && p.room !== item.id) continue;
      const {side, x: u, y: v} = item.pane;
      const dx = x - u,
        dy = y - v;
      const normal = (side ? dx : dy) * (p.room ? -1 : 1);
      const along = side ? dy : dx;
      if (normal < 0.25 || normal > 1.26 || Math.abs(along) > 0.86) continue;
      distance = dx * dx + dy * dy;
    } else {
      if (p.room) continue;
      const across = item.w < item.d;
      const dx = Math.abs(x - item.x - item.w / 2),
        dy = Math.abs(y - item.y - item.d / 2);
      const gap = across ? dx - item.w / 2 : dy - item.d / 2;
      if (gap < 0.25 || gap > 1.06 || (across ? dy - item.d / 2 : dx - item.w / 2) > -0.09) continue;
      distance = gap * gap;
    }
    if (distance < best) {
      choice = item;
      best = distance;
    }
  }
  return choice;
}
