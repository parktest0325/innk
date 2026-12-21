// B99, B101. Adapt generic records to the garden renderer. Keep one mapping
// per connection, since only persistent UUIDs survive reconnects.
export function gardenCodec(codec) {
  const marks = new Map();
  return {
    encode: command => codec.encode(command),
    decode(data) {
      const msg = codec.decode(data);
      if (msg.type === 'schema') return null;
      const players = [], added = [], removed = [], left = [];
      for (const row of msg.entities) {
        if (row.kind === 'player') {
          players.push(row);
        } else {
          marks.set(row.id, row.uid);
          added.push({...row, id: row.uid});
        }
      }
      for (const id of msg.removed) {
        if (marks.has(id)) {
          removed.push(marks.get(id));
          marks.delete(id);
        } else {
          left.push(id);
        }
      }
      const hits = msg.events.filter(e => e.type === 'hit').map(e => [e.source, e.target]);
      return msg.type === 'welcome'
        ? {type: 'welcome', id: msg.id, players, objects: added}
        : {type: 'delta', players, added, removed, left, hits};
    }
  };
}

// Advance only the display. An authoritative update always replaces the prediction.
export function advanceWorld(people, t) {
  for (const p of people.values()) {
    if (!p.hp || p.goalX === undefined || (p.x === p.goalX && p.y === p.goalY)) continue;
    const step = (t - p.receivedAt) * .24;
    if (step <= 0) continue;
    const dx = p.goalX - p.x, dy = p.goalY - p.y;
    const ratio = Math.min(1, step / Math.hypot(dx, dy));
    p.x += dx * ratio;
    p.y += dy * ratio;
    p.receivedAt = t;
  }
}
