-- B128, B137. Sight and sound select a new target. A known visitor stays known
-- through a quiet step, a window crossing, a shove or a brief distraction.
local api=...
local engaged,people,radio,pack=api.engaged,api.people,api.radio,api.pack
local reach2=api.distance2
local homeward=28*28
local function sheltered(p)
    return radio.stage==2 and reach2(p,radio)<=225
end
local function valid(z,p,now)
    return p and people[p.id]==p and p.life==z.life and p.hp>0 and
        not p.resting and not sheltered(p) and reach2(z,p.car or p)<=homeward
end
local noises={}
-- B118. Honking is deliberate. A fast engine leaves a shorter sound
-- behind. Existing bells take priority so traps remain predictable.
local function vehicleSound(v,now,horn)
    local o=noises[v.id]
    if not o then
        o={vehicle=true,room=0}
        noises[v.id]=o
    elseif not horn and (now<o.next or (o.horn and o.untilTime>now)) then
        return
    end
    o.x,o.y,o.next=v.x,v.y,now+.4
    o.horn,o.untilTime,o.range=horn,now+(horn and 4 or 1.7),horn and 225 or 81
end

-- B144. Short impulses retain the contact coordinates, never a reference
-- to the striker. One ring for the room. A loud action is O(1) even when
-- the full town attacks together. Read each new entry once per listener
-- on its existing staggered AI turn. No timer, entity or sound packets.
local sounds,serial,awake={},0,-1
local capacity=128
local function sound(x,y,room,radius,now,edge)
    serial=serial+1
    sounds[serial%capacity]={x=x,y=y,room=room,range=radius*radius,at=now,edge=edge}
    awake=math.max(awake,now+.8)
end
local function silence()
    sounds,noises,awake={},{},-1
    for _,z in ipairs(pack) do z.heard,z.echo=serial,nil end
end
local function insulation(r)
    if not r then return 1 end
    if r.open then return .82 end
    if r.window.glass==0 then return .68 end
    return .46
end
local function anchor(z,o)
    -- Approach an opening on this side of the barrier. Only an
    -- identified victim can cause a pursuit through a closed house.
    if o.edge and z.room==o.room then return o.edge.floor end
    if o.edge and z.room==0 then return o.edge.street end
    if o.room==z.room then return o end
    local inside=z.room~=0
    local r=api.rooms[inside and z.room or o.room]
    local point=r.entrance
    if not r.open and (r.window.glass==0 or reach2(o,r.window)<reach2(o,point.floor)) then
        point=r.window
    end
    return inside and point.floor or point.street
end
local function listen(z,now,hearing)
    local target=z.echo
    if target and (now>=z.forget or target.room~=z.room) then target,z.echo=nil,nil end
    if z.heard~=serial then
        local best,mark=1
        local limit=math.max(z.heard or 0,serial-capacity)
        local gain=hearing*hearing
        for i=serial,limit+1,-1 do
            local o=sounds[i%capacity]
            if not o or now-o.at>.8 then break end
            local dx,dy=z.x-o.x,z.y-o.y
            local d=dx*dx+dy*dy
            local scale=o.range*gain
            if d<best*scale then
                -- A strike on the facade itself reaches both sides.
                if z.room~=o.room then
                    local permeability=insulation(api.rooms[z.room])
                    if not o.edge then permeability=permeability*insulation(api.rooms[o.room]) end
                    scale=scale*permeability*permeability
                end
                if d<best*scale then best,mark=d/scale,o end
            end
        end
        z.heard=serial
        if mark then
            target=anchor(z,mark)
            z.echo=target
            z.forget=now+math.min(18,1.35+math.sqrt(reach2(z,target))/api.speed[z.breed])
            awake=math.max(awake,z.forget)
        end
    end
    if target then
        local d=reach2(z,target)
        if d>.64 then return target,d,6 end
        z.echo=nil
    end
end

local function remember(z,p,now)
    z.heard,z.echo=serial,nil
    z.trace,z.life=p,p.life
    p.huntedUntil=now+7
    engaged[p.id]=p
end
local function newTarget(z,p,now)
    return not p.car and p.hp>0 and not p.resting and p.activeUntil>now and
        p.protected<=now and (p.room~=0 or p.x*p.x+p.y*p.y>7.84) and not sheltered(p)
