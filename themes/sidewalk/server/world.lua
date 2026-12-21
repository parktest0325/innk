-- B109, B110. The town clock starts at 09:00. Each second advances one minute.
-- Each forecast row is {weather, intensity in percent, real seconds}.
local startMinute, clockRate = 9*60, 60
local sun, clouds, rain, storm, snow = 1, 2, 3, 4, 5
local forecast = {
    {sun, 88, 135}, {clouds, 65, 55}, {rain, 28, 45},
    {rain, 60, 60}, {storm, 94, 65}, {rain, 32, 45},
    {clouds, 80, 55}, {snow, 81, 100}, {clouds, 42, 60},
    {sun, 97, 100}
}

-- B102–B104. Layout uses metres. Only the wire uses centimetres.
-- +x goes down-right, +y goes down-left. The top corner anchors a lot.
local model = {
    mart=1, pharmacy=2, house=3, villa=4, diner=5, garage=6, hall=7,
    tree=10, bush=11, wall=12, car=13, van=14, lamp=15, pole=16, cone=17,
    crates=18, bench=19, paving=20, garden=21, fence=22, planter=23,
    bounds=30, streetX=31, streetY=32
}
local function cm(v) return math.floor(v*100+.5) end
local function milli(v) return math.floor(v*1000+.5) end
local function clamp(v,a,b) return math.max(a,math.min(b,v)) end
-- The room only sends a weather front. Wetness, snow and footprints are local.
-- A joining visitor needs the current phase even after the empty room slept.
local cycle, sky, nextFront, frontStart = 0, nil, 0, nil
local rainDamping=1
-- Normalize the theme settings once, including a blank or zero-length forecast.
clockRate=clamp(math.floor(clockRate),1,255)
if #forecast==0 then forecast={{sun,100,86400}} end
for _,entry in ipairs(forecast) do
    entry[1]=clamp(math.floor(entry[1]),sun,snow)
    entry[2]=clamp(math.floor(entry[2]),0,100)
    entry[3]=clamp(math.floor(entry[3]),1,4294967)
    cycle=cycle+entry[3]
