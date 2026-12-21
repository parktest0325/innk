//! B98, B101, B107. Trusted theme callbacks see typed records and bounded messages.
//! The room clock, typed records and queued events never expose HTTP or storage.
use super::state::{Row, State};
use crate::world::schema::{self, Layout, Value};
use mlua::{ChunkMode, Error, Function, HookTriggers, Lua, LuaOptions, Result, StdLib, Table};
use std::sync::Arc;

fn value(v: mlua::Value) -> Result<Value> {
    match v {
        mlua::Value::Integer(n) => Ok(Value::Int(n)),
        mlua::Value::Number(n) => Ok(Value::Float(n)),
        mlua::Value::Boolean(b) => Ok(Value::Bool(b)),
        _ => Err(Error::runtime("expected a number or boolean")),
    }
}

fn fields(lua: &Lua, layout: &Layout, data: &[u8]) -> Result<Table> {
    let table = lua.create_table_with_capacity(0, layout.fields.len() + 1)?;
    for f in &layout.fields {
        match f.read(data) {
            Value::Int(n) => table.raw_set(f.0.as_str(), n)?,
            Value::Float(n) => table.raw_set(f.0.as_str(), n)?,
            Value::Bool(b) => table.raw_set(f.0.as_str(), b)?,
        }
    }
    if let Some(key) = &layout.text {
        let text = layout
            .read_text(data)
            .ok_or_else(|| Error::runtime("invalid text"))?;
        table.raw_set(key.as_str(), text)?;
    }
    Ok(table)
}

fn apply(layout: &Layout, data: &mut [u8], patch: Table, complete: bool) -> Result<u32> {
    let mut mask = 0;
    let mut supplied = 0;
    for pair in patch.pairs::<mlua::Value, mlua::Value>() {
        let (key, v) = pair?;
        let mlua::Value::String(key) = key else {
            return Err(Error::runtime("invalid field name"));
        };
        let key = key.to_str()?;
        if layout.text.as_deref() == Some(key.as_ref()) {
            continue;
        }
        let i = layout
            .index(&key)
            .ok_or_else(|| Error::runtime("undeclared field"))?;
        if layout
            .write(data, i, value(v)?)
            .ok_or_else(|| Error::runtime("invalid field value"))?
        {
            mask |= 1 << i;
        }
        supplied |= 1 << i;
    }
    if complete && supplied != layout.full() {
        return Err(Error::runtime("missing field"));
    }
    Ok(mask)
}

fn charge(state: &mut State, units: usize) -> Result<()> {
    state.budget = state
        .budget
        .checked_sub(units)
        .ok_or_else(|| Error::runtime("world API limit"))?;
    Ok(())
}