end
-- B137. Match the browser's 160 ms forward tangent on the shared
-- patrol. A stopped infected keeps its last heading through recovery.
local cos,rad=math.cos,2*math.pi/600
local function offset(z,time)
    local a=41+z.id%17
    local s=.50-.35*cos(a*time)-.15*cos((a*2+5)*time)
    local side=z.curve and .8*s*(1-s)*math.sin((a+3+z.id%7)*time+z.id%13) or 0
    return s*z.rx-side*z.ry,s*z.ry+side*z.rx
end
local function gaze(z,now)
    if z.lookAt==now then return end
    z.lookAt=now
    local a,b=z.vx,z.vy
    if z.mode==0 and z.wander~=0 then
        local u,v=offset(z,rad*(now%600-z.since*.02+.16))
        a,b=u+z.ox-z.x,v+z.oy-z.y
    end
    if math.abs(a)+math.abs(b)>.004 then z.lookX,z.lookY=a,b
    elseif not z.lookX then
        -- Invert the initial screen facing used by field.enemy.
        local c,s=cos(z.id),math.sin(z.id)
        z.lookX,z.lookY=c+s,s-c
    end
end
-- A lowered silhouette is harder to spot. It can still be seen
-- even if rain has masked every step. Neither test breaks a chase.
local sight,lowSight=6*6,4.2*4.2
local function sees(z,p,d,now)
    if d>(p.sneaking and lowSight or sight) then return false end
    gaze(z,now)
    local a,b=z.lookX,z.lookY
    local dot=a*(p.x-z.x)+b*(p.y-z.y)
    -- Half angle 60 degrees. No square root, no frame or player packet.
    return dot>0 and dot*dot>=.25*(a*a+b*b)*d and api.visible(z,p)
end

local function closest(z,now,hearing)
    local target,dist
    local old=z.trace
    if old then
        if valid(z,old,now) then remember(z,old,now)
        else old,z.trace=nil,nil end
    end
    if z.room~=0 then
        if old and old.room==z.room then return old,reach2(z,old),1 end
        -- Chase the same person through the window if they just left.
        if not old then
            for _,p in pairs(engaged) do
                local d=reach2(z,p)
                if (not dist or d<dist) and newTarget(z,p,now) then
                    local heard=p.room==z.room and (not p.sneaking or p.loudUntil>now or d<9)
                    if heard or sees(z,p,d,now) then target,dist=p,d end
                end
            end
            if target then
                remember(z,target,now)
                return target,dist,1
            end
        end
        -- B134. Keep the actual prey across the entrance. An idle
        -- indoor walker can remain indoors rather than seeking an exit.
        if old then return old,reach2(z,old),1 end
        return listen(z,now,hearing)
    end
    -- Deliberate lures can divert an infected without clearing its memory.
    for _,o in pairs(api.alarms) do
        local d=reach2(z,o)
        if d<144 and (not dist or d<dist) then target,dist=o,d end
    end
    if target then return target,dist,6 end
    for _,o in pairs(noises) do
        local d=reach2(z,o)
        if now<o.untilTime and d<o.range and (not dist or d<dist) then target,dist=o,d end
    end
    if target then return target,dist,6 end
    if old then
        if old.car then return old.car,reach2(z,old.car),1 end
        return old,reach2(z,old),1
    end
    local range=(z.breed==2 and 10 or 8.3)*hearing
    local reach=range*range
    if z.reserve then
        target=radio
        dist=math.min(12.25,reach2(z,radio))
    end
    for _,p in pairs(engaged) do
        local d=reach2(z,p)
        if (d<reach*1.6 or d<=sight) and (not dist or d<dist) and newTarget(z,p,now) then
            local heard
            if p.room==0 then
                heard=d<reach and (not p.sneaking or p.loudUntil>now or d<reach*.17)
            elseif not z.reserve then
                heard=(not p.sneaking and d<reach*(now-(p.entered or 0)<4 and 1.38 or .44)) or
                    p.loudUntil>now
            end
            if heard or sees(z,p,d,now) then target,dist=p,d end
        end
    end
    if not target then return listen(z,now,hearing) end
    if target==radio then dist=reach2(z,radio)
    elseif target then remember(z,target,now) end
    return target,dist,1
