// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Luau closures are private to one VM. Time advances only through Runtime::tick.
pub const BOOT: &str = r#"
local v = vector.create
Vector3 = {new=function(x,y,z) return v(x or 0,y or 0,z or 0) end,
 zero=v(0,0,0), one=v(1,1,1), xAxis=v(1,0,0), yAxis=v(0,1,0), zAxis=v(0,0,1)}
Color3 = {new=Vector3.new, fromRGB=function(r,g,b) return v(r,g,b)/255 end}
local function params()
 local p={FilterType=Enum.RaycastFilterType.Exclude,FilterDescendantsInstances={},RespectCanCollide=false,CollisionGroup="Default"}
 function p:AddToFilter(obj)
  if type(obj)=="table" then for _,item in ipairs(obj) do table.insert(self.FilterDescendantsInstances,item) end
  else table.insert(self.FilterDescendantsInstances,obj) end
 end
 return p
end
RaycastParams={new=params}
OverlapParams={new=function() local p=params();p.MaxParts=0;return p end}
local now, queue = 0, {}
local function resume(co,...)
 local ok, err = coroutine.resume(co,...)
 if not ok then reportTaskError(tostring(err)) end
 return co
end
local function thread(f)
 if type(f)=='thread' then return f end
 return coroutine.create(f)
