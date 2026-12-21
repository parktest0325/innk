-- B98, B99, B100, B101. One instance per room. Cooldowns and interpolation
-- timers are private to this script. Only declared records go on the wire.
local moving, cooldown, down = {}, {}, {}

local function join(id)
    local tile = id % 117 + 5
    local x = 50 + (tile % 13) * 75
    local y = 40 + ((tile // 13 + 4) % 9) * 60
    world.set(id, {x=x, y=y, goalX=x, goalY=y, hp=100})
end

local function leave(id)
    moving[id], cooldown[id], down[id] = nil, nil, nil
end

local function command(id, name, args)
    local p = world.get(id)
    if p.hp == 0 then return end
    if name == "move" then
        local x, y = math.min(1000, args.x), math.min(560, args.y)
        if p.goalX ~= x or p.goalY ~= y then
            world.set(id, {goalX=x, goalY=y})
            moving[id] = 0
        end
        return
    end
    local now = world.time()
    if now < (cooldown[id] or 0) then return end
    cooldown[id] = now + 0.5
    if name == "place" then
        world.spawn("flower", {x=p.x, y=p.y})
        return
    end
    local target = args.target
    if name ~= "attack" or target == id then return end
    local other = world.get(target)
    if not other or other.kind ~= "player" or other.hp == 0 then return end
    local distance = math.sqrt((other.x-p.x)^2 + (other.y-p.y)^2)
    if distance > 160 then return end
    local damage = math.floor(distance + 0.5) <= 80 and 25 or 15
    local hp = math.max(0, other.hp - damage)
    if hp == 0 then
        world.set(target, {hp=0, goalX=other.x, goalY=other.y})
        down[target], moving[target] = now + 3, nil
    else
        world.set(target, {hp=hp})
    end
    world.spawn(hp == 0 and "bloom" or "splash", {x=other.x, y=other.y}, 600)
    world.emit("hit", {source=id, target=target})
end

local function tick(dt)
    if next(down) then
        local now = world.time()
        for id, deadline in pairs(down) do
            if now >= deadline then
                world.set(id, {hp=100, x=500, y=280, goalX=500, goalY=280})
                down[id] = nil
            end
        end
    end
    for id, elapsed in pairs(moving) do
        local p = world.get(id)
        local dx, dy = p.goalX - p.x, p.goalY - p.y
        local distance = math.sqrt(dx*dx + dy*dy)
        local step = 240 * dt
        local x, y = p.goalX, p.goalY
        if distance > step then
            x = math.floor(p.x + dx * step / distance + 0.5)
            y = math.floor(p.y + dy * step / distance + 0.5)
        end
        -- The client interpolates between a new goal, arrival and corrections.
        world.set(id, {x=x, y=y}, false)
        if x == p.goalX and y == p.goalY then
            moving[id] = nil
            world.sync(id)
        elseif elapsed + 1 >= 2 * world.tick_rate then
            moving[id] = 0
            world.sync(id)
        else
            moving[id] = elapsed + 1
        end
    end
end

return {join=join, leave=leave, command=command, tick=tick}