fn api(lua: &Lua, rate: u32) -> Result<Table> {
    let world = lua.create_table()?;
    world.set("tick_rate", rate)?;
    // B130. Themes can reserve headroom for temporary actors without
    // evicting older map rows when an operator uses a smaller room cap.
    world.set("max_entities", lua.app_data_ref::<State>().unwrap().max)?;
    world.set(
        "time",
        lua.create_function(|lua, ()| {
            Ok(lua
                .app_data_ref::<State>()
                .unwrap()
                .clock
                .elapsed()
                .as_secs_f64())
        })?,
    )?;
    world.set(
        "get",
        lua.create_function(|lua, id: u32| {
            let mut s = lua.app_data_mut::<State>().unwrap();
            charge(&mut s, 1)?;
            let Some(row) = s.get(id) else {
                return Ok(None);
            };
            let layout = &s.schema.entities[row.kind as usize];
            let table = fields(lua, layout, &row.data)?;
            table.raw_set("kind", layout.name.as_str())?;
            Ok(Some(table))
        })?,
    )?;
    world.set(
        "ids",
        lua.create_function(|lua, name: String| {
            let mut s = lua.app_data_mut::<State>().unwrap();
            let kind = schema::index(&s.schema.entities, &name)
                .ok_or_else(|| Error::runtime("unknown entity"))?;
            // A read-only scan must fit even with 2,000 objects and 256 players.
            // Per-entity mutation is still charged separately.
            let scan = s.rows.len().div_ceil(16);
            charge(&mut s, 1 + scan)?;
            lua.create_sequence_from(s.ids(kind))
        })?,
    )?;
    world.set(
        "set",
        lua.create_function(|lua, (id, patch, notify): (u32, Table, Option<bool>)| {
            let mut s = lua.app_data_mut::<State>().unwrap();
            charge(&mut s, 2)?;
            let mut row = s
                .get(id)
                .ok_or_else(|| Error::runtime("unknown entity id"))?
                .clone();
            let layout = &s.schema.entities[row.kind as usize];
            let mask = apply(layout, Arc::make_mut(&mut row.data), patch, false)?;
            if mask != 0 {
                if notify.unwrap_or(true) {
                    row.mask |= mask;
                } else {
                    row.quiet |= mask;
                }
                s.stage(id, Some(row));
            }
            Ok(())
        })?,
    )?;
    world.set(
        "sync",
        lua.create_function(|lua, id: u32| {
            let mut s = lua.app_data_mut::<State>().unwrap();
            charge(&mut s, 1)?;
            let mut row = s
                .get(id)
                .ok_or_else(|| Error::runtime("unknown entity id"))?
                .clone();
            row.mask = s.schema.entities[row.kind as usize].full();
            s.stage(id, Some(row));
            Ok(())
        })?,
    )?;
    world.set(
        "spawn",
        lua.create_function(|lua, (name, data, ttl): (String, Table, Option<u32>)| {
            let mut s = lua.app_data_mut::<State>().unwrap();
            charge(&mut s, 4)?;
            let kind = schema::index(&s.schema.entities, &name)
                .ok_or_else(|| Error::runtime("unknown entity"))?;
            let ttl = ttl.unwrap_or(0);
            if kind == s.schema.player || ttl > 31_536_000 {
                return Err(Error::runtime("invalid spawn"));
            }
            let layout = &s.schema.entities[kind as usize];
            let mut row = Row::new(kind, layout, ttl);
            apply(layout, Arc::make_mut(&mut row.data), data, true)?;
            s.spawn(row).ok_or_else(|| Error::runtime("spawn limit"))
        })?,
    )?;
    world.set(
        "remove",
        lua.create_function(|lua, id: u32| {
            let mut s = lua.app_data_mut::<State>().unwrap();
            charge(&mut s, 2)?;
            if let Some(row) = s.get(id) {
                if row.kind == s.schema.player {
                    return Err(Error::runtime("cannot remove a player"));
                }
                s.stage(id, None);
            }
            Ok(())
        })?,
    )?;
    world.set(
        "emit",
        lua.create_function(|lua, (name, data): (String, Table)| {
            let mut s = lua.app_data_mut::<State>().unwrap();
            charge(&mut s, 2)?;
            let kind = schema::index(&s.schema.events, &name)
                .ok_or_else(|| Error::runtime("unknown event"))?;
            let layout = &s.schema.events[kind as usize];
            let mut bytes = vec![kind; 1 + layout.size];
            // B107. The caller must supply the declared text even if this
            // event has no other fields. Keep the frame proportional to usage.
            if let Some(key) = &layout.text {
                let mlua::Value::String(message) = data.raw_get(key.as_str())? else {
                    return Err(Error::runtime("missing text"));
                };
                let message = message.to_str()?;
                if !schema::valid_text(&message) {
                    return Err(Error::runtime("invalid text"));
                }
                bytes.push(message.len() as u8);
                bytes.extend_from_slice(message.as_bytes());
            }
            apply(layout, &mut bytes[1..1 + layout.size], data, true)?;
            if !s.emit(bytes) {
                return Err(Error::runtime("event limit"));
            }
            Ok(())
        })?,
    )?;
    Ok(world)
}

fn limit(lua: &Lua, instructions: u32, units: usize) -> Result<()> {
    lua.app_data_mut::<State>().unwrap().budget = units;
    // B101. Each room owns its Lua VM. Replacing the VM hook resets the
    // counter without creating per-call Lua userdata. Thread hooks leave
    // finalizers behind even when the idle tick itself allocates nothing.
    lua.set_global_hook(
        HookTriggers::new().every_nth_instruction(instructions),
        |_, _| Err(Error::runtime("world.lua instruction limit")),
    )
}