end

-- B128. Each infected occupies one small street cell. During a chase
-- compare shoulders in the cells at the destination, not the whole pack.
local lanes={}
local floor=math.floor
local function index(z)
    local key=z.hp>0 and (floor(z.x*.5)*128+floor(z.y*.5)) or nil
    if key==z.lane then return end
    if z.lane then
        local prev=lanes[z.lane]
        prev[z]=nil
        if not next(prev) then lanes[z.lane]=nil end
    end
    z.lane=key
    if key then
        local lane=lanes[key]
        if not lane then lane={} lanes[key]=lane end
        lane[z]=true
    end
end
for _,z in ipairs(pack) do index(z) end
local function free(z,x,y,dest)
    for i=floor((x-.58)*.5),floor((x+.58)*.5) do
        for j=floor((y-.58)*.5),floor((y+.58)*.5) do
            local lane=lanes[i*128+j]
            if lane then
                for b in pairs(lane) do
                    if z~=b and b.room==(dest or z.room) then
                        local dx,dy=x-b.x,y-b.y
                        local d=dx*dx+dy*dy
                        if d<.58*.58 and d<=reach2(b,z) then return false end
                    end
                end
            end
        end
    end
    return true
end

-- B130. A corpse becomes its own normal, killable AI, even across a
-- disconnect. Never overwrite an original map row to make room for it.
-- Small existing operator limits reserve the map and all 18 drop slots.
local limit=math.min(100,math.max(0,(world.max_entities or 512)-493-18))
local count=0
local function retire(slot,now)
    local z=pack[slot]
    if z.holds then api.release(z,now) end
    z.hp=0
    index(z)
    api.infected[z.id]=nil
    world.remove(z.id)
    pack[slot]=pack[#pack]
    pack[#pack]=nil
    count=count-1
end
local function turn(p,now)
    if limit==0 then return 0 end
    if count>=limit then
        local first
        for i,z in ipairs(pack) do
            if z.expires and (not first or z.expires<pack[first].expires) then first=i end
        end
        retire(first,now)
    end
    local z=api.spawn(p.x,p.y,5,nil,p.room)
    count=count+1
    z.expires=now+180
    api.halt(z,13,now,3.55,p.id)
    return z.id
end
local function sweep(now)
    for id,o in pairs(noises) do
        if now>=o.untilTime then noises[id]=nil end
    end
    for i=#pack,1,-1 do
        local z=pack[i]
        if z.expires and now>=z.expires then retire(i,now)
        elseif z.hp>0 and now>=z.wait then
            if z.mode==11 then api.halt(z,12,now,1.18)
            elseif z.mode==12 or z.mode==13 then api.halt(z,0,now,0) end
        end
    end
end
-- B133. A short, collision-checked stretch per idle infected. The wire
-- stores its origin, signed length and start time. Only the chase uses
-- velocity packets. Match the phases and sidestep in survival/field.js.
local cm,clear=api.cm,api.clear
local function plan(z,now)
    z.ox,z.oy=cm(z.x)*.01,cm(z.y)*.01
    z.since=math.floor(now*50)%30000
    local angle=(z.id%1237)*2.39996+(z.since%149)*.073
    -- The initial walkers stay on their side of the main roads. Vary
    -- subsequent bearings once pursuit has displaced a walker.
    if now==0 then
        if math.abs(z.ox)<4 then angle=z.ox<0 and 0 or math.pi
        elseif math.abs(z.oy)<4 then angle=z.oy<0 and math.pi*.5 or -math.pi*.5 end
    end
    -- Check segments on the same expanded walls used by walkers. If a
    -- parking spot or a corner is too tight, take the longest safe step.
    local best,u,v=0,0,0
    for turn=0,3 do
        local dx,dy=math.cos(angle)*.20,math.sin(angle)*.20
        for i=1,6 do
            local x,y=dx*i,dy*i
            if not clear(z.room,z.ox+x,z.oy+y) then break end
            if i>best then best,u,v=i,cm(x),cm(y) end
        end
        if best>=5 then break end
        angle=angle+math.pi*.5
    end
    z.rx,z.ry=u*.01,v*.01
    -- The high bit opts into a shallow arc if the whole strip is
    -- walkable. In a tight corridor stay on the tested centre line.
    z.curve=best>=5
    if now==0 then
        -- B133. At startup only the fixed central lanes have a tested
        -- clear shoulder. The layout test verifies their full width.
        z.curve=best==6 and (math.abs(z.ox)<2 or math.abs(z.oy)<2)
    elseif z.curve then
        local a,b=z.ry*.21,z.rx*.21
        for i=1,best do
            local x,y=z.ox+z.rx*i/best,z.oy+z.ry*i/best
            if not clear(z.room,x-a,y+b) or not clear(z.room,x+a,y-b) then
                z.curve=false
                break
            end
        end
    end
    z.wander=best>0 and (z.since+(z.curve and 32768 or 0))*65536+(u+128)*256+v+128 or 0
end
local function sample(z,now)
    if z.mode~=0 or z.wander==0 or z.hp<=0 or z.wait>now then return end
    local time=rad*(now%600-z.since*.02)
    local u,v=offset(z,time)
    local x,y=z.ox+u,z.oy+v
    if clear(z.room,x,y) then
        z.x,z.y=x,y
        index(z)
    else
        -- A car can enter the path. Reroute before stepping into it.
        api.halt(z,0,now,0)
    end
end

-- B134. A runner in a large pack can cover more than one doorway
-- thickness in a single AI slice. Walk the same short steps as a player.
local function destination(z,x,y,step)
    if step<=.46 then return api.surface(z.room,x,y) end
    local count=math.ceil(step/.46)
    local room=z.room
    for i=1,count do
        room=api.surface(room,z.x+(x-z.x)*i/count,z.y+(y-z.y)*i/count)
        if not room then return end
    end
    return room
end
-- Pick a passable heading around a corner instead of allocating a path.
-- Keep a heading until its angular error is visible, then send one delta.
local function pursue(z,target,d,mode,now,dt)
    local len=math.sqrt(d)
    local ux,uy=(target.x-z.x)/len,(target.y-z.y)/len
    local pace=api.speed[z.breed]
    if z.pressUntil then
        -- B134. A released latch carries the leaning body forward for
        -- half a second. Recompute heading when the extra speed ends.
        if now<z.pressUntil then pace=math.min(2.7,pace*1.62)
        else z.pressUntil=nil end
    elseif len>1 and z.room==0 and z.mode==mode and z.vx*ux+z.vy*uy>pace*.98 then
        ux,uy=z.vx/pace,z.vy/pace
    end
    -- B126. A group may be due on the very tick of a shove. Do not
    -- walk back a full AI interval that elapsed before the contact.
    local step=math.min(len,pace*math.min(dt,now-z.wait))
    local x,y=z.x+ux*step,z.y+uy*step
    local dest=destination(z,x,y,step)
    if not dest or not free(z,x,y,dest) then
        if not dest and api.jump(z,target,x,y,now) then return end
        local side=z.side
        local found=false
        for i=1,4 do
            local c,s=.7071,.7071
            if i>2 then c,s=0,1 end
            local dx,dy=ux*c-uy*s*side,uy*c+ux*s*side
            x,y=z.x+dx*step,z.y+dy*step
            dest=destination(z,x,y,step)
            if dest and free(z,x,y,dest) then
                found=true
                z.side,ux,uy=side,dx,dy
                break
            end
            side=-side
        end
        if not found then
            api.halt(z,3,now,.54)
            return
        end
    end
    local vx,vy=ux*pace,uy*pace
    local notify=dest~=z.room or mode~=z.mode or math.abs(z.vx-vx)+math.abs(z.vy-vy)>.12 or now-z.report>=.72
    z.x,z.y,z.vx,z.vy,z.mode,z.focus=x,y,vx,vy,mode,0
    z.room=dest
    api.publish(z,now,notify)
end
return {sound=sound,vehicleSound=vehicleSound,silence=silence,
    listening=function(now) return now<awake or next(noises)~=nil end,
    sees=sees,plan=plan,sample=sample,index=index,free=free,pursue=pursue,closest=closest,valid=valid,remember=remember,turn=turn,sweep=sweep}
