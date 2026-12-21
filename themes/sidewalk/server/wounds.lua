-- B123, B124. One small record per injured visitor, never one entity per
-- wound. Only this room's simulation can add an injury or start a fever.
local api=...
local patients={}
local function chart(p)
    local body,arms,legs,bleed=0,0,0,0
    for slot,w in pairs(p.wounds) do
        local code=w.kind
        if w.dressed then
            code=code+4
        else
            if w.hot then code=code+8 end
            bleed=bleed+(w.hot and 2 or 1)
            if slot==3 or slot==4 then arms=arms+1 end
            if slot>=5 then legs=legs+1 end
        end
        body=body | (code << ((slot-1)*4))
    end
    p.stride=1-legs*.18
    p.grip=1-arms*.17
    p.bleed=math.min(4,bleed)
    return body
end

-- The countdown is local between stage changes and occasional corrections.
-- Freeze on rest or collapse. A new hit never postpones an existing deadline.
local function sync(p,now,changed)
    local left=p.deadline and math.min(120,math.max(0,math.ceil(p.deadline-(p.paused or now))))
    local virus=left and (left+1+(p.paused and 128 or 0)) or 0
    if changed or virus~=p.virus then
        p.virus=virus
        local patch={virus=virus}
        if changed then patch.body=chart(p) end
        api.stats(p,patch)
    end
    if not left and not next(p.wounds) then
        p.wounds,p.paused,p.pulse=nil,nil,nil
        patients[p.id]=nil
    end
end
local function pause(p,now)
    if not p.wounds or p.paused then return end
    p.paused=now
    patients[p.id]=nil
    sync(p,now,false)
end
local function resume(p,now)
    if not p.paused then return end
    local delta=now-p.paused
    p.paused=nil
    p.pulse=p.pulse+delta
    if p.deadline then p.deadline=p.deadline+delta end
    for _,w in pairs(p.wounds) do w.due=w.due+delta end
    patients[p.id]=p
    sync(p,now,false)
end

-- Head, trunk, left/right arm, left/right leg. Most hits land on the
-- outstretched arms. B127. The attacking action determines the wound.
-- B138. Roll only for actual wounds from an infected attacker.
-- The same wound kind from a broken window has no exposure.
local sites={1,2,2,2,3,3,3,3,4,4,4,4,5,5,6,6}
local exposureChance=5
local function injure(p,kind,now,part,exposed)
    local slot=part or sites[math.random(#sites)]
    if not p.wounds then
        p.wounds,p.pulse={},now+4
        patients[p.id]=p
    end
    local prev=p.wounds[slot]
    local w={kind=kind,due=now+24}
    if prev then
        -- Reopening a dressed wound resets its inflammation clock. Another
        -- hit on an open wound cannot miraculously clean or downgrade it.
        w.kind=math.max(prev.kind,kind)
        if not prev.dressed then w.due,w.hot=prev.due,prev.hot end
    end
    p.wounds[slot]=w
    local transmitted=not p.deadline and
        (kind==3 or (exposed and (kind==1 or kind==2) and math.random(100)<=exposureChance))
    if transmitted then p.deadline=now+120 end
    sync(p,now,true)
    -- Bit 5 marks a new non-bite transmission. Keep all six site codes
    -- and ordinary bite messages intact; no extra event or timer.
    api.effect(p,p.id,14,slot*4+kind+(transmitted and kind~=3 and 32 or 0))
end

local function bandage(w,now)
    w.dressed,w.hot,w.due=true,false,now+6+6*w.kind
end
local function dress(p,slot,now)
    if not p.wounds then return false end
    local best,score=nil,0
    for i,w in pairs(p.wounds) do
        if (slot==0 or slot==i) and not w.dressed then
            local priority=w.kind+(w.hot and 4 or 0)
            if priority>score or (priority==score and i<best) then best,score=i,priority end
        end
    end
    if not best then return false end
    bandage(p.wounds[best],now)
    sync(p,now,true)
    return true
end
local function cure(p,now)
    if not p.deadline then return false end
    p.deadline=nil
    sync(p,now,false)
    return true
end
local function revive(p,now)
    if not p.wounds then return end
    resume(p,now)
    for _,w in pairs(p.wounds) do bandage(w,now) end
    sync(p,now,true)
end
local function reset(p)
    patients[p.id]=nil
    p.wounds,p.deadline,p.paused,p.pulse=nil,nil,nil,nil
    p.virus,p.stride,p.grip,p.bleed=0,1,1,0
end
local function forget(id) patients[id]=nil end

-- Reuse the half-second housekeeping pass. Stage boundaries, wounds and
-- actual damage are sent. No per-second countdown traffic.
local function tick(now)
    for _,p in pairs(patients) do
        local changed=false
        for slot,w in pairs(p.wounds) do
            if not w.hot and now>=w.due then
                if w.dressed then p.wounds[slot]=nil else w.hot=true end
                changed=true
            end
        end
        local left=p.deadline and p.deadline-now
        local shock=left and left<=0
        if changed or (left and (shock or math.ceil(math.max(0,left)/30)~=(p.virus-2)//30+1)) then
            sync(p,now,changed)
        end
        if shock then
            api.collapse(p,now)
        elseif p.pulse and now>=p.pulse then
            p.pulse=p.pulse+4
            local loss=p.bleed+(left and left<=30 and 2 or 0)
            if loss>0 then
                p.hp=math.max(0,p.hp-loss)
                if p.hp==0 then api.collapse(p,now)
                else api.stats(p,{hp=p.hp}) end
            end
        end
    end
end
return {injure=injure,reset=reset,forget=forget,tick=tick,pause=pause,
    resume=resume,revive=revive,dress=dress,cure=cure}