pub(super) struct Script {
    pub lua: Lua,
    join: Function,
    leave: Option<Function>,
    command: Option<Function>,
    tick: Option<Function>,
}

impl Script {
    pub fn load(
        source: &str,
        modules: &[(String, String)],
        state: State,
        rate: u32,
    ) -> Result<Self> {
        let lua = Lua::new_with(StdLib::MATH, LuaOptions::default())?;
        lua.set_memory_limit(2 * 1024 * 1024)?;
        let has_commands = !state.schema.commands.is_empty();
        lua.set_app_data(state);
        let env = lua.create_table()?;
        for key in ["math", "pairs", "ipairs", "next", "type"] {
            env.raw_set(key, lua.globals().raw_get::<mlua::Value>(key)?)?;
        }
        env.raw_set("world", api(&lua, rate)?)?;
        // B123, B125. Compile each module into a callable chunk. The
        // entry point passes only the dependencies each set of rules needs.
        // All modules share this room's sandbox, heap and instruction hook.
        if !modules.is_empty() {
            let imports = lua.create_table_with_capacity(0, modules.len())?;
            for (name, body) in modules {
                let chunk = lua
                    .load(body.as_str())
                    .set_name(format!("server/{name}.lua"))
                    .set_mode(ChunkMode::Text)
                    .set_environment(env.clone())
                    .into_function()?;
                imports.raw_set(name.as_str(), chunk)?;
            }
            env.raw_set("modules", imports)?;
        }
        limit(&lua, 100_000, 8192)?;
        let hooks: Table = lua
            .load(source)
            .set_name("world.lua")
            .set_mode(ChunkMode::Text)
            .set_environment(env)
            .eval()?;
        for pair in hooks.clone().pairs::<String, Function>() {
            let (key, _) = pair?;
            if !matches!(key.as_str(), "join" | "command" | "leave" | "tick") {
                return Err(Error::runtime("unknown world callback"));
            }
        }
        let command = hooks.raw_get::<Option<Function>>("command")?;
        if has_commands && command.is_none() {
            return Err(Error::runtime("world.lua command callback required"));
        }
        let join = hooks.raw_get("join")?;
        let leave = hooks.raw_get("leave")?;
        let tick = hooks.raw_get("tick")?;
        let mut s = lua.app_data_mut::<State>().unwrap();
        s.finish(true);
        s.sent();
        drop(s);
        Ok(Self {
            lua,
            join,
            leave,
            command,
            tick,
        })
    }

    pub fn join(&self, id: u32) -> Result<()> {
        let mut s = self.lua.app_data_mut::<State>().unwrap();
        let kind = s.schema.player;
        let row = Row::new(kind, &s.schema.entities[kind as usize], 0);
        s.stage(id, Some(row));
        drop(s);
        self.invoke(20_000, 4096, || self.join.call(id))
    }
    pub fn leave(&self, id: u32) -> Result<()> {
        let result = match &self.leave {
            Some(hook) => self.invoke(20_000, 4096, || hook.call(id)),
            None => Ok(()),
        };
        self.lua.app_data_mut::<State>().unwrap().remove(id);
        result
    }
    pub fn command(&self, id: u32, input: &[u8]) -> Result<()> {
        let Some(hook) = &self.command else {
            return Ok(());
        };
        let schema = Arc::clone(&self.lua.app_data_ref::<State>().unwrap().schema);
        let layout = &schema.commands[input[0] as usize];
        self.invoke(20_000, 256, || {
            let args = fields(&self.lua, layout, &input[1..])?;
            hook.call((id, layout.name.as_str(), args))
        })
    }
    pub fn tick(&self, dt: f64) -> Result<()> {
        if let Some(hook) = &self.tick {
            self.invoke(300_000, 16_384, || hook.call(dt))?;
        }
        Ok(())
    }
    fn invoke(
        &self,
        instructions: u32,
        units: usize,
        call: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let result = limit(&self.lua, instructions, units).and_then(|_| call());
        self.lua
            .app_data_mut::<State>()
            .unwrap()
            .finish(result.is_ok());
        result
    }
}
