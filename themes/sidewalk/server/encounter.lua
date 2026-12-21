-- B126, B127. Movement and the simulation clock belong to world.lua.
-- Every combat result, including a miss or a broken hold, is settled here.
local api=...
local people,pack,infected,swings=api.people,api.pack,api.infected,api.swings
local distance2,reaches,halt=api.distance2,api.reaches,api.halt
local impact,emit,denied,energy=api.impact,api.emit,api.denied,api.energy
local place,pose,wound=api.place,api.pose,api.wound
local fallen={}
local grabbed,down,rising=1,2,3
local holding,prone,standing=10,11,12
-- B140. The same strike command selects one move when committed.
-- Events 4 through 6 belong to infected, cars and wire traps.
local stomp,slam=7,8
local recovery={1.08,.94,1.24,[stomp]=1.14,[slam]=1.46}
local contactTime={.28,.26,.40,[stomp]=.42,[slam]=.55}
local range={1.74,1.62,2.23}
local cost={21,17,24}
-- B144. Radii in metres before rain and night modifiers. Only the
-- confirmed contact, sampled before recoil, makes the full noise.
local contactSound={6,8,13,[stomp]=9,[slam]=15}
local airSound={2,2.8,4,[stomp]=3,[slam]=4}
local function low(b,now)
    -- The torso leaves the ground halfway through the rise. A turning
    -- survivor lies still first and then follows the longer get-up.
    return b.mode==prone or b.mode==standing and b.wait-now>.58 or
        b.mode==13 and b.wait-now>1.17
end

-- B126, B132. Brace during the swing, then resume normal running immediately.
local function commit(p,now,duration)
    p.ready,p.braced=now+duration,now+duration
end
local function release(z,now)
    local p=z.holds
    if not p then return end
    z.holds,z.biteAt=nil,nil
    p.holder,p.resist,p.pausedGrip=nil,nil,nil
    if p.pose==grabbed then
        pose(p,0)
        p.freeUntil=now+1.85
        p.protected=math.max(p.protected,now+.68)
    end
    -- Interrupt a partly executed escape when an ally already freed us.
    if p.breaking then
        swings[p.id],p.aim,p.breaking=nil,nil,nil
        p.ready=now+.18
    end
end
local function cancel(p,now)
    if p.holder then
        local z=p.holder
        release(z,now)
        if z.hp>0 then halt(z,3,now,.24) end
    end
    fallen[p.id],swings[p.id],p.aim,p.breaking=nil,nil,nil,nil
    p.balance,p.unsteady,p.freeUntil,p.pausedGrip=0,0,0,nil
    p.braced=0
end

-- One grab at a time. Interrupt a wind-up and stop feet before establishing
-- the pair. The victim gets a fresh input window, even after a missed attack.
local function grab(z,p,now)
    -- B131. Retain deliberate held input, never an old navigation goal.
    local held=api.moving[p.id] and not p.tx and not p.single
    local dx,dy=p.dx,p.dy
    api.stopCross(p)
    place(p.id,p,p.x,p.y,p.room)
    if held and (dx~=0 or dy~=0) then
        p.dx,p.dy=dx,dy
        api.moving[p.id]=true
    end
    p.ready,p.braced=now,0
    p.holder,z.holds=z,p
    p.resist=z.breed==3 and 3 or (math.random(100)<=36 and 3 or 2)
    z.biteAt=now+2.92+math.random()*.82
    -- Close the last half-step. Hands meet the torso without clipping a wall.
    local d=math.sqrt(distance2(p,z))
    if d>.76 then
        local x=p.x+(z.x-p.x)*.76/d
        local y=p.y+(z.y-p.y)*.76/d
        if api.clear(z.room,x,y) then z.x,z.y=x,y end
    end
    pose(p,grabbed,z.id)
    halt(z,holding,now,0,p.id)