end
local function updateSky(now)
    local age=now%cycle
    local index=1
    while index<#forecast and age>=forecast[index][3] do
        age=age-forecast[index][3]
        index=index+1
    end
    local row=forecast[index]
    -- B118. Rain and thunder mask ordinary footsteps.
    rainDamping=(row[1]==rain or row[1]==storm) and (1-row[2]*.0022) or 1
    local previous=forecast[index==1 and #forecast or index-1]
    local begin=math.floor(now-age+.5)
    local data={
        beat=math.floor(now*100)%60000,
        seconds=math.floor(startMinute*60+now*clockRate)%86400, rate=clockRate,
        weather=row[1], power=row[2], age=math.floor(age*1000),
        previous=begin==0 and 0 or previous[1], previousPower=begin==0 and 0 or previous[2]
    }
    if sky then world.set(sky,data,begin~=frontStart)
    else sky=world.spawn("sky",data) end
    frontStart,nextFront=begin,begin+row[3]
end
updateSky(0)

local border, radius = 52.5, .26
local rooms,cars,cells = {},{},{}
local people,moving,slots,engines = {},{},{},{}
local function cell(x,y) return math.floor(x/6)*128+math.floor(y/6) end

-- Walkers test one cell. A vehicle tests all cells touched by its rotated body.
local rails={} -- B129. Only low walls and fences have a vault ID.
local function obstacle(x,y,w,d,carsOnly,low)
    local b={x=x+w/2,y=y+d/2,a=w/2,b=d/2,c=1,s=0,carsOnly=carsOnly,low=low}
    if low then rails[low]=b end
    for i=math.floor((x-radius)/6),math.floor((x+w+radius)/6) do
        for j=math.floor((y-radius)/6),math.floor((y+d+radius)/6) do
            local k=i*128+j
            cells[k]=cells[k] or {}
            cells[k][#cells[k]+1]=b
        end
    end
    return b
end

-- B103. Each furnishing is both a local collision rectangle and a drawing
-- instruction. A chair or shelf is never simulated as a separate moving part.
local furniture = {
    shelf=1, cooler=2, till=3, medicine=4, counter=5, table=6, kitchen=7,
    bed=8, sofa=9, tv=10, wardrobe=11, bench=12, tyres=13, partition=14,
    seats=15, desk=16, plant=17, boxes=18, lowtable=19
}
local function furnish(r)
    local function item(name,x,y,w,d)
        local number=furniture[name]
        world.spawn("fixture",{block=r.block,model=number,x=cm(x),y=cm(y),w=cm(w),d=cm(d)})
        -- B137. Store height eligibility beside existing collision bounds.
        local tall=number==1 or number==2 or number==4 or number==11 or number==14
        r.items[#r.items+1]={x-radius,y-radius,x+w+radius,y+d+radius,tall}
    end
    local w,d,m=r.w,r.d,r.model
    if m==model.mart then
        item("cooler",.34,.23,w-2.12,.74)
        item("shelf",.36,1.44,.86,d-2.12)
        item("shelf",2.78,2.23,1.04,d-3.63)
        item("shelf",5.02,2.23,1.04,d-4.61)
        item("till",w-2.98,d-1.3,.94,.8)
        item("boxes",w-1.49,.39,1.06,.92)
    elseif m==model.pharmacy then
        item("medicine",.37,.23,w-2.56,.68)
        item("medicine",.31,1.14,.73,d-2.74)
        item("counter",2.4,2.72,w-2.9,.91)
        item("seats",2.08,d-1.21,2.98,.88)
        item("plant",w-1.25,d-1.25,.76,.76)
    elseif m==model.diner then
        item("kitchen",.29,.26,w-1.18,1.1)
        item("counter",.32,2.04,w*.53,.65)
        item("table",.63,3.36,1.39,1.91)
        item("table",2.88,3.36,1.41,1.91)
        item("cooler",w-1.19,.31,.84,1.26)
    elseif m==model.garage then
        item("bench",.28,.21,w-1.78,.95)
        item("tyres",w-1.29,.27,1.03,1.75)
        item("boxes",.28,d-2.14,.95,1.25)
        if w>5 then item("tyres",w-1.49,d-1.96,1.13,1.05) end
    elseif m==model.hall then
        item("desk",.68,1.82,w*.56,1.02)
        item("wardrobe",.34,.24,w*.49,.64)
        item("seats",w*.45,d-1.32,w*.39,.83)
        item("plant",w-1.4,.46,.79,.79)
    else
        item("kitchen",.23,.24,w*.42,.9)
        item("wardrobe",.33,1.34,.64,1.7)
        item("bed",w-2.34,.38,1.96,2.23)
        item("partition",w-2.83,.21,.19,2.5)
        if m==model.house then
            -- Keep an aisle between the partition and the living room table.
            item("tv",w*.33,w<7 and 1.99 or 1.65,1.52,.47)
            item("lowtable",d<6 and 2.98 or w*.42,d-2.51,d<6 and 1.17 or 1.42,1.03)
        else
            item("desk",w-1.42,d-2.72,.9,1.71)
        end
        item("sofa",w*.35,d-1.1,2.43,.82)
        item("plant",w-1.04,d-1.06,.65,.65)
    end
end

-- B125. Decimetres along the +Y facade, or along +X with bit 7 set.
-- These seven positions have a clear street approach and interior landing
-- for every variant of their shop, home or parking garage.
local sills={177,191,163,58,25,154,31}
local blocks=0
local function building(data,x,y,w,d)
    blocks=blocks+1
    data.block=blocks
    local m=data.model
    local side=m==model.pharmacy
    local door=1.22
    if side then door=1.6
    elseif m==model.mart or m==model.diner then door=w-1.6
    elseif m==model.garage then door=w/2 end
    data.side,data.door=side,cm(door)
    data.open,data.wood=false,5
    data.sill,data.glass=sills[m],3
    local id=world.spawn("building",data)
    local dx,dy=side and 1 or 0,side and 0 or 1
    local gx=x+(side and w or door)
    local gy=y+(side and door or d)
    local r={id=id,block=blocks,x=x,y=y,w=w,d=d,model=m,items={},sill=data.sill,
             gx=gx,gy=gy,dx=dx,dy=dy,open=false,wood=5}
    rooms[id]=r
    furnish(r)
    -- Reserve one landing by the entrance; a parked car cannot seal the door.
    obstacle(gx+dx*.79-.54,gy+dy*.79-.54,1.08,1.08,true)
    return r
end

local function lot(name,x,y,w,d,tone)
    local code=model[name]
    local data={model=code,x=cm(x),y=cm(y),w=cm(w),d=cm(d),tone=tone or 0}
    local room,low
    if code<=7 then
        room=building(data,x,y,w,d)
    else
        local id=world.spawn("lot",data)
        if code==model.wall or code==model.fence then low=id end
    end
    if code>=30 or code==20 or code==21 or code==17 then return end
    local shape=obstacle(x,y,w,d,false,low)
    if room then room.shell=shape shape.home=room
    elseif code==model.tree then shape.cover=true end
    return room
end
local function tree(x,y,t) lot("tree",x-.25,y-.25,.5,.5,t) end
local function bush(x,y,t) lot("bush",x-.38,y-.38,.76,.76,t) end
local function post(name,x,y,t) lot(name,x-.12,y-.12,.24,.24,t) end

-- B104, B112. Index the four cells within 3 m of a vehicle. This covers
-- the diagonal of a turned van, including the pedestrian clearance.
local parking={}
local function indexCar(v)
    local base=cell(v.x-3,v.y-3)
    if base==v.bucket then return end
    if v.bucket then
        -- Adjacent positions share two cells. Remove all old memberships first.
        for i=0,1 do
            for j=0,1 do parking[v.bucket+i*128+j][v.id]=nil end
        end
    end
    for i=0,1 do
        for j=0,1 do
            local k=i*128+j
            local b=parking[base+k]
            if not b then b={} parking[base+k]=b end
            b[v.id]=v
        end
    end
    v.bucket=base
end
-- B104. The centre of each car is also the origin for turning and stepping out.
local function car(x,y,heading,tone,van)
    local length,width=van and 4.6 or 4,van and 2.1 or 1.78
    local id=world.spawn("vehicle",{model=van and model.van or model.car,
        x=cm(x),y=cm(y),length=cm(length),width=cm(width),tone=tone,
        heading=milli(heading),speed=0,turn=0,driver=0})
    cars[id]={id=id,room=0,vehicle=true,van=van,x=x,y=y,a=length/2,b=width/2,angle=heading,
        c=math.cos(heading),s=math.sin(heading),driver=0,v=0,turn=0,elapsed=0}
    indexCar(cars[id])
end
local north= -math.pi/2

-- Streets, lots, buildings and street furniture. Empty spaces are intentional.
lot("bounds",-border,-border,border*2,border*2)
for _,n in ipairs({-28,0,28}) do
    lot("streetX",-70,n-3.6,140,7.2)
    lot("streetY",n-3.6,-70,7.2,140)
end

-- B121. Keep the four supply runs tied to the actual floor plans.
-- Slots 5, 6, 7 are the receiver, battery and fuse respectively.
local crossing,market,northRun,southRun={},{},{},{}
-- North corner: convenience store and service alley.
lot("paving",-22.4,-22.4,16.8,16.8)
crossing[5]=lot("mart",-15.3,-12.9,9.2,6.8)
lot("crates",-13.3,-6.05,1.6,.65)
lot("planter",-11.42,-5.94,1.9,.55,1)
lot("villa",-21.6,-21.6,7.6,6.7,1)
market[7]=lot("garage",-12.4,-21.4,6.2,5.3,2)
lot("wall",-22,-14,.28,7.7)
car(-17.65,-9,math.pi/2,1,true)
tree(-15.9,-6.8,1)
tree(-6.4,-14.7,0)
bush(-20.5,-7.4)
post("pole",-5.1,-5.35)
post("lamp",-10.4,-4.18,1)
car(-13.8,-2.48,0,0)

-- West corner: pharmacy, small houses and a parking bay.
lot("paving",-16,5.55,10.5,16.8)
crossing[6]=lot("pharmacy",-13.45,6.25,7.1,8.1)
lot("planter",-6.2,10.53,.5,1.6,2)
lot("house",-21.9,6.5,6.6,6.7,2)
lot("wall",-19.5,14.2,4.8,.23,1)
lot("villa",-21.2,16.4,8.6,5.5,0)
lot("fence",-11,21.7,5.4,.2)
tree(-14.8,5.4,0)
tree(-6.2,15.8,2)
tree(-12,20.8,1)
car(-9.5,17.5,math.pi/2,0)
post("lamp",-4.55,5.4,4)
post("pole",-5,16.9)
lot("cone",-5.1,8.9,.35,.35)
lot("cone",-4.5,9.6,.35,.35)

-- East corner: red tile roofs, a courtyard and a workshop.
lot("garden",5.6,-22,16.6,16.4)
lot("house",7.9,-15.3,8.4,6.75,0)
lot("wall",6.1,-16,.22,9.65,1)
lot("wall",6.3,-6.55,4.2,.22,1)
lot("wall",12.1,-6.55,5.3,.22,1)
lot("garden",10.6,-8.55,1.55,3,2)
crossing[7]=lot("garage",17.8,-12.3,4.1,5.3,1)
market[5]=lot("hall",12.4,-21.65,8,5,1)
tree(7.5,-7.4,2)
tree(15.9,-6.8,0)
tree(6.7,-19.9,0)
bush(10.08,-6.99,1)
bush(13.3,-7.1)
bush(14.3,-7.25,2)
post("pole",5.1,-5.2,5)
post("lamp",4.34,-12,2)
car(2.55,-15.2,math.pi/2,1)
car(10.8,2.42,math.pi,2)

-- South corner: leave a green for the next round of map editing.
lot("garden",5.55,5.55,16.9,16.9,1)
lot("fence",6.15,6.1,.2,4.8,1)
lot("fence",6.15,6.1,4.95,.2,1)
lot("bench",7.4,7.4,2.3,.62)
lot("garden",11.1,5.64,1.7,10.8,2)
lot("garden",5.62,11.7,15,1.6,2)
market[6]=lot("diner",15.2,7.3,6.6,6.8)
lot("house",7.1,15.5,7.8,5.6,1)
tree(6.85,10.25,1)
tree(13.85,6.8,0)
tree(16.1,16,2)
tree(19.2,19.8,1)
bush(6.9,7.2,0)
bush(7.2,8.3,2)
bush(9.5,6.6,1)
bush(10.5,6.8,2)
post("lamp",8.95,4.27,3)
post("pole",5.1,17.2)
car(-2.27,8.85,north,3)

-- Neighbouring blocks across the smaller streets.
for i=-1,2 do
    for j=-1,2 do
        if i==-1 or j==-1 or i==2 or j==2 then
            local x,y = (i-1)*28+5.7, (j-1)*28+5.7
            local tone = (i*3+j*2)%4
            lot("garden",x,y,16.6,16.6,tone%2)
            if tone==0 then
                local diner=lot("diner",x+1,y+1,7.6,6.4,1)
                local garage=lot("garage",x+10,y+1,5.6,6.5)
                if i==2 and j==-1 then northRun[7]=garage
                elseif i==2 and j==1 then southRun[5]=diner
                elseif i==0 and j==2 then southRun[7]=garage end
            elseif tone==1 then
                local hall=lot("hall",x+.8,y+1,10,7,2)
                if i==-1 and j==0 then northRun[5]=hall end
            else
                local house=lot("house",x+1,y+1,7.7,6.6,tone)
                if i==1 and j==2 then southRun[6]=house end
            end
            if tone~=1 then
                local villa=lot("villa",x+7.8,y+9.3,8.2,6.7,tone)
                if i==0 and j==-1 then northRun[6]=villa end
            end
            lot("wall",x+1,y+15.6,5.5,.22,tone)
            tree(x+1.65,y+13.7,tone)
            tree(x+5.5,y+10.6,(tone+1)%3)
            if tone~=0 then tree(x+13,y+4.3,1) end
            bush(x+3,y+14.6,tone)
            post("lamp",x-1.35,y+8.25,0)
        end
    end
end
for _,n in ipairs({-28,28}) do
    post("pole",-5.1,n-5.2)
    post("pole",5.1,n-5.2)
    post("pole",n-5.1,5.2)
    post("pole",n-5.1,-5.2)
    car(n+2.4,12,north,1)
    car(-15,n-2.4,0,2)
end

-- B103. Inside and outside share map coordinates but have separate obstacles.
local abs=math.abs
local function inside(r,x,y)
    x,y=x-r.x,y-r.y
    if x<.36 or y<.36 or x>r.w-.36 or y>r.d-.36 then return false end
    for _,b in ipairs(r.items) do
        if x>b[1] and x<b[3] and y>b[2] and y<b[4] then return false end
    end
    return true
end

local function nearCar(car,x,y,padding)
    local dx,dy=x-car.x,y-car.y
    return abs(dx*car.c+dy*car.s)<car.a+padding and abs(dy*car.c-dx*car.s)<car.b+padding
end
local function outside(x,y,except)
    if abs(x)>border or abs(y)>border then return false end
    local key=cell(x,y)
    local bucket=cells[key]
    if bucket then
        for _,b in ipairs(bucket) do
            if not b.carsOnly and b~=except and abs(x-b.x)<b.a+radius and abs(y-b.y)<b.b+radius then return false,b end
        end
    end
    local carsHere=parking[key]
    if carsHere then
        for _,c in pairs(carsHere) do
            if nearCar(c,x,y,radius) then return false end
        end
    end
    return true
end
-- B134. Room is a derived floor tag. The narrow strip spans the
-- inner wall inset and outer collision radius. No position jump.
local function surface(room,x,y)
    local r
    if room==0 then
        local free,b=outside(x,y)
        if free then return 0 end
        r=b and b.home
    else
        r=rooms[room]
        if inside(r,x,y) then return room end
    end
    if not r or not r.open then return end
    local dx,dy=x-r.gx,y-r.gy
    local n=dx*r.dx+dy*r.dy
    if math.abs(dx*r.dy+dy*r.dx)>.60 or n< -.5 or n>.5 then return end
    if n< -.36 and not inside(r,x,y) then return end
    if cm(n)<0 then return r.id end
    if outside(x,y,r.shell) then return 0 end
end
local function clear(room,x,y)
    return surface(room,x,y)==room
end
-- B113. Keep gameplay bursts within the shared frame's event budget.
local eventCount=0
local function emit(name,payload)
    if eventCount<248 then
        world.emit(name,payload)
        eventCount=eventCount+1
    end
end
local function denied(id,reason)
    emit("denied",{player=id,reason=reason})
end
-- B114, B132. Settle a single stamina clock only when exertion changes.
-- Clients count down from that point, so a sprint has no per-step packets.
local function energy(p,now)
    local age=math.max(0,now-p.spent)
    if p.burst then return math.max(0,p.power-math.ceil(age*21)) end
    return math.min(100,p.power+math.floor(age*18))
end
local function exert(p,active,now)
    if p.burst==active then return end
    p.power,p.spent=energy(p,now),now
    p.burst=active
    world.set(p.id,{effort=(active and 128 or 0)+p.power,x=cm(p.x),y=cm(p.y)})
end
local swings={}
local function place(id,p,x,y,room)
    swings[id],p.aim=nil,nil
    moving[id]=nil
    p.dx,p.dy,p.tx,p.ty,p.fresh,p.single=0,0,nil,nil,false,false
    if p.burst then exert(p,false,world.time()) end
    p.sprint=false
    p.x,p.y,p.room,p.vx,p.vy,p.elapsed=x,y,room,0,0,0
    world.set(id,{x=cm(x),y=cm(y),room=room,vx=0,vy=0})
end
-- B104. Test all four axes of two oriented rectangles. The same formula works
-- for an axis-aligned wall by giving it a unit x axis (1,0).
local function overlap(v,b)
    local dx,dy=b.x-v.x,b.y-v.y
    local c=abs(v.c*b.c+v.s*b.s)
    local s=abs(v.s*b.c-v.c*b.s)
    return abs(dx*v.c+dy*v.s)<v.a+b.a*c+b.b*s and
           abs(dy*v.c-dx*v.s)<v.b+b.a*s+b.b*c and
           abs(dx*b.c+dy*b.s)<b.a+v.a*c+v.b*s and
           abs(dy*b.c-dx*b.s)<b.b+v.a*s+v.b*c
end
local function roadClear(v)
    local w=abs(v.c)*v.a+abs(v.s)*v.b
    local d=abs(v.s)*v.a+abs(v.c)*v.b
    local x,y=v.x,v.y
    if abs(x)+w>border or abs(y)+d>border then return false end
    for i=math.floor((x-w)/6),math.floor((x+w)/6) do
        for j=math.floor((y-d)/6),math.floor((y+d)/6) do
            local bucket=cells[i*128+j]
            if bucket then
                for _,b in ipairs(bucket) do
                    if abs(x-b.x)<w+b.a and abs(y-b.y)<d+b.b and overlap(v,b) then return false end
                end
            end
        end
    end
    for _,other in pairs(cars) do
        if other~=v and abs(x-other.x)<6 and abs(y-other.y)<6 and overlap(v,other) then return false end
    end
    for _,p in pairs(people) do
        if not p.car and p.pose~=7 and p.room==0 and abs(p.x-x)<3 and abs(p.y-y)<3 and nearCar(v,p.x,p.y,radius) then return false end
    end
    return true
end

local function report(v,notify)
    world.set(v.id,{x=cm(v.x),y=cm(v.y),heading=milli(v.angle),
        speed=cm(v.v),turn=milli(v.turn),driver=v.driver},notify)
    if notify then v.elapsed=0 end
end
local function release(v)
    engines[v.id]=nil
    v.v,v.turn,v.driver,v.throttle,v.steer=0,0,0,0,0
    v.exit,v.brake,v.changed=false,false,false
    report(v,true)
end

-- No driver state is accepted from a client. Step out only on a free surface.
local function dismount(v)
    local id=v.driver
    local p=people[id]
    for _,offset in ipairs({{.28,-v.b-.65},{.28,v.b+.65},{-.81,-v.b-.64},
                             {-.81,v.b+.64},{-v.a-.65,0},{v.a+.65,0}}) do
        local x=v.x+offset[1]*v.c-offset[2]*v.s
        local y=v.y+offset[1]*v.s+offset[2]*v.c
        if outside(x,y) then
            release(v)
            p.car=nil
            place(id,p,x,y,0)
            return
        end
    end
    v.exit=false
    denied(id,3)
end

local function seat(id,p,v,leaving)
    if leaving then
        if p.car~=v or v.driver~=id then return end
        if v.v==0 then return dismount(v) end
        v.exit,v.changed=true,true
        return
    end
    if p.car or p.room~=0 then return end
    if v.driver~=0 then return denied(id,2) end
    if not nearCar(v,p.x,p.y,1.38) then return denied(id,1) end
    -- A wall between an avatar and the side of the car blocks boarding.
    local dx,dy=p.x-v.x,p.y-v.y
    local a=clamp(dx*v.c+dy*v.s,-v.a,v.a)
    local b=clamp(dy*v.c-dx*v.s,-v.b,v.b)
    local ux,uy=v.x+a*v.c-b*v.s-p.x,v.y+a*v.s+b*v.c-p.y
    local parts=math.ceil(math.sqrt(ux*ux+uy*uy)/.12)
    for i=1,parts-1 do
        local x,y=p.x+i*ux/parts,p.y+i*uy/parts
        if nearCar(v,x,y,radius+.01) then break end
        if not outside(x,y) then return denied(id,3) end
    end
    v.driver,p.car=id,v
    -- Park the dormant pedestrian record at the boarding point. While seated
    -- the vehicle is the only source of movement, also for late arrivals.
    place(id,p,p.x,p.y,0)
    report(v,true)
end

local function drive(v,args)
    local gas,steer,brake=args.throttle,args.steer,args.brake
    if v.exit or abs(gas)>1 or abs(steer)>1 then return end
    if gas~=v.throttle or steer~=v.steer or brake~=v.brake then v.changed=true end
    v.throttle,v.steer,v.brake=gas,steer,brake
    v.timeout=world.time()+1.2
    engines[v.id]=v
end
local function approach(value,goal,step)
    return value+clamp(goal-value,-step,step)
end
local function integrate(v,dt,now)
    local old=v.v
    local brake=v.brake or v.exit or now>=v.timeout
    local gas=brake and 0 or v.throttle
    local max=gas>0 and 12.5 or 5.5
    local accel=(brake and 16) or (gas*old<0 and 12) or (gas==0 and 6.2) or 5.6
    local speed=approach(old,gas*max,accel*dt)
    local turn=clamp(speed*.31,-1.78,1.78)*v.steer
    local count=math.max(1,math.ceil(abs(speed)*dt/.36))
    for _=1,count do
        local angle,c,s,x,y=v.angle,v.c,v.s,v.x,v.y
        v.angle=(angle+turn*dt/count+math.pi)%(2*math.pi)-math.pi
        v.c,v.s=math.cos(v.angle),math.sin(v.angle)
        v.x,v.y=x+v.c*speed*dt/count,y+v.s*speed*dt/count
        if not roadClear(v) then
            v.angle,v.c,v.s,v.x,v.y=angle,c,s,x,y
            speed,turn=0,0
            break
        end
    end
    v.elapsed=v.elapsed+dt
    indexCar(v)
    -- Acceleration and turns need shorter predictions than cruise control.
    local changing=(speed~=old or turn~=0)
    local notify=v.changed or speed==0 or (old==0 and speed~=0)
        or v.elapsed>=(changing and .145 or .49)
    v.v,v.turn,v.changed=speed,turn,false
    report(v,notify)
    if speed==0 then
        engines[v.id]=nil
        if v.exit then dismount(v) end
    end
end

-- B131, B132. Stance and a committed swing take precedence over speed.
local function movementSpeed(p,now)
    if p.holder then return p.holder.breed==3 and .23 or .38 end
    if p.sneaking then return 1.34 end
    if now<p.braced then return 1.85 end
    if p.sprint and not p.exhausted then
        local reserve=energy(p,now)
        if p.burst and reserve>0 or reserve>=20 then return 6.8 end
        p.exhausted=true
    end
    return 4.6
end
local function bound(v) return math.max(-border,math.min(border,v)) end
-- B102, B111. Integrate every step here. Refresh the projected position
-- when other player stats change or a late visitor asks for a full snapshot.
local function stats(p,patch)
    if moving[p.id] then patch.x,patch.y=cm(p.x),cm(p.y) end
    world.set(p.id,patch)
end
-- B111–B121. One survival simulation per town. All distances here are metres.
-- Intent is the only client input. Timers and AI state stay out of the roster.
local survival = {}
do
    local meds,drink,bell,bat,alarm=1,2,3,4,8
    local tools,snare,vaccine=9,10,11
    local limits={4,4,3,12,[tools]=3,[vaccine]=2}
    local traps={}
    local hearing=1
    local stock,loose,waiting,alarms={},{},{},{}
    local looseCount=0
    local engaged,infected,pack={},{},{}
    local nextCheck=0
    local radio={x=4.18,y=-2.8,room=0,parts=0,stage=0,hp=100,wins=0}
    local function distance2(a,b)
        local dx,dy=a.x-b.x,a.y-b.y
        return dx*dx+dy*dy
    end

    -- B113. Short reach checks use the same expanded walls as the walker.
    local function reaches(a,b,range)
        if not b then return false end
        local d=distance2(a,b)
        if d>range*range then return false end
        local room=a.room
        if room~=b.room then
            local r=rooms[room] or rooms[b.room]
            if not r or not r.open or (room~=0 and b.room~=0) then return false end
        end
        local steps=math.ceil(math.sqrt(d)/.20)
        for i=1,steps-1 do
            room=surface(room,a.x+(b.x-a.x)*i/steps,a.y+(b.y-a.y)*i/steps)
            if not room then return false end
        end
        return room==b.room or surface(room,b.x,b.y)==b.room
    end
    local function effect(p,target,code,value)
        emit("field",{actor=p.id,target=target,code=code,value=value})
    end
    local function impact(actor,target,move,damage,energy)
        emit("impact",{actor=actor,target=target,move=move,damage=damage,energy=energy or 0})
    end

    -- B111, B117. One 16-bit bag. Two bits each for bells and tools.
    local function equip(p)
        local g=p.gear
        stats(p,{vials=g[vaccine],gear=g[1]+(p.sneaking and 8 or 0)+16*g[2]+256*g[3]+1024*g[tools]+4096*g[4]})
    end
    local function supply(x,y,room,item,amount)
        local id=world.spawn("supply",{x=cm(x),y=cm(y),room=room,item=item,amount=amount})
        local o={id=id,x=x,y=y,room=room,item=item,amount=amount}
        stock[id]=o
        return o
    end
    local function kit(x,y,item)
        supply(x,y,0,item,item==bat and limits[bat] or 1)
    end
    kit(-.36,1.58,bat)
    kit(2.75,2.56,meds)
    kit(-3.8,-1.07,drink)
    kit(2.05,-5.54,bell)
    kit(-8.02,-3.76,meds)
    kit(-4.22,11.2,bat)
    kit(-1.1,13.56,drink)
    kit(8.46,4.63,tools)
    kit(11.43,-4.8,meds)
    kit(-19.5,1.07,bell)
    kit(1.74,-20.5,bat)
    kit(-28.4,-1.05,bat)
    kit(-1.22,-30.8,meds)
    kit(28.7,1.1,drink)
    kit(-1.2,29.4,bat)
    kit(25.4,-26.7,meds)
    kit(-26,-26.4,tools)
    kit(29.2,30.66,bell)
    kit(-28.25,29.45,tools)

    -- Every interior has a supply near a clear aisle. Three marked rooms
    -- share their parts immediately so a departing carrier cannot lock a run.
    local cacheByModel={drink,meds,meds,bell,drink,tools,meds}
    for id,r in pairs(rooms) do
        local x,y=r.gx-r.dx*.82,r.gy-r.dy*.82
        for _,offset in ipairs({{1.42,0},{1.14,.75},{1.14,-.75},{0,1.32},{0,-1.32},{.82,0},{0,0}}) do
            local a=x-r.dx*offset[1]+r.dy*offset[2]
            local b=y-r.dy*offset[1]+r.dx*offset[2]
            if inside(r,a,b) then
                local item=cacheByModel[r.model]
                supply(a,b,id,item,item==bat and limits[bat] or 1)
                break
            end
        end
    end

    -- B121. A successful broadcast sends the next team to new streets.
    -- Reuse three slots. Only a successful cooldown moves the targets.
    local runs={crossing,market,northRun,southRun}
    local parts={}
    local function deliver()
        local run=runs[1+radio.wins%#runs]
        for item=5,7 do
            local r=run[item]
            local x,y=r.gx-r.dx*1.26,r.gy-r.dy*1.26
            local o=parts[item]
            if o then
                o.x,o.y,o.room,o.empty=x,y,r.id,false
                world.set(o.id,{x=cm(x),y=cm(y),room=r.id,amount=1})
            else
                parts[item]=supply(x,y,r.id,item,1)
            end
        end
    end
    deliver()

    -- B115. 0 collecting/ready, 1 on air, 2 rescued, 3 retry delay.
    radio.id=world.spawn("relay",{x=cm(radio.x),y=cm(radio.y),parts=0,stage=0,
        integrity=100,remaining=0,wins=0})
    local function syncRadio(now,notify)
        local left=math.max(0,(radio.deadline or 0)-now)
        world.set(radio.id,{parts=radio.parts,stage=radio.stage,integrity=radio.hp,
            remaining=math.ceil(left*1000),wins=radio.wins},notify)
    end

    -- At most 18 temporary slots, including gifts, salvage and decoys.
    -- They never evict a map object, even at the 100-player cap.
    local function scatter(p,item,amount,now)
        if looseCount>=18 then return false end
        local o=supply(p.x,p.y,p.room,item,amount)
        looseCount=looseCount+1
        loose[o.id]=now+(item==alarm and 7 or item==vaccine and 90 or 55)
        if item==alarm then alarms[o.id]=o end
        if item==snare then
            o.owner,o.armed=p.id,now+.4
            traps[o.id]=o
            loose[o.id]=now+30
        end
        return o
    end
    local function removeSlot(id)
        loose[id],alarms[id],stock[id],traps[id]=nil,nil,nil,nil
        looseCount=looseCount-1
        world.remove(id)
    end
    local function take(p,id,now)
        local o=stock[id]
        if not o or o.empty or o.item==alarm or o.item==snare then return denied(p.id,5) end
        if not reaches(p,o,1.95) then return denied(p.id,6) end
        local k=o.item
        if k>=5 and k<=7 then
            radio.parts=radio.parts | (1 << (k-5))
            syncRadio(now,true)
        else
            if p.gear[k]+o.amount>limits[k] then return denied(p.id,8) end
            p.gear[k]=p.gear[k]+o.amount
            equip(p)
        end
        if loose[id] then removeSlot(id)
        else
            o.empty=true
            world.set(id,{amount=0})
            if limits[k] then waiting[id]=now+(k==bat and 55 or 38) end
        end
        effect(p,id,1,k)
    end
    local function drop(p,k,now)
        local n=p.gear[k]
        if not n or n<1 then return denied(p.id,9) end
        local amount=k==bat and n or 1
        local o=scatter(p,k,amount,now)
        if not o then return denied(p.id,11) end
        p.gear[k]=n-amount
        equip(p)
        effect(p,o.id,2,k)
    end

    -- B123, B124. Collapse is shared by contact, bleeding and infection.
    -- B126–B130. Pose is an exclusive physical state. The link is
    -- meaningful only for this state, not a client-selected destination.
    local care,breach,encounter,hunt
    local function pose(p,code,link)
        p.pose,p.link=code,link or 0
        stats(p,{pose=p.pose,link=p.link})
    end
    local function collapse(p,now)
        if p.car then
            local v=p.car
            dismount(v)
            if p.car then
                -- The six regular exits can all be blocked by parked cars.
                release(v)
                p.car=nil
                for i=1,120 do
                    local r=math.sqrt(i)*.61
                    local x,y=v.x+math.cos(i*2.4)*r,v.y+math.sin(i*2.4)*r
                    if outside(x,y) then p.x,p.y=x,y break end
                end
            end
        end
        encounter.cancel(p,now)
        breach.cancel(p)
        p.hp,p.recoverAt=0,now+3
        place(p.id,p,p.x,p.y,p.room)
        stats(p,{hp=0})
        engaged[p.id]=nil
        -- B130. Death ends the incubation even if blood loss came first.
        if p.deadline then p.deadline=now end
        care.pause(p,now)
        if p.deadline then
            -- B130. The person and the AI never occupy two visible bodies.
            local successor=hunt.turn(p,now)
            p.recoverAt=now+4
            pose(p,7,successor)
            effect(p,successor,13,0)
        else pose(p,0) end
    end
    care=modules.wounds({stats=stats,collapse=collapse,effect=effect})
    local function wake(p,now)
        p.resting=false
        if p.hp>0 and p.paused then care.resume(p,now) end
        -- B127. Waking from a reading pause can resume an ongoing hold
        -- even when the original footstep was at the edge of the plaza.
        if p.holder then hunt.remember(p.holder,p,now) end
        if p.hp>0 and (p.huntedUntil>now or not p.car and
           (p.room~=0 or p.x*p.x+p.y*p.y>7.84)) then
            p.activeUntil=now+25
            engaged[p.id]=p
        else
            engaged[p.id]=nil
        end
    end
    survival.walked=wake
    local function reset(p,now)
        p.sneaking,p.loudUntil=false,0
        -- B128. A player at spawn can hit a pursuer before making a first step.
        p.resting,p.pose,p.link,p.huntedUntil,p.activeUntil=false,0,0,0,0
        p.life=(p.life or 0)+1
        p.braced,p.freeUntil,p.unsteady,p.balance=0,0,0,0
        p.hp,p.gear,p.kills=100,{0,0,0,0,[tools]=0,[vaccine]=0},0
        care.reset(p)
        p.power,p.spent,p.ready,p.immune,p.protected=100,now,0,0,0
        p.sprint,p.burst,p.exhausted=false,false,false
        world.set(p.id,{hp=100,gear=0,kills=0,vials=0,effort=100,body=0,virus=0,pose=0,link=0})
    end
    function survival.join(id,p)
        local now=world.time()
        p.id=id
        reset(p,now)
        if radio.stage~=0 then syncRadio(now,false) end
    end
    function survival.leave(id)
        local p=people[id]
        encounter.cancel(p,world.time())
        breach.cancel(p)
        care.forget(id)
        swings[id],engaged[id]=nil,nil
    end
    -- B117. Tools have mutually exclusive uses. Charge only on success.
    local function repair(p)
        if p.gear[tools]==0 then return denied(p.id,9) end
        if p.gear[bat]==0 then return denied(p.id,15) end
        if p.gear[bat]>=limits[bat] then return denied(p.id,10) end
        local n=math.min(6,limits[bat]-p.gear[bat])
        p.gear[bat]=p.gear[bat]+n
        p.gear[tools]=p.gear[tools]-1
        equip(p)
        effect(p,p.id,9,n)
    end
    local function consume(p,k,now,slot)
        if not p.gear[k] or k==bat or p.gear[k]==0 then return denied(p.id,9) end
        local value,target=0,p.id
        if k==meds then
            if not care.dress(p,slot or 0,now) then
                if slot then return denied(p.id,18) end
                if p.hp>=100 then return denied(p.id,10) end
            end
            value=math.min(45,100-p.hp)
            p.hp=p.hp+value
            stats(p,{hp=p.hp})
        elseif k==vaccine then
            if not care.cure(p,now) then return denied(p.id,19) end
        elseif k==drink then
            value=100-energy(p,now)
            if value==0 then return denied(p.id,10) end
            p.power,p.spent=100,now
        else
            if p.room~=0 then return denied(p.id,12) end
            local o=scatter(p,k==tools and snare or alarm,1,now)
            if not o then return denied(p.id,11) end
            target=o.id
        end
        p.gear[k]=p.gear[k]-1
        equip(p)
        effect(p,target,k==vaccine and 12 or k==tools and 8 or k+2,value)
    end
    local function recover(p,now)
        if p.hp>0 then return end
        if now<p.recoverAt then return denied(p.id,13) end
        for i=0,40 do
            local r=math.sqrt(i)*.58
            local x,y=r*math.cos(i*2.4),r*math.sin(i*2.4)
            if outside(x,y) then
                reset(p,now)
                place(p.id,p,x,y,0)
                p.protected=now+3
                effect(p,p.id,7,100)
                return
            end
        end
        denied(p.id,3)
    end
    local function aid(p,id,now)
        local other=people[id]
        if not other or other.hp>0 or not reaches(p,other,2) then return denied(p.id,6) end
        if other.pose==7 then return denied(p.id,26) end
        if p.gear[meds]==0 then return denied(p.id,9) end
        p.gear[meds]=p.gear[meds]-1
        equip(p)
        care.revive(other,now)
        other.hp,other.protected=55,now+3
        other.power,other.spent=100,now
        world.set(id,{hp=other.hp})
        effect(p,id,6,other.hp)
    end
    local function hurt(p,damage,now,kind)
        if p.hp==0 or p.car or p.protected>now then return 0 end
        damage=math.min(p.hp,damage)
        p.hp=p.hp-damage
        p.protected=now+.86
        -- B138. Only this damage path is a zombie contact.
        care.injure(p,kind,now,nil,true)
        if p.hp==0 then collapse(p,now)
        else stats(p,{hp=p.hp}) end
        return damage
    end

    -- B112. Shambler, sprinter, heavy. Motion is divided into four groups
    -- and extrapolated by each browser. No decisions for a sleeping town.
    -- B124. The fourth silhouette is a vaccine courier.
    local health={60,42,105,68,60}
    local speed={1.17,2.08,.87,1.37,1.25}
    local breath={1.36,1.02,1.8,1.34,1.38}
    local dormant,chase,windup,recovering,stagger,fallen,bait=0,1,2,3,4,5,6
    local function spawn(x,y,breed,reserve,room)
        local hp=reserve and 0 or health[breed]
        local mode=reserve and fallen or dormant
        local id=world.spawn("infected",{x=cm(x),y=cm(y),vx=0,vy=0,
            breed=breed,hp=hp,mode=mode,focus=0,room=room or 0,wander=0})
        local z={id=id,x=x,y=y,room=room or 0,homeX=x,homeY=y,vx=0,vy=0,hp=hp,
            mode=mode,breed=breed,focus=0,side=id%2==0 and 1 or -1,
            reserve=reserve,report=0,wait=0,ram=0,wander=0}
        infected[id]=z
        pack[#pack+1]=z
        return z
    end
    spawn(-.6,-8.6,1)
    spawn(-8.7,.88,1)
    spawn(7.72,-.9,3)
    spawn(1.34,10.7,2)
    spawn(-14.6,3.88,4)
    spawn(-3.8,-18.6,4)
    spawn(15.3,-2.1,4)
    spawn(4.2,-18,2)
    spawn(-4,20.4,4)
    spawn(19.2,4.1,1)
    spawn(-27.1,-9,4)
    spawn(-29,15,2)
    spawn(1.9,-30,1)
    spawn(27.5,4.9,4)
    spawn(13.8,28.6,1)
    spawn(-1.1,29,1)
    spawn(-27.9,28.9,3)
    spawn(29,-27,2)
    spawn(-29,-26,1)
    spawn(27.1,29.2,1)
    spawn(-45.7,.9,2)
    spawn(42.1,-.5,1)
    spawn(.53,-44,3)
    spawn(-.16,44.5,2)
    -- B115. Reserve slots prevent wave spawns from churning the map.
    spawn(3.7,-11.8,1,1)
    spawn(14.6,-2,1,1)
    spawn(-7.8,-.82,2,2)
    spawn(.12,9.6,1,2)
    spawn(13.25,-1.23,3,2)

    local function publish(z,now,notify)
        if notify then z.report=now end
        if z.mode~=dormant then z.wander=0 end
        hunt.index(z)
        local roaming=z.wander~=0
        world.set(z.id,{x=cm(roaming and z.ox or z.x),y=cm(roaming and z.oy or z.y),
            wander=z.wander,vx=cm(z.vx),vy=cm(z.vy),
            -- B127. Do not send a wind-up type, timer or intended victim.
            mode=z.mode==windup and chase or z.mode,
            focus=z.mode==windup and 0 or z.focus,hp=z.hp,room=z.room},notify)
    end
    -- B131. Pair lock and velocity survive sparse position updates.
    function survival.drag(z,vx,vy,now,notify)
        z.vx,z.vy=vx/100,vy/100
        publish(z,now,notify~=false)
    end
    local sleeping,resumeAt=false,nil
    local function halt(z,mode,now,delay,focus)
        if z.vx~=0 or z.vy~=0 then z.lookX,z.lookY=z.vx,z.vy end
        z.pressUntil=nil
        z.vx,z.vy,z.mode,z.focus,z.wait=0,0,mode,focus or 0,now+delay
        if mode==dormant then
            if sleeping then z.wander=0 else hunt.plan(z,now) end
        end
        publish(z,now,true)
    end
    -- B144. The two contact paths share a single, room-local listener.
    local function contactSound(x,y,room,radius,now,edge)
        hunt.sound(x,y,room,radius,now,edge)
    end
    breach=modules.breach({sound=contactSound,rooms=rooms,people=people,pack=pack,moving=moving,parking=parking,radius=radius,
        sample=function(z,now) hunt.sample(z,now) end,cells=cells,cell=cell,inside=inside,outside=outside,
        clear=clear,halt=halt,publish=publish,distance2=distance2,reaches=reaches,
        place=place,rails=rails,pose=pose,denied=denied,energy=energy,equip=equip,
        emit=emit,wake=wake,cm=cm,cut=function(p,now) care.injure(p,1,now,4) end})
    survival.door=breach.door
    local function rise(z,now)
        local x,y=z.homeX,z.homeY
        if not outside(x,y) then
            -- A vehicle can park on a reserve spot during a broadcast.
            if not z.reserve then return false end
            for i=1,12 do
                local a=i*2.4
                x,y=z.homeX+math.cos(a)*3,z.homeY+math.sin(a)*3
                if outside(x,y) then break end
            end
            if not outside(x,y) then return false end
        end
        z.x,z.y,z.hp,z.room=x,y,health[z.breed],0
        z.trace,z.to,z.route,z.hop,z.echo=nil,nil,nil,nil,nil
        z.balance,z.unsteady=0,0
        z.ram,z.repop,z.reachAfter=0,nil,nil
        halt(z,dormant,now,0)
        return true
    end

    -- B113, B134. Recoil follows the same open threshold as a running step.
    local function recoil(a,b,metres)
        local dx,dy=b.x-a.x,b.y-a.y
        local len=math.sqrt(dx*dx+dy*dy)
        if len<.001 then dx,dy,len=1,0,1 end
        local steps=math.ceil(metres/.15)
        local factor=metres/(len*steps)
        local x,y=b.x,b.y
        for i=1,steps do
            local u,v=b.x+dx*i*factor,b.y+dy*i*factor
            local dest=surface(b.room,u,v)
            if not dest then break end
            x,y,b.room=u,v,dest
        end
        return x,y
    end
    -- B128. Close contact draws attention even with no recent footsteps.
    -- A vehicle collision or remote snare cannot reveal a hidden visitor.
    local function provoke(p,z,now)
        if p and p.hp>0 and not p.car and not z.reserve then hunt.remember(z,p,now) end
    end
    local function wound(p,z,damage,now,delay,knock)
        if z.holds then encounter.release(z,now) end
        z.to,z.route=nil,nil
        local loss=math.min(z.hp,damage)
        z.hp=z.hp-loss
        if knock>0 then
            z.x,z.y=recoil(p,z,knock)
            z.reachAfter=now+(knock>.1 and 1.06 or .74)
        end
        if z.hp==0 then
            halt(z,fallen,now,0)
            if z.expires then z.expires=now+5 elseif not z.reserve then z.repop=now+48 end
            -- B124. Roll once on the transition to fallen, including traps
            -- and vehicles. Keep only a position if every drop slot is busy.
            if z.breed==4 then
                local result=0
                if math.random(100)<=50 then
                    if scatter(z,vaccine,1,now) then result=1
                    else
                        result=2
                        z.vial={x=z.x,y=z.y,room=z.room,untilTime=now+45}
                    end
                end
                if p then effect(p,z.id,15,result) end
            end
            if p and p.hp>0 then
                p.kills=math.min(65535,p.kills+1)
                stats(p,{kills=p.kills})
                if z.breed~=4 and p.kills%2==1 and looseCount<12 then
                    local slot=(p.kills//2)%4
                    scatter(z,slot==3 and tools or slot+1,1,now)
                end
            end
        elseif z.mode>=11 and z.mode<=13 then
            -- A grounded body stays grounded until its get-up phase ends.
            publish(z,now,true)
        else
            if knock>0 then provoke(p,z,now) end
            halt(z,stagger,now,delay)
        end
        return loss
    end
    encounter=modules.encounter({sound=contactSound,sample=function(z,now) hunt.sample(z,now) end,people=people,pack=pack,infected=infected,swings=swings,
        distance2=distance2,reaches=reaches,halt=halt,impact=impact,emit=emit,denied=denied,
        energy=energy,place=place,moving=moving,pose=pose,wound=wound,provoke=provoke,stopCross=breach.cancel,
        clear=clear,hurt=hurt,recoil=recoil,cm=cm,equip=equip})
    hunt=modules.hunt({visible=breach.visible,clear=clear,cm=cm,surface=surface,speed=speed,jump=breach.jump,publish=publish,engaged=engaged,people=people,radio=radio,pack=pack,rooms=rooms,
        alarms=alarms,infected=infected,distance2=distance2,
        halt=halt,spawn=spawn,release=encounter.release})
    -- B133. No polling for a resting town. Advance by absolute phase on
    -- first contact or when AI needs a position, even after a long sleep.
    for _,z in ipairs(pack) do
        if z.hp>0 then
            hunt.plan(z,0)
            world.set(z.id,{wander=z.wander})
        end
    end
    -- B127. Only an actual contact can scratch or establish a hold.
    local function bite(z,now)
        local victim=z.focus==radio.id and radio or people[z.focus]
        if victim==radio and radio.stage==1 and reaches(z,radio,1.72) then
            -- B126. Brace the relay for the longer melee recovery. A
            -- deserted transmitter still falls inside the 30 s broadcast.
            local loss=math.min(radio.hp,z.breed==3 and 11 or 7)
            radio.hp=radio.hp-loss
            syncRadio(now,true)
            impact(z.id,radio.id,4,loss)
        elseif victim and victim~=radio and victim==z.trace and hunt.valid(z,victim,now) and
               not victim.car and victim.protected<=now and reaches(z,victim,1.5) then
            encounter.attack(z,victim,now)
            return
        end
        halt(z,recovering,now,breath[z.breed])
    end
    -- B117. A short tripwire check on the same AI turn. A single trap can
    -- stop a small group, but cannot hit through a wall or hurt visitors.
    local function trigger(z,now)
        for id,o in pairs(traps) do
            if o.armed<=now and reaches(o,z,1.46) then
                local owner=people[o.owner]
                local n=0
                local function snag(v)
                    local loss=wound(owner,v,25,now,v.breed==3 and 1.65 or 2.7,0)
                    impact(id,v.id,6,loss)
                    n=n+1
                end
                snag(z)
                for _,v in ipairs(pack) do
                    if v~=z and v.hp>0 and reaches(o,v,2.45) then
                        snag(v)
                        if n==4 then break end
                    end
                end
                if owner then effect(owner,id,10,n) end
                removeSlot(id)
                return true
            end
        end
    end
    local function think(z,now,dt)
        if z.hp<=0 or now<z.wait then return end
        if z.mode>=11 and z.mode<=13 then return end
        if z.wander~=0 then hunt.sample(z,now) end
        if z.mode==10 then return encounter.hold(z,now) end
        if z.mode==8 or z.mode==9 then return breach.land(z,now) end
        if z.room==0 and next(traps) and trigger(z,now) then return end
        if z.mode==windup then return bite(z,now) end
        local target,d,mode=hunt.closest(z,now,hearing)
        if not target then
            if z.mode~=dormant then halt(z,dormant,now,0) end
            return
        end
        if z.room~=target.room and not (target.life and d<=1.58 and reaches(z,target,1.26)) then
            local r=rooms[z.room] or rooms[target.room]
            local point=breach.cross(z,r,now)
            if point then
                local gap=distance2(z,point)
                if gap>.00001 then hunt.pursue(z,point,gap,chase,now,dt) end
            end
            return
        end
        -- B128. Following a known driver's vehicle outlasts a horn.
        if mode==bait or target.vehicle then
            if d<=(target.vehicle and 8.45 or .64) then
                if z.mode~=mode or z.vx~=0 or z.vy~=0 then halt(z,mode,now,0) end
                return
            end
        elseif d<=1.58 and reaches(z,target,1.26) then
            if z.reachAfter and now<z.reachAfter then
                if z.vx~=0 or z.vy~=0 then halt(z,chase,now,0) end
                return
            end
            if target.protected and target.protected>now then
                halt(z,dormant,now,math.min(.38,target.protected-now))
                return
            end
            halt(z,windup,now,.29+math.random()*.36,target.id)
            return
        end
        if z.room~=0 then
            target=breach.indoor(z,target,now)
            if not target then
                if z.mode~=dormant then halt(z,dormant,now,.2) end
                return
            end
            d=distance2(z,target)
        end
        if d>.0001 then hunt.pursue(z,target,d,mode,now,dt) end
    end

    -- B115. Everyone contributes to one signal. No player owns the parts.
    local function wave(index,now)
        for _,z in ipairs(pack) do
            if z.reserve==index then rise(z,now) end
        end
    end
    local function signal(p,now)
        if not reaches(p,radio,2.15) then return denied(p.id,6) end
        if radio.stage~=0 or radio.parts~=7 then return denied(p.id,14) end
        radio.stage,radio.deadline,radio.hp,radio.second=1,now+30,100,now+13
        syncRadio(now,true)
        wave(1,now)
    end
    local function finishWave(now,win)
        radio.stage,radio.deadline=win and 2 or 3,now+(win and 90 or 12)
        if win then
            radio.wins=math.min(65535,radio.wins+1)
            for id,p in pairs(people) do
                if p.hp>0 then
                    p.hp,p.power,p.spent=100,100,now
                    stats(p,{hp=100})
                end
            end
        end
        for _,z in ipairs(pack) do
            if z.holds and (z.reserve or (win and distance2(z,radio)<225)) then
                encounter.release(z,now)
            end
            if z.reserve and z.hp>0 then
                z.hp=0
                halt(z,fallen,now,0)
            elseif win and z.hp>0 and distance2(z,radio)<225 then
                halt(z,stagger,now,4)
            end
        end
        syncRadio(now,true)
    end
    local function broadcast(now)
        if radio.stage==1 then
            if radio.hp==0 or now>=radio.deadline then
                finishWave(now,radio.hp>0)
            elseif radio.second and now>=radio.second then
                radio.second=nil
                wave(2,now)
            end
        elseif now>=radio.deadline then
            if radio.stage==2 then
                radio.parts=0
                deliver()
            end
            radio.stage,radio.hp,radio.deadline=0,100,nil
            syncRadio(now,true)
        end
    end

    local function honk(p,now)
        local car=p.car
        if not car or car.driver~=p.id then return end
        if car.horn and now<car.horn then return denied(p.id,16) end
        if p.paused then wake(p,now) end
        car.horn=now+8
        hunt.vehicleSound(car,now,true)
        effect(p,car.id,11,0)
    end
    -- B112, B114. A moving vehicle can flatten infected, never visitors.
    function survival.drive(v,now)
        if not v.driver or v.driver==0 or abs(v.v)<3 then return end
        local p=people[v.driver]
        if abs(v.v)>=7 then hunt.vehicleSound(v,now,false) end
        for _,z in ipairs(pack) do
            if z.wander~=0 and abs(v.x-z.x)<5 and abs(v.y-z.y)<5 then hunt.sample(z,now) end
            if z.hp>0 and z.room==0 and z.ram<=now and abs(v.x-z.x)<3 and abs(v.y-z.y)<3 and
               nearCar(v,z.x,z.y,.21) then
                local loss=wound(p,z,math.floor(abs(v.v)*14),now,1.35,0)
                z.ram=now+1.4
                impact(v.driver,z.id,5,loss)
            end
        end
    end

    -- B111–B115. Delayed work is bounded by the fixed slot counts.
    local function upkeep(now)
        hunt.sweep(now)
        care.tick(now)
        breach.upkeep(now,pack)
        for id,untilTime in pairs(loose) do
            if now>=untilTime then removeSlot(id) end
        end
        for id,untilTime in pairs(waiting) do
            if now>=untilTime then
                local o=stock[id]
                waiting[id],o.empty=nil,false
                world.set(id,{amount=o.amount})
            end
        end
        for id,p in pairs(engaged) do
            -- A sustained grip can outlive both hearing and chase refreshes.
            if p.hp==0 or p.resting then engaged[id]=nil
            elseif p.holder then hunt.remember(p.holder,p,now)
            elseif p.huntedUntil<=now and (p.car or p.activeUntil<=now) then engaged[id]=nil end
        end
        for _,z in ipairs(pack) do
            if z.hp>0 and z.mode==stagger and now>=z.wait then halt(z,dormant,now,0) end
            if z.vial and (now>=z.vial.untilTime or scatter(z.vial,vaccine,1,now)) then z.vial=nil end
            if z.repop and now>=z.repop then
                local free=true
                for _,p in pairs(engaged) do
                    if (p.x-z.homeX)^2+(p.y-z.homeY)^2<25 then free=false break end
                end
                if free then rise(z,now) end
                if z.repop then z.repop=now+4 end
            end
        end
    end
    local group,busy=0,false
    function survival.tick(dt,now)
        -- B133. Empty rooms do not run. Spread the re-entry of a crowd
        -- across ticks, instead of planning 124 routes in a leave hook.
        if resumeAt then
            local last=math.min(#pack,resumeAt+7)
            for i=resumeAt,last do
                local z=pack[i]
                if z.hp>0 and z.mode==dormant and z.wander==0 then
                    hunt.plan(z,now)
                    publish(z,now,true)
                end
            end
            resumeAt=last<#pack and last+1 or nil
        end
        encounter.tick(now)
        breach.tick(now)
        if radio.stage~=0 then broadcast(now) end
        if now>=nextCheck then
            nextCheck=now+.5
            upkeep(now)
        end
        if not next(engaged) and not next(alarms) and radio.stage~=1 and not hunt.listening(now) then
            if busy then
                for _,z in ipairs(pack) do
                    if z.hp>0 and z.mode>0 and (z.mode<10 or z.mode==14) and z.mode~=stagger then halt(z,dormant,now,0) end
                end
                busy=false
            end
            return
        end
        busy=true
        local hour=((startMinute*60+now*clockRate)%86400)/3600
        hearing=rainDamping*((hour<6 or hour>=19) and 1.22 or 1)
        -- B130. Bound the scan even in a mass outbreak. Never spend the
        -- extra work on an ordinary room with 29 infected.
        local groups=math.max(1,math.floor(world.tick_rate/5),math.ceil(#pack/12))
        group=group%groups+1
        for i=group,#pack,groups do
            local z=pack[i]
            local elapsed=math.min(.55,dt*groups)
            think(z,now,elapsed)
        end
    end

    -- B115. The host stops ticking an empty room. Leaving a broadcast
    -- unguarded must not yield a victory simply by returning much later.
    function survival.pause()
        hunt.silence()
        local now=world.time()
        if radio.stage==1 then finishWave(now,false) end
        sleeping=true
        for _,z in ipairs(pack) do
            if z.hp>0 and z.mode>0 and (z.mode<10 or z.mode==14) then halt(z,dormant,now,0) end
        end
        busy=false
    end
    function survival.resume()
        if sleeping then sleeping,resumeAt=false,1 end
        local now=world.time()
        if radio.stage~=0 then broadcast(now) end
        if now>=nextCheck then
            upkeep(now)
            nextCheck=now+.5
        end
    end

    -- B119. A short-lived rally point is an event, not a replicated object.
    -- Accept neither coordinates nor a speaker ID. Keep it separate from chat.
    local function rally(p,now)
        if p.rallyAt and now<p.rallyAt then return end
        p.rallyAt=now+8
        local pos=p.car or p
        local reason=p.hp==0 and 2 or 0
        if reason==0 then
            for _,z in ipairs(pack) do
                if z.hp>0 and z.room==p.room and distance2(z,pos)<16 then reason=1 break end
            end
        end
        emit("rally",{actor=p.id,room=p.room,x=cm(pos.x),y=cm(pos.y),context=reason})
    end

    function survival.command(p,name,args)
        local now=world.time()
        if p.hp>0 and p.deadline and not p.paused and p.deadline<=now then
            collapse(p,now)
        end
        if name=="rally" then if p.pose~=7 then rally(p,now) end return true end
        if name=="rest" then
            -- B116. Reading an article must pause harm. A hold stays
            -- paired without biting again until the player acts.
            p.resting=true
            if p.holder and not p.pausedGrip then p.pausedGrip=math.max(.01,p.holder.biteAt-now) end
            care.pause(p,now)
            swings[p.id],p.aim,p.breaking=nil,nil,nil
            if moving[p.id] then
                if p.holder then survival.drag(p.holder,0,0,now) end
                place(p.id,p,p.x,p.y,p.room)
            end
            engaged[p.id]=nil
            return true
        end
        if name=="recover" then
            recover(p,now)
            return true
        end
        if p.hp==0 then return true end
        if p.pose==1 then
            -- B131. A held survivor can drag the pair at a crawl. Walking
            -- does not break, delay or repeat the pending bite.
            if name=="shove" or name=="walk" and (args.horizontal~=0 or args.vertical~=0) then
                if p.pausedGrip then p.holder.biteAt=now+p.pausedGrip p.pausedGrip=nil end
                wake(p,now)
            end
            if name=="walk" then return false end
            if name=="shove" then
                if not swings[p.id] and now>=p.ready then encounter.fight(p,0,true,now) end
            elseif name~="sprint" then denied(p.id,21) end
            return true
        end
        if p.pose~=0 then return true end
        if name=="sprint" then
            if not p.car then
                p.sprint=args.enabled
                if not p.sprint then p.exhausted=false end
            end
            return true
        end
        if name=="cross" then
            if not p.car and not swings[p.id] and now>=p.ready then
                wake(p,now)
                breach.crossPlayer(p,args,now,encounter.commit)
            end
            return true
        end
        if name=="walk" or name=="go" or name=="drive" or name=="use" or name=="door" then return false end
        if name=="horn" then honk(p,now) return true end
        if name=="sneak" then
            if not p.car and p.sneaking~=args.enabled and (not p.switched or p.switched<=now) then
                p.sneaking,p.switched=args.enabled,now+.24
                equip(p)
                wake(p,now)
            end
            return true
        end
        if p.car or swings[p.id] or now<p.ready then return true end
        p.ready=now+.16
        wake(p,now)
        if name=="take" then take(p,args.target,now)
        elseif name=="repair" then repair(p)
        elseif name=="drop" then drop(p,args.item,now)
        elseif name=="consume" then consume(p,args.item,now)
        elseif name=="dress" then
            if args.part>=1 and args.part<=6 then consume(p,meds,now,args.part)
            else denied(p.id,18) end
        elseif name=="aid" then aid(p,args.target,now)
        elseif name=="signal" then signal(p,now)
        elseif name=="strike" or name=="shove" then encounter.fight(p,args.target,name=="shove",now) end
        return true
    end
end

local function join(id)
    updateSky(world.time())
    if not next(people) then survival.resume() end
    for uid in pairs(moving) do
        local b=people[uid]
        if b.elapsed>0 then
            world.set(uid,{x=cm(b.x),y=cm(b.y)},false)
            if b.holder then survival.drag(b.holder,b.vx,b.vy,world.time(),false) end
        end
    end
    -- Reuse empty slots, so the first visitor always starts at the crossing.
    local i,x,y=0,0,0
    repeat
        while slots[i] do i=i+1 end
        local a=i*2.4
        local r=math.sqrt(i)*.56
        x,y=r*math.cos(a),r*math.sin(a)
        if i<=4 then
            x=(i%2==1 and 1 or -1)*math.ceil(i/2)*1.12
            y=-x
        end
        if outside(x,y) then break end
        i=i+1
    until i>210
    local p={x=x,y=y,vx=0,vy=0,elapsed=0,room=0,slot=i}
    slots[i],people[id]=true,p
    survival.join(id,p)
    world.set(id,{x=cm(p.x),y=cm(p.y)})
end
local function leave(id)
    local p=people[id]
    if p.car then release(p.car) end
    survival.leave(id)
    slots[p.slot]=nil
    people[id],moving[id]=nil,nil
    if not next(people) then survival.pause() end
end

local function command(id,name,args)
    local p=people[id]
    -- B107. Only this connection can supply the speaker ID. Keep no history.
    if name=="say" then
        local now=world.time()
        if p.spoke and now-p.spoke<1 then
            if not p.warned then
                p.warned=true
                denied(id,4)
            end
            return
        end
        p.spoke,p.warned=now,false
        emit("chat",{speaker=id,message=args.message})
        return
    end
    if survival.command(p,name,args) then return end
    if name=="use" or name=="door" then
        local room=rooms[args.target]
        if room then
            if survival.door(p,room,name=="use",args,world.time()) then survival.walked(p,world.time()) end
            return
        end
        if name=="door" then return denied(id,1) end
        local car=cars[args.target]
        if car then seat(id,p,car,args.leave) end
        if car then survival.walked(p,world.time()) end
        return
    end
    if p.car then
        if name=="drive" then
            if p.paused then survival.walked(p,world.time()) end
            drive(p.car,args)
        end
        return
    end
    if name=="drive" then return end
    if name=="walk" then
        local h,v=args.horizontal,args.vertical
        if math.abs(h)>1 or math.abs(v)>1 then return end
        -- A tap can carry both key events within one simulation tick.
        if h==0 and v==0 and p.fresh then
            p.single=true
            return
        end
        p.dx,p.dy=h+2*v,2*v-h
        p.fresh,p.single=h~=0 or v~=0,false
        p.tx,p.ty=nil,nil
        p.timeout=world.time()+1.2
    else
        p.fresh,p.single=false,false
        p.tx,p.ty=bound(args.x/100),bound(args.y/100)
        p.timeout=world.time()+14
    end
    moving[id]=true
end

local function tick(dt)
    local now=world.time()
    if now>=nextFront then updateSky(now) end
    for _,v in pairs(engines) do
        integrate(v,dt,now)
        survival.drive(v,now)
    end
    for id in pairs(moving) do
        local p=people[id]
        local dx,dy=p.dx,p.dy
        if p.tx then dx,dy=p.tx-p.x,p.ty-p.y end
        p.fresh=false
        local len=math.sqrt(dx*dx+dy*dy)
        local x,y=p.x,p.y
        local pace,holder,previous=nil,p.holder,p.room
        local previousMate=holder and holder.room
        if now<p.timeout and len>.005 then
            -- Split long steps if an operator selects a lower tick rate.
            -- A single step stays narrower than the thinnest expanded wall.
            pace=movementSpeed(p,now)
            local distance=math.min(pace*dt*p.stride,len)
            local steps=math.ceil(distance/.46)
            local k=distance/(len*steps)
            local moveX,moveY=dx*k,dy*k
            for _=1,steps do
                local xx,yy=bound(x+moveX),bound(y+moveY)
                -- B131. Slide only along axes both bodies can actually use.
                local floor=surface(p.room,xx,y)
                local mate=holder and surface(holder.room,holder.x+xx-x,holder.y)
                if floor and (not holder or mate) then
                    if holder then holder.x,holder.room=holder.x+xx-x,mate end
                    x,p.room=xx,floor
                end
                floor=surface(p.room,x,yy)
                mate=holder and surface(holder.room,holder.x,holder.y+yy-y)
                if floor and (not holder or mate) then
                    if holder then holder.y,holder.room=holder.y+yy-y,mate end
                    y,p.room=yy,floor
                end
            end
        end
        local advanced=x~=p.x or y~=p.y
        local fast=advanced and pace==6.8
        if p.burst~=fast then exert(p,fast,now) end
        if fast then p.loudUntil=now+2.5 end
        local vx,vy=cm((x-p.x)/dt),cm((y-p.y)/dt)
        local changed=(vx~=p.vx or vy~=p.vy or previous~=p.room or (holder and previousMate~=holder.room))
        if previous~=p.room and p.room~=0 then p.entered=now end
        if p.single then
            vx,vy,changed=0,0,true
            -- B134. Opening a door can resume a blocked held direction.
            -- A press and release in one tick already spent its one step.
            p.dx,p.dy,p.single=0,0,false
        end
        p.x,p.y,p.vx,p.vy=x,y,vx,vy
        p.elapsed=p.elapsed+dt
        if advanced then
            survival.walked(p,now)
        end
        -- B102, B116. Starts, stops, collisions and turns are still instant.
        -- On a straight run the client only needs an occasional correction.
        if changed or p.elapsed>=.8 then
            if holder then survival.drag(holder,vx,vy,now) end
            world.set(id,{x=cm(x),y=cm(y),vx=vx,vy=vy,room=p.room})
            p.elapsed=0
        end
        if vx==0 and vy==0 then moving[id]=nil end
    end
    survival.tick(dt,now)
    eventCount=0
end

return {join=join,leave=leave,command=command,tick=tick}
