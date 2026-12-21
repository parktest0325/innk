// B101, B107. Use one codec per socket. All game-specific names and field order come
// from the server's initial descriptor. See src/world/scripted/wire.rs.
export const protocol = 'innk.world.v2';

const types = new Map([
  ['u8',  [1, 'Uint8',   0, 255]],
  ['u16', [2, 'Uint16',  0, 65535]],
  ['u32', [4, 'Uint32',  0, 4294967295]],
  ['i8',  [1, 'Int8',   -128, 127]],
  ['i16', [2, 'Int16',  -32768, 32767]],
  ['i32', [4, 'Int32',  -2147483648, 2147483647]],
  ['f32', [4, 'Float32']],
  ['bool',[1, 'Uint8']]
]);
const hex = Array.from({length: 256}, (_, n) => n.toString(16).padStart(2, '0'));
const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', {fatal:true, ignoreBOM:true});

function check(ok) {
  if (!ok) throw new Error('Invalid innk.world.v2 packet');
}

function compile(layout, code) {
  let size = 0;
  check(layout.fields.length <= 32);
  const fields = layout.fields.map(([name, type]) => {
    const [width, method, min, max] = types.get(type);
    size += width;
    return {name, type, width, get: 'get' + method, set: 'set' + method, min, max};
  });
  return {code, name: layout.name, text: layout.text, persistent: layout.persistent, fields, size,
    maskBytes: Math.ceil(fields.length / 8), full: 2 ** fields.length - 1};
}

function write(view, offset, field, value) {
  if (field.type === 'bool') {
    check(typeof value === 'boolean');
  } else if (field.type === 'f32') {
    check(Number.isFinite(value) && Number.isFinite(Math.fround(value)));
  } else {
    check(Number.isInteger(value) && value >= field.min && value <= field.max);
  }
  view[field.set](offset, value, true);
}

export class WorldCodec {
  #commands;
  #entities;
  #events;
  #textLimit;
  // Keep authoritative values separate from the renderer's interpolated copies.
  #baseline = new Map();
  #ready = false;

  encode(command) {
    const layout = this.#commands?.get(command.type);
    check(this.#ready && layout && Object.keys(command).length === layout.fields.length + (layout.text ? 2 : 1));
    let payload;
    if (layout.text) {
      const value = command[layout.text];
      check(typeof value === 'string' && value.trim() && !/[\x00-\x1f\x7f-\x9f]/.test(value));
      payload = encoder.encode(value);
      check(payload.length <= this.#textLimit);
    }
    const view = new DataView(new ArrayBuffer(1 + layout.size + (payload ? 1 + payload.length : 0)));
    view.setUint8(0, layout.code);
    let offset = 1;
    for (const field of layout.fields) {
      check(Object.hasOwn(command, field.name));
      write(view, offset, field, command[field.name]);
      offset += field.width;
    }
    if (payload) {
      view.setUint8(offset++, payload.length);
      new Uint8Array(view.buffer, offset).set(payload);
    }
    return view.buffer;
  }

  decode(data) {
    if (typeof data === 'string') {
      const schema = JSON.parse(data);
      check(!this.#commands && schema.type === 'schema' && schema.version === 2);
      this.#commands = new Map(schema.commands.map(compile).map(item => [item.name, item]));
      this.#entities = schema.entities.map(compile);
      this.#events = schema.events.map(compile);
      this.#textLimit = schema.text_limit ?? 0;
      check(Number.isInteger(this.#textLimit) && this.#textLimit >= 0 && this.#textLimit <= 255);
      return schema;
    }
    check(this.#commands && data instanceof ArrayBuffer);
    const view = new DataView(data);
    let i = 0;
    const byte = () => view.getUint8(i++);
    const word = () => { const n = view.getUint16(i, true); i += 2; return n; };
    const id = () => { const n = view.getUint32(i, true); i += 4; return n; };
    function uuid() {
      let key = '';
      for (let n = 0; n < 16; n++) {
        if (n === 4 || n === 6 || n === 8 || n === 10) key += '-';
        key += hex[byte()];
      }
      return key;
    }
    const textLimit = this.#textLimit;
    function fields(record, layout, mask) {
      for (let bit = 0; bit < layout.fields.length; bit++) {
        if (!(mask & (1 << bit))) continue;
        const field = layout.fields[bit];
        const v = view[field.get](i, true);
        check(Number.isFinite(v) && (field.type !== 'bool' || v <= 1));
        record[field.name] = field.type === 'bool' ? !!v : v;
        i += field.width;
      }
      if (layout.text) {
        const size = byte();
        check(size && size <= textLimit && i + size <= data.byteLength);
        record[layout.text] = decoder.decode(new Uint8Array(data, i, size));
        i += size;
      }
      return record;
    }
    const op = byte();
    check(op === (this.#ready ? 2 : 1));
    const msg = {type: op === 1 ? 'welcome' : 'delta', entities: [], removed: [], events: []};
    if (op === 1) msg.id = id();
    for (let group = byte(); group > 0; group--) {
      const layout = this.#entities[byte()];
      check(layout);
      for (let count = word(); count > 0; count--) {
        const key = id();
        let mask = layout.full;
        if (op === 2) {
          mask = 0;
          for (let j = 0; j < layout.maskBytes; j++) mask += byte() * 2 ** (8 * j);
        }
        check(mask > 0 && mask <= layout.full);
        let row;
        if (mask === layout.full) {
          row = {id: key, kind: layout.name};
          if (layout.persistent) {
            row.uid = uuid();
            row.expires = (id() + id() * 4294967296) || null;
          }
        } else {
          const previous = this.#baseline.get(key);
          check(previous && previous.kind === layout.name);
          row = {...previous};
        }
        msg.entities.push(fields(row, layout, mask));
      }
    }
    if (op === 2 && i < data.byteLength) {
      for (let n = word(); n > 0; n--) msg.removed.push(id());
      for (let n = word(); n > 0; n--) {
        const layout = this.#events[byte()];
        check(layout);
        msg.events.push(fields({type: layout.name}, layout, layout.full));
      }
    }
    check(i === data.byteLength);
    for (const row of msg.entities) this.#baseline.set(row.id, {...row});
    for (const key of msg.removed) this.#baseline.delete(key);
    this.#ready = true;
    return msg;
  }
}
