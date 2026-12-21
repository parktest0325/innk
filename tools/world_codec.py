"""B101, B107. Independent reader for the v2 wire format without a browser."""
import json
import struct
import uuid


TYPES = dict(u8="B", u16="H", u32="I", i8="b", i16="h", i32="i", f32="f", bool="?")


class WorldCodec:
    def __init__(self, text):
        schema = json.loads(text)
        if schema["type"] != "schema" or schema["version"] != 2:
            raise ValueError("missing World v2 descriptor")
        self.schema = schema
        self.commands = {item["name"]: (code, item["fields"])
                         for code, item in enumerate(schema["commands"])}
        self.state = {}

    def encode(self, name, **values):
        code, fields = self.commands[name]
        key = self.schema["commands"][code].get("text")
        suffix = b""
        if key:
            payload = values.pop(key).encode("utf8")
            if not 0 < len(payload) <= self.schema["text_limit"]:
                raise ValueError("invalid text length")
            suffix = bytes([len(payload)]) + payload
        if set(values) != {key for key, _ in fields}:
            raise ValueError("incorrect command fields")
        return struct.pack("<B" + "".join(TYPES[t] for _, t in fields),
                           code, *(values[k] for k, _ in fields)) + suffix

    def read(self, data):
        pos = 0

        def take(fmt):
            nonlocal pos
            n, = struct.unpack_from("<" + fmt, data, pos)
            pos += struct.calcsize("<" + fmt)
            return n

        def fields(record, layout, mask):
            nonlocal pos
            for bit, (key, scalar) in enumerate(layout["fields"]):
                if mask & (1 << bit):
                    record[key] = take(TYPES[scalar])
            if key := layout.get("text"):
                n = take("B")
                if not 0 < n <= self.schema["text_limit"] or pos + n > len(data):
                    raise ValueError("invalid text length")
                record[key] = data[pos:pos+n].decode("utf8")
                pos += n
            return record

        op = take("B")
        if op not in (1, 2):
            raise ValueError("incorrect message kind")
        msg = {"entities": [], "removed": [], "events": []}
        if op == 1:
            self.state.clear()
            msg["id"] = take("I")
        for _ in range(take("B")):
            layout = self.schema["entities"][take("B")]
            size = len(layout["fields"])
            full = (1 << size) - 1
            for _ in range(take("H")):
                key = take("I")
                mask = full if op == 1 else int.from_bytes(take(f"{(size + 7) // 8}s"), "little")
                if not 0 < mask <= full:
                    raise ValueError("invalid field mask")
                if mask == full:
                    row = {"id": key, "kind": layout["name"]}
                    if layout["persistent"]:
                        row.update(uid=str(uuid.UUID(bytes=take("16s"))), expires=take("Q") or None)
                else:
                    row = self.state[key].copy()
                self.state[key] = fields(row, layout, mask)
                msg["entities"].append(row)
        if op == 2 and pos < len(data):
            for _ in range(take("H")):
                key = take("I")
                msg["removed"].append(key)
                self.state.pop(key, None)
            for _ in range(take("H")):
                layout = self.schema["events"][take("B")]
                msg["events"].append(fields({"type": layout["name"]}, layout, -1))
        if pos != len(data):
            raise ValueError("unexpected World packet size")
        return msg
