//! B98. Trusted theme code receives only numbers and an action name, never the host API.
use anyhow::{Result, ensure};
use mlua::{ChunkMode, Function, HookTriggers, Lua, LuaOptions, StdLib};
use std::path::Path;

pub struct Script {
    lua: Lua,
    rule: Function,
}
pub struct Effect {
    pub damage: u8,
    pub kind: String,
    pub seconds: u32,
}
impl Script {
    pub fn load(root: &Path) -> Result<Self> {
        let source = crate::world::read_theme(root, "server/world.lua")?;
        let lua = Lua::new_with(StdLib::NONE, LuaOptions::default())?;
        lua.set_memory_limit(2 * 1024 * 1024)?;

        let rule = lua
            .load(source)
            .set_name("world.lua")
            .set_mode(ChunkMode::Text)
            .set_environment(lua.create_table()?)
            .into_function()?;
        let script = Self { lua, rule };
        script.effect("attack", 100, 0)?;
        script.effect("place", 0, 0)?;
        Ok(script)
    }
    pub fn effect(&self, action: &str, hp: u8, distance: u16) -> Result<Effect> {
        self.rule.set_environment(self.lua.create_table()?)?;
        self.lua
            .set_hook(HookTriggers::new().every_nth_instruction(20_000), |_, _| {
                Err(mlua::Error::runtime("world.lua 실행 한도"))
            })?;
        let (damage, kind, seconds): (u8, String, u32) = self.rule.call((action, hp, distance))?;
        ensure!(
            damage <= 100
                && (action == "attack" || damage == 0)
                && crate::world::label(&kind)
                && seconds <= 31_536_000,
            "world.lua 반환값 오류"
        );
        Ok(Effect {
            damage,
            kind,
            seconds,
        })
    }
}

// B98. Fail boundedly on runaway code and refuse unsupported outputs.
#[test]
fn b98_theme_rules() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("server")).unwrap();
    let file = dir.path().join("server/world.lua");
    for invalid in [
        "while true do end",
        "return 255,'impact',1",
        "return 0,'x/',1",
        "return 0,'ok',-1",
        "return 0,os.time(),1",
    ] {
        std::fs::write(&file, invalid).unwrap();
        assert!(Script::load(dir.path()).is_err());
    }
    std::fs::write(
        &file,
        "counter=(counter or 0)+1;return 0, 'flower', counter",
    )
    .unwrap();
    let script = Script::load(dir.path()).unwrap();
    assert_eq!(script.effect("place", 0, 0).unwrap().seconds, 1);
}
