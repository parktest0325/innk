-- B101. Deliberately different command, state and event layouts.
local function join(id)
    world.set(id, {energy=12, ready=false})
end

local function command(id, name, args)
    if name == "fly" then
        world.set(id, args)
    elseif name == "toggle" then
        world.set(id, {ready=args.ready})
    elseif name == "signal" then
        local p = world.get(id)
        if not p.ready or p.energy == 0 then return end
        world.set(id, {energy=p.energy - 1})
        world.spawn("beacon", args)
        world.spawn("drone", {owner=id, ticks=0})
        world.emit("light", {by=id, level=args.power})
    elseif name == "reset" then
        for _, key in ipairs(world.ids("beacon")) do world.remove(key) end
    end
end

local function tick(dt)
    for _, key in ipairs(world.ids("drone")) do
        local drone = world.get(key)
        if drone.ticks == 2 then
            world.remove(key)
        else
            world.set(key, {ticks=drone.ticks+1})
        end
    end
end

return {join=join, command=command, tick=tick}