end
local function schedule(t,co,args)
 assert(type(t)=='number' and t>=0 and t<math.huge,'invalid delay')
 assert(#queue<8192,'task queue full')
 table.insert(queue,{at=now+t,start=now,co=co,args=args})
 return co
end
task = {}
function task.spawn(f,...) return resume(thread(f),...) end
function task.delay(t,f,...) return schedule(t,thread(f),table.pack(...)) end
function task.defer(f,...) return task.delay(0,f,...) end
function task.wait(t)
 assert(coroutine.isyieldable(),'task.wait requires a yieldable thread')
 schedule(t or 0,coroutine.running())
 return coroutine.yield()
end
function task.cancel(co)
 coroutine.close(co)
 for i=#queue,1,-1 do if queue[i].co==co then table.remove(queue,i) end end
end
local function signal()
 local s, listeners = {}, {}
 function s:Connect(f)
  assert(type(f)=='function','expected function')
  local c = {Connected=true}
  function c:Disconnect()
   self.Connected=false
   local i=table.find(listeners,self)
   if i then table.remove(listeners,i) end
  end
  c.callback=f
  table.insert(listeners,c)
  return c
 end
 function s:Once(f)
  local c
  c=self:Connect(function(...) c:Disconnect(); f(...) end)
  return c
 end
 function s:Wait()
  assert(coroutine.isyieldable(),'Wait requires a yieldable thread')
  local co=coroutine.running()
  self:Once(function(...) if coroutine.status(co)=='suspended' then resume(co,...) end end)
  return coroutine.yield()
 end
 local function fire(...)
  if #listeners==0 then return end
  for _,c in ipairs(table.clone(listeners)) do
   if c.Connected then task.spawn(c.callback,...) end
  end
 end
 return s,fire
end
-- Per-VM shared signal identity; schedule outside the Rust mutation borrow.
local properties = {}
local function propertySignal(id,key)
 local events=properties[id] or {}
 properties[id]=events
 if not events[key] then events[key]={signal()} end
 return events[key][1]
end
local function propertyChanged(id,key)
 local pair=properties[id] and properties[id][key]
 if pair then task.defer(pair[2]) end
end
local heartbeat, beat = signal()
local render,draw=signal()
local pre,before=signal()
local post,after=signal()
local stepped,step=signal()
local run={PreSimulation=pre,PostSimulation=post,Stepped=stepped,Name='RunService',Heartbeat=heartbeat,RenderStepped=render}
local context,tagged,ofClass,getPlayer=purnaContext,purnaTagged,purnaClass,purnaPlayer
function run:IsRunning() return context()~='edit' end
function run:IsEdit() return context()=='edit' end
function run:IsServer() return context()=='server' end
function run:IsClient() return context()=='client' end
local collection={Name='CollectionService'}
function collection:AddTag(instance,tag) instance:AddTag(tag) end
function collection:RemoveTag(instance,tag) instance:RemoveTag(tag) end
function collection:HasTag(instance,tag) return instance:HasTag(tag) end
function collection:GetTags(instance) return instance:GetTags() end
function collection:GetTagged(tag) return tagged(tag) end
local input={Name='UserInputService',keys={},delta=Vector3.zero}
function input:IsKeyDown(key) return self.keys[key]==true end
function input:GetMouseDelta() return self.delta end
local function waitForChild(parent,name,timeout)
 local deadline=now+(timeout or math.huge)
 repeat
  local child=parent:FindFirstChild(name)
  if child or now>=deadline then return child end
  task.wait()
 until false
end
local watchers={}
local function humanoidSignal(id,h,key)
 local map=watchers[id] or {}
 watchers[id]=map
 if not map[key] then
  local event,emit=signal()
  map[key]=event
  local previous
  local connection
  connection=heartbeat:Connect(function()
   if not h.Parent then connection:Disconnect();watchers[id]=nil;return end
   local value=if key=='Running' then vector.magnitude(h.MoveDirection)*h.WalkSpeed else h.Jump
   if previous~=value then previous=value;emit(value) end
  end)
 end
 return map[key]
end
local tween={Name='TweenService'}
TweenInfo={new=function(t)
 t=t or 1
 assert(type(t)=='number' and t>=0 and t<math.huge,'invalid tween duration')
 return table.freeze({Time=t})
end}
function tween:Create(obj,info,goals)
 local completed,finish=signal()
 local self={Completed=completed,PlaybackState='Begin'}
 local elapsed,initial,connection=0,{},nil
 goals=table.clone(goals)
 function self:Pause()
  if connection then connection:Disconnect();connection=nil;self.PlaybackState='Paused' end
 end
 function self:Cancel()
  self:Pause();self.PlaybackState='Cancelled';finish(self.PlaybackState)
 end
 function self:Play()
  if connection then return end
  if self.PlaybackState~='Paused' then
   elapsed=0
   for k,to in pairs(goals) do
    local from=obj[k]
    assert((type(to)=='number' or type(to)=='vector') and type(from)==type(to),'invalid tween property '..k)
    initial[k]=from
   end
  end
  self.PlaybackState='Playing'
  connection=heartbeat:Connect(function(dt)
   elapsed+=dt
   local alpha=if info.Time==0 then 1 else math.min(1,elapsed/info.Time)
   local ok,err=pcall(function()
    for k,to in pairs(goals) do obj[k]=initial[k]+(to-initial[k])*alpha end
   end)
   if not ok then self:Cancel();error(err) end
   if alpha>=1 then self:Pause();self.PlaybackState='Completed';finish(self.PlaybackState) end
  end)
 end
 return self
end
local debris={Name='Debris'}
function debris:AddItem(item,lifetime)
 assert(type(item)=='userdata','Debris:AddItem expects an Instance')
 lifetime=lifetime or 10
 assert(type(lifetime)=='number' and lifetime>=0 and lifetime<math.huge,'invalid lifetime')
 task.delay(lifetime,function() pcall(function() item:Destroy() end) end)
end
local bindables,valueEvents,invokes={},{},{}
local function bindable(id)
 local b=bindables[id]
 if not b then
  local s,f=signal()
  b={s,f}
  bindables[id]=b
 end
 return b
end
local function valueChanged(id,obj)
 local s=valueEvents[id]
 if not s then
  local fire
  s,fire=signal()
  valueEvents[id]=s
  propertySignal(id,'Value'):Connect(function() fire(obj.Value) end)
 end
 return s
end

local outbox,bridged={},false
local remotes,objectSignals,pending,reqn={},{},{},0
local receive
local function send(p)
 if bridged then table.insert(outbox,p) else receive(p) end
end
local function remote(id)
 local r=remotes[id]
 if not r then
  local ss,sf=signal()
  local cs,cf=signal()
  r={server={ss,sf},client={cs,cf},handlers={}}
  remotes[id]=r
 end
 return r
end
local function objectSignal(id,key)
 local k=id..':'..key
 local s=objectSignals[k]
 if not s then
  local sig,fire=signal()
  s={sig,fire}
  objectSignals[k]=s
 end
 return s
end
function receive(p)
 local a=p.args
 if p.op=='event' then
  remote(p.id)[p.target][2](table.unpack(a,1,a.n))
 elseif p.op=='signal' then
  objectSignal(p.id,p.key)[2](table.unpack(a,1,a.n))
 elseif p.op=='invoke' then
  local from=p.target=='server' and 'client' or 'server'
  task.spawn(function()
   local f=remote(p.id).handlers[p.target]
   local res
   if f then res=table.pack(pcall(f,table.unpack(a,1,a.n)))
   else res=table.pack(false,'No callback set for '..(p.target=='server' and 'OnServerInvoke' or 'OnClientInvoke')) end
   send({op='reply',target=from,req=p.req,ok=res[1],args=table.pack(table.unpack(res,2,res.n))})
  end)
 elseif p.op=='reply' then
  local r=pending[p.req]
  if not r then return end
  r.done,r.ok,r.args=true,p.ok,a
  if r.waiting then resume(r.co) end
 end
end
local function peer() return context()=='server' and 'client' or 'server' end
-- Fires a signal here and, once the two Play VMs are bridged, on the other VM too.
local function emit(id,key,...)
 objectSignal(id,key)[2](...)
 if bridged then table.insert(outbox,{op='signal',target=peer(),id=id,key=key,args=table.pack(...)}) end
end
local function playerPos(player)
 local ok,pos=pcall(function()
  local c=player.Character
  return (c:FindFirstChild('HumanoidRootPart') or c).Position
 end)
 if ok then return pos end
end
local function ownerPos(obj)
 local ok,pos=pcall(function()
  local p=obj.Parent
  if p.ClassName=='Attachment' then p=p.Parent end
  return p.Position
 end)
 if ok then return pos end
end
local function inRange(obj,player)
 local here,there=player and playerPos(player),ownerPos(obj)
 return not (here and there) or vector.magnitude(here-there)<=obj.MaxActivationDistance
end
local prompts={list={},clock=0,state={}}
local function promptState(id)
 local st=prompts.state[id]
 if not st then st={held=0} prompts.state[id]=st end
 return st
end
local function holdBegin(id,obj,player)
 local st=promptState(id)
 if st.holding or not obj.Enabled or not inRange(obj,player) then return end
 st.holding,st.held,st.triggered=true,0,false
 emit(id,'PromptButtonHoldBegan',player)
 if obj.HoldDuration<=0 then
  st.triggered=true
  emit(id,'Triggered',player)
 end
end
local function holdEnd(id,player)
 local st=promptState(id)
 if not st.holding then return end
 st.holding=false
 emit(id,'PromptButtonHoldEnded',player)
 if st.triggered then emit(id,'TriggerEnded',player) end
end
local function promptStep(dt)
 if bridged and context()=='server' then return end
 prompts.clock-=dt
 if prompts.clock<=0 then
  prompts.clock=0.1
  prompts.list=ofClass('ProximityPrompt')
 end
 local player=getPlayer()
 for _,item in ipairs(prompts.list) do
  local obj,id=item[1],item[2]
  pcall(function()
   local st=promptState(id)
   local near=player~=nil and obj.Enabled and ownerPos(obj)~=nil and playerPos(player)~=nil and inRange(obj,player)
   if near and not st.shown then
    st.shown=true
    emit(id,'PromptShown',player)
   elseif not near and st.shown then
    st.shown=false
    holdEnd(id,player)
    emit(id,'PromptHidden',player)
   end
   local down=near and input.keys[obj.KeyboardKeyCode]==true
   if down and not st.down then holdBegin(id,obj,player) elseif not down and st.down then holdEnd(id,player) end
   st.down=down
   if st.holding and not st.triggered then
    st.held+=dt
    if st.held>=obj.HoldDuration then
     st.triggered=true
     emit(id,'Triggered',player)
    end
   end
  end)
 end
end
-- Gameplay classes: Tool, Seat, VehicleSeat, Accessory. Runs on the client VM (or the only VM).
local G={now=0,clock=0,tools={},seats={},accs={},hot={},sit={},cool={},prev={},ts={},as={}}
local b1d,fb1d=signal()
local b1u,fb1u=signal()
local mouse={Name='Mouse',Hit=CFrame.new(0,0,0),X=0,Y=0,Button1Down=b1d,Button1Up=b1u}
local function emitHere(id,key,...)
 objectSignal(id,key)[2](...)
 if bridged then table.insert(outbox,{op='signal',target=peer(),id=id,key=key,args=table.pack()}) end
end
local function isGameplayVm() return not (bridged and context()=='server') end
local function sameObj(a,b) return a~=nil and b~=nil and a==b end
local function holderOf(item)
 local p=item.Parent
 if p~=nil and p.ClassName~='Workspace' and p:FindFirstChildOfClass('Humanoid')~=nil then return p end
end
local function packOf(char)
 local pl=getPlayer()
 if pl and pl.Character~=nil and sameObj(char,pl.Character) and pl.PlayerScripts~=nil then
  local pack=pl.PlayerScripts:FindFirstChild('Backpack')
  if pack then return pack end
 end
 return char:FindFirstChild('Backpack')
end
local function backpack(h)
 return h.Parent~=nil and packOf(h.Parent) or nil
end
local function isMine(tool)
 local p,pl=tool.Parent,getPlayer()
 if p==nil or pl==nil or pl.Character==nil then return false end
 if sameObj(p,pl.Character) then return true end
 local pack=packOf(pl.Character)
 return pack~=nil and sameObj(p,pack)
end
local function idOf(class,obj)
 for _,item in ipairs(ofClass(class)) do
  if sameObj(item[1],obj) then return item[2] end
 end
end
-- Tools --------------------------------------------------------------------------------
local function attachHandle(tool,st)
 pcall(function()
  local handle=tool:FindFirstChild('Handle')
  if handle then
   st.handle,st.anch,st.coll=handle,handle.Anchored,handle.CanCollide
   handle.Anchored,handle.CanCollide=true,false
  end
 end)
end
local function detachHandle(st)
 pcall(function()
  if st.handle and st.handle.Parent then st.handle.Anchored,st.handle.CanCollide=st.anch,st.coll end
 end)
 st.handle=nil
end
local function syncTools()
 G.tools=ofClass('Tool')
 local keep={}
 for _,item in ipairs(G.tools) do
  local tool,id=item[1],item[2]
  local st=G.ts[id]
  if not st then st={noPickup=0} G.ts[id]=st end
  st.tool=tool
  local char=holderOf(tool)
  if char and not st.char then
   st.char=char
   attachHandle(tool,st)
   emitHere(id,'Equipped',mouse)
  elseif not char and st.char then
   detachHandle(st)
   st.char=nil
   emitHere(id,'Unequipped')
  end
  if isMine(tool) then table.insert(keep,tool) end
 end
 -- Hotbar order is stable: keep known tools where they are, append new ones.
 local order={}
 for _,tool in ipairs(G.hot) do
  for _,k in ipairs(keep) do if sameObj(k,tool) then table.insert(order,tool) break end end
 end
 for _,k in ipairs(keep) do
  local known=false
  for _,tool in ipairs(order) do if sameObj(k,tool) then known=true break end end
  if not known then table.insert(order,k) end
 end
 G.hot=order
end
local function unequipOne(h,tool)
 local bp=backpack(h)
 if not bp and h.Parent then
  bp=h.Parent:FindFirstChild('Backpack')
  if not bp then bp=Instance.new('Folder',h.Parent) bp.Name='Backpack' end
 end
 if bp then tool.Parent=bp end
end
local function equipTool(h,tool)
 local char=h.Parent
 if char==nil or sameObj(tool.Parent,char) then return end
 for _,child in ipairs(char:GetChildren()) do
  if child.ClassName=='Tool' then unequipOne(h,child) end
 end
 tool.Parent=char
 syncTools()
end
local function unequipAll(h)
 local char=h.Parent
 if char==nil then return end
 for _,child in ipairs(char:GetChildren()) do
  if child.ClassName=='Tool' then unequipOne(h,child) end
 end
 syncTools()
end
local function heldBy(char)
 for _,item in ipairs(G.tools) do
  local st=G.ts[item[2]]
  if st and st.char and sameObj(item[1].Parent,char) then return item[1],item[2],st end
 end
end
local function activate(id,tool)
 local st=G.ts[id]
 if st and st.char and tool.Enabled then
  emitHere(id,'Activated')
 end
end
-- Accessories --------------------------------------------------------------------------
local function accessoryAnchor(char,acc,hs)
 local head=char:FindFirstChild('Head')
 local torso=char:FindFirstChild('UpperTorso')
 local lower=char:FindFirstChild('LowerTorso')
 local root=char:FindFirstChild('HumanoidRootPart')
 local kind=acc.AccessoryType
 local base,offset
 if kind==4 and torso then base,offset=torso,Vector3.new(0,torso.Size.Y/2,0)
 elseif kind==5 and torso then base,offset=torso,Vector3.new(torso.Size.X/2+hs.X/2,torso.Size.Y/2-hs.Y/2,0)
 elseif kind==6 and torso then base,offset=torso,Vector3.new(0,0,-(torso.Size.Z/2+hs.Z/2))
 elseif kind==7 and torso then base,offset=torso,Vector3.new(0,0,torso.Size.Z/2+hs.Z/2)
 elseif kind==8 and lower then base,offset=lower,Vector3.new(0,0,-(lower.Size.Z/2+hs.Z/2))
 elseif kind==3 and head then base,offset=head,Vector3.new(0,0,-(head.Size.Z/2+hs.Z/2))
 elseif head then base,offset=head,Vector3.new(0,head.Size.Y/2+hs.Y/2-0.05,0)
 else base,offset=root,Vector3.new(0,0,0) end
 return base,offset+acc.AttachmentPos
end
local function syncAccessories()
 G.accs=ofClass('Accessory')
 for _,item in ipairs(G.accs) do
  local acc,id=item[1],item[2]
  local st=G.as[id]
  if not st then st={} G.as[id]=st end
  st.acc=acc
  local char=holderOf(acc)
  if char and not st.char then
   st.char=char
   pcall(function()
    local handle=acc:FindFirstChild('Handle')
    if handle then
     st.handle,st.anch,st.coll=handle,handle.Anchored,handle.CanCollide
     handle.Anchored,handle.CanCollide=true,false
    end
   end)
  elseif not char and st.char then
   pcall(function()
    if st.handle and st.handle.Parent then st.handle.Anchored,st.handle.CanCollide=st.anch,st.coll end
   end)
   st.char,st.handle=nil,nil
  end
 end
end
local function follow()
 for _,st in pairs(G.ts) do
  if st.char and st.handle then
   pcall(function()
    local hand=st.char:FindFirstChild('RightHand') or st.char:FindFirstChild('HumanoidRootPart')
    st.handle.CFrame=hand.CFrame*CFrame.new(0,-0.45,-0.9)*CFrame.new(-st.tool.GripPos)
   end)
  end
 end
 for _,st in pairs(G.as) do
  if st.char and st.handle then
   pcall(function()
    local base,offset=accessoryAnchor(st.char,st.acc,st.handle.Size)
    st.handle.CFrame=base.CFrame*CFrame.new(offset)
   end)
  end
 end
end
-- Seats --------------------------------------------------------------------------------
-- Seats and humanoids are tracked by id: comparing Instances inside an __index call would borrow
-- the receiver twice.
local function seatOf(hid) for _,s in ipairs(G.sit) do if s.hid==hid then return s end end end
local function occupantOf(sid) for _,s in ipairs(G.sit) do if s.sid==sid then return s.h end end end
local function sitDown(h,hid,seat,sid)
 if hid==nil or seat.Disabled or occupantOf(sid)~=nil or seatOf(hid)~=nil then return false end
 local char=h.Parent
 local root=char and char:FindFirstChild('HumanoidRootPart')
 if not root or h.Health<=0 then return false end
 table.insert(G.sit,{h=h,hid=hid,seat=seat,sid=sid,root=root,anch=root.Anchored,jumped=true})
 root.Anchored=true
 h.Sit=true
 emitHere(hid,'Seated',true,seat)
 return true
end
local function standUp(s)
 for i,item in ipairs(G.sit) do if item==s then table.remove(G.sit,i) break end end
 pcall(function() s.root.Anchored=s.anch end)
 pcall(function() s.h.Sit=false end)
 pcall(function()
  if s.seat.Parent~=nil then
   s.root.CFrame=s.seat.CFrame*CFrame.new(0,s.seat.Size.Y/2+3,0)
   if s.seat.ClassName=='VehicleSeat' then s.seat.Throttle,s.seat.Steer=0,0 end
  end
 end)
 G.cool.player=G.now+1.5
 emitHere(s.hid,'Seated',false,nil)
end
local function seatStep()
 local keys=input.keys
 local pl=getPlayer()
 for i=#G.sit,1,-1 do
  local s=G.sit[i]
  local ok,leave=pcall(function()
   local seat,h,root=s.seat,s.h,s.root
   if seat.Parent==nil or h.Parent==nil or root.Parent==nil or seat.Disabled or h.Health<=0 or not h.Sit then return true end
   local mine=pl~=nil and pl.Character~=nil and sameObj(h.Parent,pl.Character)
   if mine then
    if keys.Space and not s.jumped then return true end
    s.jumped=keys.Space==true
   end
   root.CFrame=seat.CFrame*CFrame.new(0,seat.Size.Y/2+1.6,0)
   root.AssemblyLinearVelocity=Vector3.zero
   h.MoveDirection=Vector3.zero
   h.Jump=false
   if mine and seat.ClassName=='VehicleSeat' then
    seat.Throttle=((keys.W or keys.Up) and 1 or 0)-((keys.S or keys.Down) and 1 or 0)
    seat.Steer=((keys.D or keys.Right) and 1 or 0)-((keys.A or keys.Left) and 1 or 0)
   end
   return false
  end)
  if not ok or leave then standUp(s) end
 end
end
local function autoSeat()
 local pl=getPlayer()
 local char=pl and pl.Character
 local h=char and char:FindFirstChildOfClass('Humanoid')
 local root=char and char:FindFirstChild('HumanoidRootPart')
 G.hid=h and idOf('Humanoid',h) or nil
 if not h or not root or G.hid==nil or seatOf(G.hid)~=nil or (G.cool.player or 0)>G.now then return end
 for _,list in ipairs({G.seats[1],G.seats[2]}) do
  for _,item in ipairs(list) do
   local ok,hit=pcall(function()
    local seat=item[1]
    if seat.Disabled or occupantOf(item[2])~=nil then return false end
    local rel=seat.CFrame:Inverse()*root.Position
    local size=seat.Size
    return math.abs(rel.X)<=size.X/2+1.2 and math.abs(rel.Z)<=size.Z/2+1.2 and rel.Y>=-size.Y/2-0.5 and rel.Y<=size.Y/2+3.4
   end)
   if ok and hit then sitDown(h,G.hid,item[1],item[2]) return end
  end
 end
end
-- Pickup, drop and hotbar --------------------------------------------------------------
local function pickup()
 local pl=getPlayer()
 local char=pl and pl.Character
 local root=char and char:FindFirstChild('HumanoidRootPart')
 local bp=char and packOf(char)
 if not root or not bp then return end
 for _,item in ipairs(G.tools) do
  local tool,st=item[1],G.ts[item[2]]
  pcall(function()
   if tool.Parent~=nil and tool.Parent.ClassName=='Workspace' and st and st.noPickup<=G.now then
    local handle=tool:FindFirstChild('Handle')
    if handle and vector.magnitude(handle.Position-root.Position)<=5 then tool.Parent=bp end
   end
  end)
 end
end
local function inputStep()
 local keys=input.keys
 local pl=getPlayer()
 local char=pl and pl.Character
 local h=char and char:FindFirstChildOfClass('Humanoid')
 if not h then return end
 local prev=G.prev
 for n=1,9 do
  local key=tostring(n)
  if keys[key] and not prev[key] then
   local tool=G.hot[n]
   if tool and seatOf(G.hid)==nil then
    if sameObj(tool.Parent,char) then unequipAll(h) else equipTool(h,tool) end
   end
  end
 end
 local tool,id,st=heldBy(char)
 if tool then
  if keys.MouseButton1 and not prev.MouseButton1 then
   if tool.Enabled and not tool.ManualActivationOnly then activate(id,tool) end
   fb1d()
  elseif not keys.MouseButton1 and prev.MouseButton1 then
   if tool.Enabled then emitHere(id,'Deactivated') end
   fb1u()
  end
  if keys.Backspace and not prev.Backspace and tool.CanBeDropped then
   st.noPickup=G.now+2
   local root=char:FindFirstChild('HumanoidRootPart')
   local spot=root and root.CFrame*CFrame.new(0,0,-3)
   tool.Parent=char.Parent
   syncTools()
   if spot then pcall(function() tool.Handle.CFrame=spot end) end
  end
 end
 for _,key in ipairs({'1','2','3','4','5','6','7','8','9','MouseButton1','Backspace'}) do prev[key]=keys[key]==true end
end
local function gameStep(dt)
 if not isGameplayVm() then return end
 G.now+=dt
 G.clock-=dt
 if G.clock<=0 then
  G.clock=0.1
  syncTools()
  syncAccessories()
  G.seats={ofClass('Seat'),ofClass('VehicleSeat')}
  pickup()
  autoSeat()
 end
 inputStep()
 seatStep()
 follow()
end
-- Sound, SoundGroup, Animator, AnimationTrack, ParticleEmitter, HttpService ---------------
-- All state lives in this VM and advances on simulation time (`dt`). Purna has no audio device or
-- animation decoder yet, so a Sound/Track runs its clock (TimeLength / Animation.Length) without
-- producing audio or bone poses.
local SND,TRK,PRT={}, {}, {}
local effectsClock=0
local function fireObj(id,key,...) objectSignal(id,key)[2](...) end
local function isAlive(obj) return (pcall(function() return obj.ClassName end)) end
local function soundState(id,obj)
 local st=SND[id]
 if not st then st={obj=obj,playing=false,paused=false,pos=0,written=0,loops=0} SND[id]=st end
 return st
end
local function soundPlay(id,obj)
 local st=soundState(id,obj)
 if st.playing and not st.paused then return end
 local resumed=st.paused
 if not st.playing then st.pos=obj.TimePosition st.written=st.pos end
 st.playing,st.paused=true,false
 obj.Playing=true
 fireObj(id,resumed and 'Resumed' or 'Played',obj.SoundId)
end
local function soundPause(id,obj)
 local st=soundState(id,obj)
 if not st.playing or st.paused then return end
 st.paused=true
 obj.Playing=false
 fireObj(id,'Paused',obj.SoundId)
end
local function soundStop(id,obj)
 local st=soundState(id,obj)
 local was=st.playing
 st.playing,st.paused,st.pos,st.written,st.loops=false,false,0,0,0
 obj.Playing=false
 obj.TimePosition=0
 if was then fireObj(id,'Stopped',obj.SoundId) end
end
local function soundTick(id,st,dt)
 local obj=st.obj
 local active=st.playing and not st.paused
 local want=obj.Playing
 if want and not active then soundPlay(id,obj) active=true
 elseif not want and active then soundPause(id,obj) active=false end
 if not active then return end
 local seek=obj.TimePosition
 if math.abs(seek-st.written)>1e-4 then st.pos=seek end
 st.pos+=dt*obj.PlaybackSpeed
 local len=obj.TimeLength
 if len>0 and st.pos>=len then
  if obj.Looped then
   st.pos=st.pos%len
   st.loops+=1
   fireObj(id,'DidLoop',obj.SoundId,st.loops)
  else
   local sid=obj.SoundId
   st.playing,st.paused,st.pos,st.written,st.loops=false,false,0,0,0
   obj.Playing=false
   obj.TimePosition=0
   fireObj(id,'Ended',sid)
   return
  end
 end
 st.written=st.pos
 obj.TimePosition=st.pos
end
-- Animation tracks -----------------------------------------------------------------------
local function trackStep(tr,dt)
 local s=tr.__s
 if not tr.IsPlaying then return end
 local step=dt*tr.Speed
 tr.TimePosition+=step
 if s.weight<s.target then s.weight=math.min(s.target,s.weight+(s.fade>0 and dt/s.fade or 1))
 elseif s.weight>s.target then s.weight=math.max(s.target,s.weight-(s.fade>0 and dt/s.fade or 1)) end
 tr.WeightCurrent=s.weight
 if tr.Length>0 and tr.TimePosition>=tr.Length and not s.stopping then
  if tr.Looped then
   tr.TimePosition=tr.TimePosition%tr.Length
   s.fireLoop()
  else
   tr.TimePosition=tr.Length
   tr:Stop(0)
  end
 end
 if s.stopping and s.weight<=0 then
  tr.IsPlaying=false
  s.stopping=false
  s.fireEnded()
 end
end
local function newTrack(animatorId,anim)
 local stopped,fireStopped=signal()
 local ended,fireEnded=signal()
 local loop,fireLoop=signal()
 local keyframe=signal()
 local tr={Animation=anim,Length=anim.Length,Looped=anim.Looped,Priority=0,Speed=1,TimePosition=0,
  WeightCurrent=0,WeightTarget=1,IsPlaying=false,Stopped=stopped,Ended=ended,DidLoop=loop,
  KeyframeReached=keyframe,Name='AnimationTrack',ClassName='AnimationTrack'}
 local s={weight=0,target=1,fade=0.1,stopping=false,fireEnded=fireEnded,fireLoop=function() fireLoop() end}
 tr.__s=s
 function tr:Play(fade,weight,speed)
  fade=fade or 0.1
  s.fade,s.target,s.stopping=fade,weight or 1,false
  self.WeightTarget=s.target
  if speed then self.Speed=speed end
  if fade<=0 then s.weight=s.target self.WeightCurrent=s.weight end
  if not self.IsPlaying then
   self.IsPlaying=true
   self.TimePosition=0
   if animatorId then fireObj(animatorId,'AnimationPlayed',self) end
  end
 end
 function tr:Stop(fade)
  if not self.IsPlaying or s.stopping then return end
  s.fade,s.target,s.stopping=fade or 0.1,0,true
  self.WeightTarget=0
  fireStopped()
  if s.fade<=0 then s.weight=0 self.WeightCurrent=0 self.IsPlaying=false s.stopping=false fireEnded() end
 end
 function tr:AdjustSpeed(speed) self.Speed=speed end
 function tr:AdjustWeight(weight,fade)
  s.target,s.fade=weight,fade or 0.1
  self.WeightTarget=weight
  if s.fade<=0 then s.weight=weight self.WeightCurrent=weight end
 end
 function tr:Destroy() self:Stop(0) TRK[self]=nil end
 TRK[tr]=animatorId or true
 return tr
end
local function animatorOf(humanoid)
 for _,child in ipairs(humanoid:GetChildren()) do
  if child.ClassName=='Animator' then return child end
 end
 return Instance.new('Animator',humanoid)
end
-- ParticleEmitter: a logical particle pool (count and lifetimes), ready for a renderer ----
local function emitterState(id,obj)
 local st=PRT[id]
 if not st then st={obj=obj,born={},acc=0} PRT[id]=st end
 return st
end
local function emitterSpawn(st,n)
 local life=math.max(0.001,st.obj.Lifetime)
 for _=1,n do
  if #st.born>=5000 then break end
  table.insert(st.born,effectsClock+life)
 end
end
local function emitterTick(st,dt)
 local obj=st.obj
 if obj.Enabled and obj.Rate>0 then
  st.acc+=obj.Rate*dt
  local n=math.floor(st.acc)
  st.acc-=n
  emitterSpawn(st,n)
 end
 local keep={}
 for _,death in ipairs(st.born) do if death>effectsClock then table.insert(keep,death) end end
 st.born=keep
end
local scanClock=0
local function effectsStep(dt)
 effectsClock+=dt
 scanClock-=dt
 if scanClock<=0 then
  scanClock=0.25
  for _,item in ipairs(ofClass('Sound')) do
   local id=item[2]
   if not SND[id] then
    local st=soundState(id,item[1])
    if item[1].Playing then soundPlay(id,item[1]) end
   end
  end
  for _,item in ipairs(ofClass('ParticleEmitter')) do emitterState(item[2],item[1]) end
 end
 for id,st in pairs(SND) do
  if isAlive(st.obj) then soundTick(id,st,dt) else SND[id]=nil end
 end
 for tr in pairs(TRK) do trackStep(tr,dt) end
 for id,st in pairs(PRT) do
  if isAlive(st.obj) then emitterTick(st,dt) else PRT[id]=nil end
 end
end
-- HttpService -----------------------------------------------------------------------------
local escapes={['"']='\\"',['\\']='\\\\',['\b']='\\b',['\f']='\\f',['\n']='\\n',['\r']='\\r',['\t']='\\t'}
local function jsonString(s)
 return '"'..string.gsub(s,'[%c"\\]',function(c) return escapes[c] or string.format('\\u%04x',string.byte(c)) end)..'"'
end
local function jsonEncode(v,depth)
 depth=depth or 0
 if depth>100 then error('Cannot convert table: nesting too deep') end
 local t=type(v)
 if t=='nil' then return 'null'
 elseif t=='boolean' then return tostring(v)
 elseif t=='number' then
  if v~=v or v==math.huge or v==-math.huge then error('Cannot convert number to JSON') end
  if v==math.floor(v) and math.abs(v)<1e15 then return string.format('%d',v) end
  return string.format('%.14g',v)
 elseif t=='string' then return jsonString(v)
 elseif t=='table' then
  local n=#v
  local array,count=true,0
  for k in pairs(v) do
   count+=1
   if type(k)~='number' or k<1 or k>n or k~=math.floor(k) then array=false end
  end
  local out={}
  if array and count==n then
   for i=1,n do out[i]=jsonEncode(v[i],depth+1) end
   return '['..table.concat(out,',')..']'
  end
  for k,x in pairs(v) do
   if type(k)~='string' then error('Cannot convert table with non-string keys to JSON') end
   table.insert(out,jsonString(k)..':'..jsonEncode(x,depth+1))
  end
  table.sort(out)
  return '{'..table.concat(out,',')..'}'
 end
 error('Cannot convert '..typeof(v)..' to JSON')
end
local function jsonDecode(s)
 assert(type(s)=='string','JSONDecode expects a string')
 local pos=1
 local function ws() pos=string.find(s,'[^ \t\r\n]',pos) or #s+1 end
 local function fail(msg) error('Can\'t parse JSON: '..msg..' at position '..pos,0) end
 local value
 local unescape={b='\b',f='\f',n='\n',r='\r',t='\t',['"']='"',['\\']='\\',['/']='/'}
 local function str()
  pos+=1
  local out={}
  while true do
   local c=string.sub(s,pos,pos)
   if c=='' then fail('unterminated string') end
   if c=='"' then pos+=1 break end
   if c=='\\' then
    local e=string.sub(s,pos+1,pos+1)
    if e=='u' then
     local cp=tonumber(string.sub(s,pos+2,pos+5),16)
     if not cp then fail('bad unicode escape') end
     table.insert(out,utf8.char(cp))
     pos+=6
    elseif unescape[e] then table.insert(out,unescape[e]) pos+=2
    else fail('bad escape') end
   else table.insert(out,c) pos+=1 end
  end
  return table.concat(out)
 end
 function value()
  ws()
  local c=string.sub(s,pos,pos)
  if c=='{' then
   pos+=1
   local t={}
   ws()
   if string.sub(s,pos,pos)=='}' then pos+=1 return t end
   while true do
    ws()
    if string.sub(s,pos,pos)~='"' then fail('expected a string key') end
    local k=str()
    ws()
    if string.sub(s,pos,pos)~=':' then fail('expected :') end
    pos+=1
    t[k]=value()
    ws()
    local d=string.sub(s,pos,pos)
    pos+=1
    if d=='}' then return t elseif d~=',' then fail('expected , or }') end
   end
  elseif c=='[' then
   pos+=1
   local t,n={},0
   ws()
   if string.sub(s,pos,pos)==']' then pos+=1 return t end
   while true do
    n+=1
    t[n]=value()
    ws()
    local d=string.sub(s,pos,pos)
    pos+=1
    if d==']' then return t elseif d~=',' then fail('expected , or ]') end
   end
  elseif c=='"' then return str()
  elseif string.sub(s,pos,pos+3)=='true' then pos+=4 return true
  elseif string.sub(s,pos,pos+4)=='false' then pos+=5 return false
  elseif string.sub(s,pos,pos+3)=='null' then pos+=4 return nil
  end
  local num=string.match(s,'^-?%d+%.?%d*[eE]?[+-]?%d*',pos)
  if not num then fail('unexpected character') end
  pos+=#num
  local n=tonumber(num)
  if not n then fail('bad number') end
  return n
 end
 local result=value()
 ws()
 if pos<=#s then fail('trailing characters') end
 return result
end
local http={Name='HttpService',HttpEnabled=false}
function http:GenerateGUID(wrap)
 local guid=string.gsub('xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx','[xy]',function(c)
  return string.format('%x',c=='x' and math.random(0,15) or math.random(8,11))
 end)
 if wrap==false then return guid end
 return '{'..guid..'}'
end
function http:JSONEncode(value) return jsonEncode(value) end
function http:JSONDecode(text) return jsonDecode(text) end
function http:UrlEncode(text)
 return (string.gsub(tostring(text),'[^%w%-_%.~]',function(c) return string.format('%%%02X',string.byte(c)) end))
end
local function noNetwork() error('Http requests are not available: Purna runs offline and HttpService has no network backend',2) end
http.GetAsync,http.PostAsync,http.RequestAsync=noNetwork,noNetwork,noNetwork
-- Members the Rust bindings ask for when a key is not a property or child.
local members={
 Tool={
  Equipped=function(id) return objectSignal(id,'Equipped')[1] end,
  Unequipped=function(id) return objectSignal(id,'Unequipped')[1] end,
  Activated=function(id) return objectSignal(id,'Activated')[1] end,
  Deactivated=function(id) return objectSignal(id,'Deactivated')[1] end,
  Activate=function(id,obj) return function() syncTools() activate(id,obj) end end,
 },
 Seat={
  Occupant=function(id) return occupantOf(id) end,
  Sit=function(id,obj) return function(_,h) return sitDown(h,idOf('Humanoid',h),obj,id) end end,
 },
 Humanoid={
  Seated=function(id) return objectSignal(id,'Seated')[1] end,
  SeatPart=function(id) local s=seatOf(id) return s and s.seat or nil end,
  EquipTool=function(id,obj) return function(_,tool) equipTool(obj,tool) end end,
  UnequipTools=function(id,obj) return function() unequipAll(obj) end end,
  AddAccessory=function(id,obj) return function(_,acc) acc.Parent=obj.Parent syncAccessories() end end,
  GetAccessories=function(id,obj) return function()
   local out={}
   if obj.Parent then for _,c in ipairs(obj.Parent:GetChildren()) do if c.ClassName=='Accessory' then table.insert(out,c) end end end
   return out
  end end,
  RemoveAccessories=function(id,obj) return function()
   if obj.Parent then for _,c in ipairs(obj.Parent:GetChildren()) do if c.ClassName=='Accessory' then c:Destroy() end end end
   syncAccessories()
  end end,
 },
}
members.VehicleSeat={
 Occupant=members.Seat.Occupant,
 Sit=members.Seat.Sit,
 ThrottleFloat=function(id,obj) return obj.Throttle end,
 SteerFloat=function(id,obj) return obj.Steer end,
}
members.Sound={
 Played=function(id) return objectSignal(id,'Played')[1] end,
 Paused=function(id) return objectSignal(id,'Paused')[1] end,
 Resumed=function(id) return objectSignal(id,'Resumed')[1] end,
 Stopped=function(id) return objectSignal(id,'Stopped')[1] end,
 Ended=function(id) return objectSignal(id,'Ended')[1] end,
 DidLoop=function(id) return objectSignal(id,'DidLoop')[1] end,
 Play=function(id,obj) return function() soundPlay(id,obj) end end,
 Pause=function(id,obj) return function() soundPause(id,obj) end end,
 Stop=function(id,obj) return function() soundStop(id,obj) end end,
 Resume=function(id,obj) return function()
  local st=soundState(id,obj)
  if st.paused then soundPlay(id,obj) end
 end end,
 IsPlaying=function(id,obj) local st=SND[id] return st~=nil and st.playing and not st.paused end,
 IsPaused=function(id,obj) local st=SND[id] return st~=nil and st.paused end,
 IsLoaded=function() return true end,
}
members.SoundService={
 PlayLocalSound=function(id,obj) return function(_,sound) sound:Play() end end,
}
members.Animator={
 AnimationPlayed=function(id) return objectSignal(id,'AnimationPlayed')[1] end,
 LoadAnimation=function(id,obj) return function(_,anim)
  assert(type(anim)=='userdata' and anim.ClassName=='Animation','LoadAnimation expects an Animation')
  return newTrack(id,anim)
 end end,
 GetPlayingAnimationTracks=function(id,obj) return function()
  local out={}
  for tr,owner in pairs(TRK) do if owner==id and tr.IsPlaying then table.insert(out,tr) end end
  return out
 end end,
 StepAnimations=function(id,obj) return function(_,dt)
  for tr,owner in pairs(TRK) do if owner==id then trackStep(tr,dt) end end
 end end,
}
members.Humanoid.LoadAnimation=function(id,obj) return function(_,anim) return animatorOf(obj):LoadAnimation(anim) end end
members.ParticleEmitter={
 Emit=function(id,obj) return function(_,n)
  emitterSpawn(emitterState(id,obj),n or 1)
 end end,
 Clear=function(id,obj) return function() emitterState(id,obj).born={} end end,
 GetParticleCount=function(id,obj) return function()
  local st=emitterState(id,obj)
  local n=0
  for _,death in ipairs(st.born) do if death>effectsClock then n+=1 end end
  return n
 end end,
}
local function member(id,obj,class,key)
 local group=members[class]
 local make=group and group[key]
 if make then return {make(id,obj)} end
end
local hovered={}
local hooks
hooks={
 remoteEvent=function(id,side) return remote(id)[side][1] end,
 remoteSend=function(id,side,...) send({op='event',target=side,id=id,args=table.pack(...)}) end,
 setRemoteInvoke=function(id,side,f) remote(id).handlers[side]=f end,
 getRemoteInvoke=function(id,side) return remote(id).handlers[side] end,
 remoteInvoke=function(id,side,...)
  reqn+=1
  local req=reqn
  local r={co=coroutine.running()}
  pending[req]=r
  send({op='invoke',target=side,id=id,req=req,args=table.pack(...)})
  if not r.done then
   assert(coroutine.isyieldable(),'Invoke requires a yieldable thread')
   r.waiting=true
   coroutine.yield()
  end
  pending[req]=nil
  if not r.ok then error(r.args[1],0) end
  return table.unpack(r.args,1,r.args.n)
 end,
 remoteInvokeFn=function(id,side)
  return function(_,...)
   local player=getPlayer()
   if side=='server' then return hooks.remoteInvoke(id,side,player,...) end
   assert(type(...)=='table','InvokeClient expects a Player')
   return hooks.remoteInvoke(id,side,select(2,...))
  end
 end,
 objectSignal=function(id,key) return objectSignal(id,key)[1] end,
 holdBegin=holdBegin,
 holdEnd=holdEnd,
 click=function(id,obj,right,player)
  if not inRange(obj,player) then return false end
  emit(id,right and 'RightMouseClick' or 'MouseClick',player)
  return true
 end,
 hover=function(id,obj,entering,player)
  if entering then
   if hovered[id] or not inRange(obj,player) then return false end
   hovered[id]=true
   emit(id,'MouseHoverEnter',player)
  else
   if not hovered[id] then return false end
   hovered[id]=nil
   emit(id,'MouseHoverLeave',player)
  end
  return true
 end,
 bridge=function(on) bridged=on end,
 member=member,
 drain=function() local out=outbox outbox={} return out end,
 receive=receive,
 event=function(id) return bindable(id)[1] end,
 fire=function(id,...) bindable(id)[2](...) end,
 changed=valueChanged,
 setInvoke=function(id,f) invokes[id]=f end,
 getInvoke=function(id) return invokes[id] end,
 invoke=function(id,...)
  local f=invokes[id]
  if not f then error('Attempted to call BindableFunction.Invoke with no OnInvoke callback') end
  return f(...)
 end,
}
return {HttpService=http,CollectionService=collection,RunService=run,TweenService=tween,UserInputService=input,InputService=input,Debris=debris}, function(dt,postPhase)
 if postPhase then
  after(dt)
  beat(dt)
  draw(dt)
  promptStep(dt)
  gameStep(dt)
  effectsStep(dt)
  return
 end
 now+=dt
 local batch=queue
 queue={}
 local ready={}
 for _,job in ipairs(batch) do
  if job.at>now then table.insert(queue,job) else table.insert(ready,job) end
 end
 for _,job in ipairs(ready) do
  if coroutine.status(job.co)=='suspended' then
   if job.args then resume(job.co,table.unpack(job.args,1,job.args.n))
   else resume(job.co,now-job.start) end
  end
 end
 step(now,dt)
 before(dt)
end,waitForChild,humanoidSignal,propertySignal,propertyChanged,hooks
"#;