end
local function hold(z,now)
    local p=z.holds
    if p and p.resting then return end
    if not p or p.hp==0 or p.holder~=z or people[p.id]~=p or not reaches(z,p,1.62) then
        release(z,now)
        halt(z,3,now,.23)
    elseif now>=z.biteAt then
        -- No countdown, ring or pre-hit sound travels to the client.
        z.biteAt=now+3.35+math.random()*.65
        local damage=api.hurt(p,z.breed==3 and 23 or 17,now,3)
        if damage>0 then
            impact(z.id,p.id,4,damage)
            if p.holder==z then p.resist=1 end
        end
    end
end

-- B127. A glance of the nails scratches or tears. A bite is possible only
-- after sustained contact. Never stack several simultaneous grips.
local function attack(z,p,now)
    local chance=z.breed==2 and 28 or z.breed==3 and 76 or 62
    if p.pose~=grabbed and p.pose~=down and p.pose~=rising and
       p.freeUntil<=now and math.random(100)<=chance then
        grab(z,p,now)
        return
    end
    local kind=math.random(100)<=(z.breed==3 and 54 or 27) and 2 or 1
    local damage=api.hurt(p,(kind==2 and 12 or 8)+(z.breed==3 and 4 or 0),now,kind)
    impact(z.id,p.id,4,damage)
    halt(z,3,now,1.14+math.random()*.54)
end

-- B126. The first push only takes ground. Successive pushes inside one
-- short bout test balance. Heavy targets are harder to topple.
local function topple(b,now)
    b.balance=(b.unsteady or 0)>now and b.balance+1 or 1
    b.unsteady=now+4.6
    if b.balance<2 then return false end
    local chance=29+27*(b.balance-2)-(b.breed==3 and 18 or 0)
    if math.random(100)>chance then return false end
    b.unsteady,b.balance=0,0
    return true
end
local function shove(p,b,now,escape)
    local zombie=b.breed~=nil
    if zombie then
        if b.mode>=prone and b.mode<=13 then return false end
        if escape then
            if b.holds~=p then return false end
            p.resist=p.resist-1
            if p.resist>0 then return true end
        end
        local freed=b.holds~=nil
        release(b,now)
        api.provoke(p,b,now)
        b.to,b.route=nil,nil
        local amount=freed and .69 or b.breed==3 and .29 or .46
        b.x,b.y=api.recoil(p,b,amount)
        if topple(b,now) then
            halt(b,prone,now,1.48+math.random()*1.12)
        else
            -- Feet keep following immediately. Regain arm's reach before
            -- the next attempt so a second well-timed shove can land.
            b.reachAfter=now+1.02
            halt(b,3,now,0)
        end
    elseif b.pose==0 and b.immune<=now and people[b.id]==b then
        local x,y=api.recoil(p,b,.38)
        if topple(b,now) then
            place(b.id,b,x,y,b.room)
            pose(b,down)
            b.riseAt=now+1.35+math.random()*.75
            fallen[b.id]=b
        else
            -- Do not cancel steering, an aimed swing or a held key merely
            -- because another player bumped into this visitor.
            b.x,b.y=x,y
            world.set(b.id,{x=api.cm(x),y=api.cm(y),room=b.room})
            b.immune=now+.93
        end
    else return false end
    return true
end

local function available(b,shoving,now)
    if b.breed then
        return b.hp>0 and (not shoving or b.mode<prone or b.mode==14)
    end
    return shoving and b.hp>0 and not b.car and b.pose==0 and b.immune<=now
