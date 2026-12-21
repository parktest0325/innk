-- B125. Threats share a building's one breakable ground-floor window.
-- Geometry and timers live in the town. Clients receive the glass strength,
-- crossing endpoints and room transition, never paths or per-frame poses.
local api=...
local rooms,dist2,clear=api.rooms,api.distance2,api.clear
local halt,publish=api.halt,api.publish
local thump,climb,vault,bash=7,8,9,14
local abs,min,max,sqrt=math.abs,math.min,math.max,math.sqrt
local damaged={}
for id,r in pairs(rooms) do
    r.entrance={
        side=r.dx==1,
        street={x=r.gx+r.dx*.79,y=r.gy+r.dy*.79,room=0},
        floor={x=r.gx-r.dx*.82,y=r.gy-r.dy*.82,room=id},
    }
    local side=r.sill>=128
    local at=(r.sill%128)*.1
    local x,y=side and r.x+r.w or r.x+at,side and r.y+at or r.y+r.d
    local dx,dy=side and 1 or 0,side and 0 or 1
    r.window={
        side=side, x=x,y=y,glass=3, next=0,
        street={x=x+dx*.62,y=y+dy*.62,room=0},
        floor={x=x-dx*.64,y=y-dy*.64,room=id},
    }
end

-- B137. The centre of the gaze has no collision radius. Only tall
-- furnishings interrupt it. A low railing or table can still block a step.
local function intersects(x,y,dx,dy,a,b)
    local lo,hi=0,1
    if dx==0 then
        if abs(x)>a then return false end
    else
        local u,v=(-a-x)/dx,(a-x)/dx
        if u>v then u,v=v,u end
        lo,hi=max(lo,u),min(hi,v)
        if lo>=hi then return false end
    end
    if dy==0 then return abs(y)<=b end
    local u,v=(-b-y)/dy,(b-y)/dy
    if u>v then u,v=v,u end
    return u<hi and v>lo
end

local function opening(a,b,x,y,side,half)
    local u,v,du,dv=a.x-x,a.y-y,b.x-a.x,b.y-a.y
    if side then u,v,du,dv=v,u,dv,du end
    if dv<=0 or v>0 or v+dv<0 then return false end
    return abs(u-v/dv*du)<=half
end

local function visible(z,p)
    local x,y=z.x,z.y
    local dx,dy=p.x-x,p.y-y
    local r=rooms[z.room] or rooms[p.room]
    if r then
        if z.room~=p.room then
            if z.room~=0 and p.room~=0 then return false end
            -- Both intact glass and a broken opening pass sight. Only
            -- the latch determines whether the front door passes sight.
            local inside,outside=z,p
            if z.room==0 then inside,outside=p,z end
            local w=r.window
            if not (r.open and opening(inside,outside,r.gx,r.gy,r.dx==1,.70)) and
                not opening(inside,outside,w.x,w.y,w.side,1) then return false end
        end
        for _,f in ipairs(r.items) do
            if f[5] and intersects(x-r.x-(f[1]+f[3])*.5,y-r.y-(f[2]+f[4])*.5,dx,dy,
                (f[3]-f[1])*.5-api.radius,(f[4]-f[2])*.5-api.radius) then return false end
        end
        if z.room==p.room then return true end
    end
    -- A ray up to six metres visits at most four existing street cells.
    local floor=math.floor
    for i=floor(min(x,p.x)/6),floor(max(x,p.x)/6) do
        for j=floor(min(y,p.y)/6),floor(max(y,p.y)/6) do
            local key=i*128+j
            local shapes=api.cells[key]
            if shapes then
                for _,s in ipairs(shapes) do
                    if (s.cover or (s.home and s.home~=r)) and
                        intersects(x-s.x,y-s.y,dx,dy,s.a,s.b) then return false end
                end
            end
            local parked=api.parking[key]
            if parked then
                for _,v in pairs(parked) do
                    if v.van or p.sneaking then
                        local u,w=x-v.x,y-v.y
                        if intersects(u*v.c+w*v.s,w*v.c-u*v.s,dx*v.c+dy*v.s,dy*v.c-dx*v.s,
                            v.a,v.b) then return false end
                    end
                end
            end
        end
    end
    return true
end

