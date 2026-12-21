//! B101. innk.world.v2. Unsigned little-endian IDs and counts. The browser
//! counterpart in ../client.js derives the same layouts from the descriptor.
use super::state::{Row, State};
use axum::extract::ws::Message;

fn group(out: &mut Vec<u8>, state: &State, index: u8, rows: &[(u32, &Row)], delta: bool) {
    let layout = &state.schema.entities[index as usize];
    out.push(index);
    out.extend_from_slice(&(rows.len() as u16).to_le_bytes());
    for &(id, row) in rows {
        out.extend_from_slice(&id.to_le_bytes());
        let mask = if delta {
            let mask = row.mask | row.quiet;
            out.extend_from_slice(&mask.to_le_bytes()[..layout.mask_size()]);
            mask
        } else {
            layout.full()
        };
        if mask == layout.full() {
            if let Some(uid) = row.uid {
                out.extend_from_slice(uid.as_bytes());
                out.extend_from_slice(&row.expires.unwrap_or_default().to_le_bytes());
            }
            out.extend_from_slice(&row.data);
        } else {
            for (i, field) in layout.fields.iter().enumerate() {
                if mask & (1 << i) != 0 {
                    out.extend_from_slice(field.bytes(&row.data));
                }
            }
        }
    }
}

// A welcome includes the complete current state, never historical events.
// Produce at most one delta per tick, shared across the room via Bytes.
pub(super) fn frame(state: &State, welcome: Option<u32>) -> Option<Message> {
    let delta = welcome.is_none();
    if delta && state.events.is_empty() && state.removed.is_empty() && state.reports.is_empty() {
        return None;
    }
    let mut groups = vec![vec![]; state.schema.entities.len()];
    if delta {
        for &id in &state.reports {
            if let Some(row) = state.rows.get(&id) {
                groups[row.kind as usize].push((id, row));
            }
        }
    } else {
        for (&id, row) in &state.rows {
            groups[row.kind as usize].push((id, row));
        }
    }
    let count = if delta {
        state.reports.len()
    } else {
        state.rows.len()
    };
    let mut out = Vec::with_capacity(16 + 12 * count);
    if let Some(id) = welcome {
        out.push(1);
        out.extend_from_slice(&id.to_le_bytes());
    } else {
        out.push(2);
    }
    out.push(groups.iter().filter(|rows| !rows.is_empty()).count() as u8);
    for (index, rows) in groups
        .iter()
        .enumerate()
        .filter(|(_, rows)| !rows.is_empty())
    {
        group(&mut out, state, index as u8, rows, delta);
    }
    if delta && (!state.removed.is_empty() || !state.events.is_empty()) {
        out.extend_from_slice(&(state.removed.len() as u16).to_le_bytes());
        for id in &state.removed {
            out.extend_from_slice(&id.to_le_bytes());
        }
        out.extend_from_slice(&(state.events.len() as u16).to_le_bytes());
        for event in &state.events {
            out.extend_from_slice(event);
        }
    }
    Some(Message::Binary(out.into()))
}