end
local function choose(p,id,shoving,reach,now)
    local best,dist=nil,reach*reach
    if id~=0 then
        best=infected[id] or (shoving and people[id])
        if best and best.breed and best.wander~=0 then api.sample(best,now) end
    else
        for _,z in ipairs(pack) do
            if available(z,shoving,now) then
                if z.wander~=0 and distance2(z,p)<13 then api.sample(z,now) end
                local d=distance2(p,z)
                if d<=dist and reaches(p,z,reach) then best,dist=z,d end
            end
        end
        if not best and shoving then
            for _,b in pairs(people) do
                if b~=p and available(b,true,now) then
                    local d=distance2(p,b)
                    if d<=dist and reaches(p,b,reach) then best,dist=b,d end
                end
            end
        end
    end
    if best and best~=p and reaches(p,best,reach) then
        if not best.breed and best.immune>now then return nil,17 end
        if available(best,shoving,now) then return best end
    end
end

-- B122, B126. Both kinds of contact re-check life, aim, space and cover.
local function contact(p,now)
    local b,move,escape=p.aim,p.swing,p.breaking
    local ground=move==stomp or move==slam
    local armed=move==3 or move==slam
    local base=ground and (armed and 3 or 2) or move
    p.aim,p.breaking,swings[p.id]=nil,nil,nil
    local hit,damage=0,0
    if b.breed and b.wander~=0 then api.sample(b,now) end
    local x,y,room=b.x,b.y,b.room
    if not p.car and p.hp>0 and b.hp>0 and
       (escape and b.holds==p or not escape and p.pose==0) and
       reaches(p,b,range[base]) then
        local dx,dy=b.x-p.x,b.y-p.y
        if escape or dx*p.aimX+dy*p.aimY>=0 then
            if move==1 then
                if shove(p,b,now,escape) then hit=b.id end
            elseif infected[b.id]==b and ground==low(b,now) then
                -- B140. A boot loads the leg. A bat loads both arms.
                -- A miss on a rising target never consumes durability.
                local power=ground and (armed and 48 or 28) or (armed and 37 or 17)
                local force=math.floor(power*(move==stomp and p.stride or p.grip)+.5)
                damage=wound(p,b,force,now,armed and .22 or .1,ground and 0 or armed and .19 or .06)
                hit=b.id
                if armed then
                    p.gear[4]=p.gear[4]-1
                    api.equip(p)
                end
            end
        end
    end
    if hit~=0 then api.sound(x,y,room,contactSound[move],now)
    elseif p.hp>0 and not p.car then api.sound(p.x,p.y,p.room,airSound[move],now) end
    impact(p.id,hit,move,damage,energy(p,now))
end
local function fight(p,id,shoving,now)
    local escape=p.holder~=nil
    local move=shoving and 1 or (p.gear[4]>0 and 3 or 2)
    local power=energy(p,now)
    if not escape and power<cost[move] then return denied(p.id,7) end
    local b,reason
    if escape then
        if not shoving then return denied(p.id,21) end
        b=p.holder
    else
        b,reason=choose(p,id,shoving,range[move],now)
        if id~=0 and not b then return denied(p.id,reason or 6) end
    end
    p.power,p.spent=math.max(0,power-(b and cost[move] or 7)),now
    if b and not shoving and low(b,now) then move=move==3 and slam or stomp end
    commit(p,now,recovery[move])
    if not b then
        api.sound(p.x,p.y,p.room,airSound[move],now)
        return impact(p.id,0,move,0,p.power)
    end
    p.aim,p.swing,p.land=b,move,now+contactTime[move]
    p.aimX,p.aimY,p.breaking=b.x-p.x,b.y-p.y,escape
    swings[p.id]=p
    emit("wind",{actor=p.id,target=b.id,move=move,energy=p.power})
end

local function tick(now)
    for _,p in pairs(swings) do
        if now>=p.land then contact(p,now) end
    end
    for id,p in pairs(fallen) do
        if now>=p.riseAt then
            if p.pose==down then
                pose(p,rising)
                p.riseAt=now+1.15
            else
                fallen[id]=nil
                pose(p,0)
                p.immune=now+2.6
                p.ready=now+.15
            end
        end
    end
end
return {fight=fight,attack=attack,hold=hold,tick=tick,release=release,
        cancel=cancel,commit=commit}