-- A small visibility graph only for the room an intruder actually enters.
-- Edges are cached. Even a crowded shelf aisle can consume at most one
-- new path search per simulation tick. Normal pursuit needs no graph.
local function line(r,a,b)
    local x,y=a.x-r.x,a.y-r.y
    local dx,dy=b.x-a.x,b.y-a.y
    local ix=dx==0 and 1e9 or 1/dx
    local iy=dy==0 and 1e9 or 1/dy
    for _,q in ipairs(r.items) do
        local u,v=(q[1]-x)*ix,(q[3]-x)*ix
        if u>v then u,v=v,u end
        if v>0 and u<1 then
            local s,t=(q[2]-y)*iy,(q[4]-y)*iy
            if s>t then s,t=t,s end
            if t>0 and s<1 and s<v and u<t then return false end
        end
    end
    return true
end
local function corners(r)
    local nodes={}
    for _,q in ipairs(r.items) do
        for a=1,2 do
            for b=1,2 do
                local x=r.x+(a==1 and q[1]-.033 or q[3]+.033)
                local y=r.y+(b==1 and q[2]-.033 or q[4]+.033)
                if api.inside(r,x,y) then
                    nodes[#nodes+1]={x=x,y=y,room=r.id,edges={}}
                end
            end
        end
    end
    r.nodes=nodes
    return nodes
end
local function path(r,z,to)
    local nodes=r.nodes or corners(r)
    local best,prev,used={},{},{}
    local checks=0
    for i,q in ipairs(nodes) do
        if line(r,z,q) then best[i]=sqrt(dist2(z,q)) end
    end
    for _=1,#nodes do
        local at,score
        for i,d in pairs(best) do
            if not used[i] then
                local cost=d+sqrt(dist2(nodes[i],to))
                if not at or cost<score then at,score=i,cost end
            end
        end
        if not at then return end
        local a=nodes[at]
        if line(r,a,to) then
            local reverse={}
            while at do
                reverse[#reverse+1]=nodes[at]
                at=prev[at]
            end
            return reverse
        end
        used[at]=true
        for i,b in ipairs(nodes) do
            if not used[i] then
                local gap=a.edges[i]
                if gap==nil then
                    checks=checks+1
                    if checks>100 then return end
                    gap=line(r,a,b) and sqrt(dist2(a,b)) or false
                    a.edges[i],b.edges[at]=gap,gap
                end
                if gap then
                    local cost=best[at]+gap
                    if not best[i] or cost<best[i] then best[i],prev[i]=cost,at end
                end
            end
        end
    end
end
local nextSearch=-1
local function indoor(z,target,now)
    local r=rooms[z.room]
    if line(r,z,target) then
        z.route=nil
        return target
    end
    local route=z.route
    if route and route.room==z.room and dist2(route,target)<.81 then
        local n=#route
        if n>0 and dist2(z,route[n])<.0004 then route[n]=nil n=n-1 end
        if n>0 then return route[n] end
    end
    if now<nextSearch or now<(z.search or 0) then return end
    nextSearch=now+.02
    z.search=now+.21
    route=path(r,z,target)
    if route then
        route.x,route.y,route.room=target.x,target.y,z.room
        z.route=route
        return route[#route]
    end
    z.search=now+.8
end

-- Approach a pane from the pavement, going round the actual facade. A
-- visitor on the far side cannot be bitten through the corner of a house.
local function exterior(z,r,w)
    w=w or r.window
    local side=w.side
    local n=side and z.x-r.x-r.w or z.y-r.y-r.d
    if n> .28 then return w.street end
    local along=side and z.y-r.y or z.x-r.x
    local span=side and r.d or r.w
    local depth=side and r.w or r.d
    local offset=side and w.street.y-r.y or w.street.x-r.x
    local endPos
    if along<0 then endPos=-.48
    elseif along>span then endPos=span+.48
    elseif along+offset<span then endPos=-.48
    else endPos=span+.48 end
    local normal=.52
    if n< -depth and along>-.28 and along<span+.28 then normal=-depth-.48 end
    local pos=z.corner or {}
    z.corner=pos
    pos.x=r.x+(side and r.w+normal or endPos)
    pos.y=r.y+(side and endPos or r.d+normal)
    return pos
end

local function start(z,to,mode,id,now)
    -- For both crossing modes the displacement takes one second. Holding
    -- the origin in the collision state keeps hands and bites on one side.
    z.to,z.route=to,nil
    z.vx,z.vy=to.x-z.x,to.y-z.y
    z.mode,z.focus,z.wait=mode,id,now+1
    publish(z,now,true)
end
local function land(z,now)
    local dest=z.to
    z.to=nil
    if dest and clear(dest.room,dest.x,dest.y) then
        z.x,z.y,z.room=dest.x,dest.y,dest.room
    end
    z.hop=now+1.55
    z.search=0
    -- The landing costs time. A defender can knock a climber back.
    halt(z,4,now,z.mode==vault and .84 or .63)
end
-- B134. A physical opening has two approach points in one coordinate
-- system. An explicit door intent never supplies a new player coordinate.
local function occupied(r,b)
    if b.hp==0 or b.car or (b.room~=0 and b.room~=r.id) then return false end
    local dx,dy=b.x-r.gx,b.y-r.gy
    return abs(dx*r.dx+dy*r.dy)<.46 and abs(dx*r.dy+dy*r.dx)<1.10
end
-- B134. Only the infected actually leaning into this leaf can stumble
-- forward. No instant strike. The chase still checks cover on each step.
local function giveWay(r,now)
    local entry=r.entrance
    local z=entry.leaning
    entry.leaning,entry.hit=nil,nil
    if z and z.hp>0 and z.mode==bash and z.focus==r.id then
        halt(z,1,now,0)
        z.pressUntil=now+.52
    end
end
local function door(p,r,through,args,now)
    if p.car or (p.room~=0 and p.room~=r.id) then return api.denied(p.id,1) end
    local inside=p.room~=0
    if through and inside~=args.leave then return api.denied(p.id,1) end
    local dx,dy=p.x-r.gx,p.y-r.gy
    local n=(dx*r.dx+dy*r.dy)*(inside and -1 or 1)
    if n<-.01 or n>1.68 or abs(dx*r.dy+dy*r.dx)>1.12 then return api.denied(p.id,1) end
    local open=through or args.open
    if r.open~=open then
        if r.wood<=0 then return api.denied(p.id,28) end
        if not open then
            for _,o in pairs(api.people) do
                if occupied(r,o) then return api.denied(p.id,27) end
            end
            for _,z in ipairs(api.pack) do
                -- B133. An idle walker may have just moved into the opening.
                if z.wander~=0 and abs(z.x-r.gx)<2.6 and abs(z.y-r.gy)<2.6 then api.sample(z,now) end
                if occupied(r,z) then return api.denied(p.id,27) end
            end
        end
        if now<(r.turn or 0) then return api.denied(p.id,29) end
        r.open,r.turn=open,now+.26
        if not open then r.closedAt=now
        else
            giveWay(r,now)
            -- A person holding a direction can now cross on the next tick.
            -- Latching can also be the first action after spawning.
            if not p.tx and p.timeout and now<p.timeout and (p.dx~=0 or p.dy~=0) then
                api.moving[p.id]=true
            end
        end
        world.set(r.id,{open=open})
    end
    if through then
        -- B120. A guided route sets a real walk goal. Steering can
        -- interrupt it. A closing door can physically block this walk.
        local to=inside and r.entrance.street or r.entrance.floor
        p.tx,p.ty,p.timeout=to.x,to.y,now+3.5
        p.fresh,p.single=false,false
        api.moving[p.id]=true
    end
    return true
end

-- B144. A pane transmits a single impact from its actual position,
-- whether a player or an infected landed it. Restoration is silent.
local function glassHit(id,w,now)
    damaged[id]=now+90
    world.set(id,{glass=w.glass})
    api.sound(w.x,w.y,id,w.glass>0 and 12 or 21,now,w)
end

-- B125, B134. Open doors take priority. After seeing one close, a
-- pursuer puts its weight on it unless a broken window is closer.
local function doorway(z,r,now)
    local inside=z.room~=0
    local entry=r.entrance
    local goal=inside and entry.floor or entry.street
    local gap=dist2(z,goal)
    local dx,dy=z.x-r.gx,z.y-r.gy
    local along=abs(dx*r.dy+dy*r.dx)
    local n=abs(dx*r.dx+dy*r.dy)
    if r.open and along<.54 and n<1.03 then
        z.route=nil
        return inside and entry.street or entry.floor
    end
    if gap>.0225 then
        if inside then return indoor(z,goal,now) end
        return exterior(z,r,entry)
    end
    entry.leaning=z
    if z.mode~=bash or z.focus~=r.id then
        halt(z,bash,now,.93,r.id)
        return
    end
    if now<(entry.hit or 0) then z.wait=entry.hit return end
    r.wood=max(0,r.wood-(z.breed==3 and 2 or 1))
    entry.hit=now+.93
    r.open=r.wood==0
    world.set(r.id,{wood=r.wood,open=r.open})
    api.sound(r.gx,r.gy,r.id,r.open and 15 or 10,now,entry)
    if r.open then
        giveWay(r,now)
    else
        z.wait=entry.hit
    end
end
local function cross(z,r,now)
    local w=r.window
    local inside=z.room~=0
    local goal=inside and w.floor or w.street
    if r.open or ((r.wood<5 or r.closedAt and now-r.closedAt<20)
       and (w.glass>0 or dist2(z,inside and r.entrance.floor or r.entrance.street)<dist2(z,goal))) then
        return doorway(z,r,now)
    end
    -- Leave space for the one breaking the pane. Other pursuers pause
    -- a stride back until the sill is free. The focus/mode test releases
    -- the spot immediately on a shove, death, distraction or room rest.
    local gap=dist2(z,goal)
    local first=w.front
    if gap<1.96 and first and first~=z and first.focus==r.id and
       (first.mode==thump or first.mode==climb) then
        if z.mode~=3 then halt(z,3,now,.24) end
        return
    end
    if gap>.0121 or not api.reaches(z,goal,.12) then
        if inside then return indoor(z,goal,now) end
        return exterior(z,r)
    end
    if w.user or now<w.next then
        halt(z,3,now,w.user and .2 or w.next-now)
        return
    end
    w.front=z
    if w.glass>0 then
        if z.mode~=thump or z.focus~=r.id then
            halt(z,thump,now,.89,r.id)
            return
        end
        w.glass=w.glass-1
        glassHit(r.id,w,now)
        if w.glass>0 then
            w.next,z.wait=now+.89,now+.89
            return
        end
    end
    local to=inside and w.street or w.floor
    if not clear(to.room,to.x,to.y) then halt(z,3,now,.63) return end
    damaged[r.id],w.next=now+90,now+1.05
    start(z,to,climb,r.id,now)
end

-- One or two short collision probes at the end of a blocked move. Check
-- both sides and the whole span against every obstacle except that low
-- section. Tall walls, vehicles and perpendicular fences are never vaulted.
local function jump(z,target,x,y,now)
    if z.room~=0 or (z.hop and now<z.hop) then return false end
    local bucket=api.cells[api.cell(x,y)]
    if not bucket then return false end
    for _,b in ipairs(bucket) do
        if b.low and abs(x-b.x)<b.a+.26 and abs(y-b.y)<b.b+.26 then
            local vertical=b.a<b.b
            local n=vertical and z.x-b.x or z.y-b.y
            local aim=vertical and target.x-b.x or target.y-b.y
            local edge=vertical and b.a or b.b
            local tangent=vertical and abs(z.y-b.y) or abs(z.x-b.x)
            local half=vertical and b.b or b.a
            if n*aim<0 and abs(n)>=edge+.259 and tangent<half-.03 then
                local endPos=(n>0 and -1 or 1)*(edge+.45)-n
                local vx,vy=vertical and endPos or 0,vertical and 0 or endPos
                for i=1,6 do
                    if not api.outside(z.x+vx*i/6,z.y+vy*i/6,b) then return false end
                end
                start(z,{x=z.x+vx,y=z.y+vy,room=0},vault,b.low,now)
                return true
            end
        end
    end
    return false
end
local function upkeep(now,pack)
    for id,deadline in pairs(damaged) do
        if deadline<=now then
            local busy=rooms[id].window.user~=nil
            for _,z in ipairs(pack) do
                if z.hp>0 and (z.room==id or z.focus==id) then busy=true break end
            end
            if busy then damaged[id]=now+12
            else
                rooms[id].window.glass=3
                damaged[id]=nil
                world.set(id,{glass=3})
            end
        end
    end
end
-- B129. Both sides of a window share one frame and one glass counter.
-- The client only names an obstacle and says whether it expects to smash.
local actions={}
local function nearWindow(p,r)
    if p.room~=0 and p.room~=r.id then return false end
    local w=r.window
    local indoors=p.room==r.id
    local s=indoors and w.floor or w.street
    local dx,dy=p.x-s.x,p.y-s.y
    local along=w.side and dy or dx
    local normal=(w.side and dx or dy)*(indoors and -1 or 1)
    return normal>=-.37 and normal<=.66 and abs(along)<=.88 and api.reaches(p,s,1.13)
end
local function railLanding(p,b)
    if p.room~=0 then return end
    local vertical=b.a<b.b
    local n=vertical and p.x-b.x or p.y-b.y
    local tangent=vertical and abs(p.y-b.y) or abs(p.x-b.x)
    local half=vertical and b.b or b.a
    local edge=vertical and b.a or b.b
    if tangent>half-.08 or abs(n)<edge+.259 or abs(n)>edge+1.08 then return end
    local delta=(n>0 and -1 or 1)*(edge+.55)-n
    local vx,vy=vertical and delta or 0,vertical and 0 or delta
    for i=1,10 do
        if not api.outside(p.x+vx*i/10,p.y+vy*i/10,b) then return end
    end
    return {room=0,x=p.x+vx,y=p.y+vy}
end
local function cancel(p)
    local a=actions[p.id]
    if not a then return end
    actions[p.id]=nil
    if a.w and a.w.user==p then a.w.user=nil end
    if p.pose>=4 and p.pose<=6 then api.pose(p,0) end
end
local function crossPlayer(p,args,now,commit)
    local b,r=api.rails[args.target],rooms[args.target]
    local w=r and r.window
    local smash=args.smash
    local dest
    if r then
        if not nearWindow(p,r) then return api.denied(p.id,6) end
        if smash~=(w.glass>0) then return api.denied(p.id,22) end
        if not smash then
            if w.user or now<w.next or w.front and w.front.focus==r.id and
               w.front.mode==climb then return api.denied(p.id,23) end
            dest=p.room==0 and w.floor or w.street
        end
    elseif b and not smash then
        dest=railLanding(p,b)
        if not dest then return api.denied(p.id,24) end
    else return api.denied(p.id,6) end
    if dest and not clear(dest.room,dest.x,dest.y) then return api.denied(p.id,24) end
    local power=api.energy(p,now)
    local cost=smash and 17 or 14
    if power<cost then return api.denied(p.id,7) end
    api.place(p.id,p,p.x,p.y,p.room)
    local armed=p.gear[4]>0
    local duration=smash and (armed and 1.24 or .94) or w and 1.38 or 1.16
    p.power,p.spent=power-cost,now
    commit(p,now,duration)
    actions[p.id]={p=p,w=w,b=b,dest=dest,armed=armed,
        due=now+(smash and (armed and .4 or .26) or duration)}
    api.pose(p,smash and 6 or w and 5 or 4,args.target)
    if w and not smash then w.user=p end
    if smash then
        api.emit("wind",{actor=p.id,target=r.id,move=armed and 3 or 2,energy=p.power})
    else
        -- Reuse the two velocity fields for a single crossing displacement.
        world.set(p.id,{vx=api.cm(dest.x-p.x),vy=api.cm(dest.y-p.y)})
        api.emit("field",{actor=p.id,target=args.target,code=16,value=p.power})
    end
end
local function finish(a,now)
    local p,w=a.p,a.w
    local id=p.link
    local to=a.dest
    cancel(p)
    if not to then
        if w.glass==0 then return end
        w.glass=max(0,w.glass-(a.armed and 2 or 1))
        glassHit(id,w,now)
        if a.armed then
            p.gear[4]=p.gear[4]-1
            api.equip(p)
        elseif w.glass==0 then
            api.cut(p,now)
        end
        return
    end
    if not clear(to.room,to.x,to.y) or (a.b and not railLanding(p,a.b)) then
        api.place(p.id,p,p.x,p.y,p.room)
        return api.denied(p.id,24)
    end
    if w then damaged[id],w.next=now+90,now+.18 end
    api.place(p.id,p,to.x,to.y,to.room)
    if to.room~=0 then p.entered=now end
    if not p.resting then api.wake(p,now) end
end
local function tick(now)
    for _,a in pairs(actions) do
        if now>=a.due then finish(a,now) end
    end
end
return {visible=visible,door=door,indoor=indoor,cross=cross,land=land,jump=jump,upkeep=upkeep,
        crossPlayer=crossPlayer,tick=tick,cancel=cancel}
