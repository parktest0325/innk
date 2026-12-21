// B135. Wall distances increase to screen right. On the +X wall that
// means measuring from the near corner back along -Y. Convert exactly once.
export const buildingHeight = (model) => [0, 3.95, 6.86, 3.42, 6.75, 3.95, 3.4, 5.8][model];
export const shop = (m) => m === 1 || m === 2 || m === 5;
export const doorWidth = (m) => (shop(m) ? 1.78 : 1.48);
export const doorHeight = (m) => (shop(m) ? 2.22 : 2.38);
export const glassTop = 2.08;
export const glassWidth = 2;

function elevation(r, side) {
  const {model, pane} = r;
  const length = side ? r.d : r.w;
  const h = buildingHeight(model);
  const entry = r.side === side;
  const retail = entry && shop(model);
  const gate = entry ? (side ? length - r.door : r.door) : null;
  const paneAt = pane.side === side ? (side ? r.y + r.d - pane.y : pane.x - r.x) : null;
  const blocks = [];
  if (entry) blocks.push([gate - doorWidth(model) / 2 - 0.06, gate + doorWidth(model) / 2 + 0.06]);
  if (paneAt !== null) blocks.push([paneAt - glassWidth / 2 - 0.06, paneAt + glassWidth / 2 + 0.06]);
  // The enamel plate, intercom and mailbox are one column. On the
  // supermarket flank the drinks cases are recessed behind a single lintel.
  const mailbox = !side && (model === 3 || model === 4);
  if (mailbox) blocks.push([2.05, 2.92]);
  const drinks = side && model === 1;
  if (drinks) blocks.push([3.27, 5.16]);
  blocks.sort((a, b) => a[0] - b[0]);
  const windows = [],
    bays = [];
  const row = (a, b, top, height, upper) => {
    if (b - a < 1.23) return;
    const count = Math.max(1, Math.round((b - a) / 2.68));
    const step = (b - a) / count;
    const w = Math.min(2.26, step - 0.42);
    for (let k = 0; k < count; k++) {
      const key = (r.id + side * 31 + (windows.length + 1) * 7) % 13;
      windows.push({x: a + step * (k + 0.5) - w / 2, y: h - top, w, h: height, key, upper});
    }
  };
  if (h > 5) row(0.24, length - 0.24, h - 0.61, 1.42, true);
  const fill = (a, b) => {
    if (retail) {
      if (b - a < 0.44) return;
      const count = Math.max(1, Math.round((b - a) / 1.32));
      for (let k = 0; k < count; k++) {
        const width = (b - a) / count;
        bays.push({x: a + k * width + 0.035, w: width - 0.07});
      }
    } else if (model !== 6) {
      row(a, b, glassTop, 1.43, false);
    }
  };
  let cursor = 0.28;
  for (const [a, b] of blocks) {
    fill(cursor, a);
    cursor = Math.max(cursor, b);
  }
  fill(cursor, length - 0.28);
  // Mount external units in the masonry above the ground-floor openings.
  const unit = side && (model === 3 || model === 4 || model === 5 || model === 7);
  return {side, length, h, entry, retail, gate, paneAt, mailbox, drinks, windows, bays, unit};
}
export function elevations(r) {
  return [elevation(r, false), elevation(r, true)];
}
