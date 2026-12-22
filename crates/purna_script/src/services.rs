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

-- Audio, Animation, VFX, and UI runtime ------------------------------------------------
local animTracks = {}
local particleBursts = {}
local function effectiveVolume(snd)
 local v = snd.Volume
 pcall(function()
  local sg = snd.SoundGroup
  if sg ~= nil then v = v * sg.Volume end
 end)
 return v
end
local function soundStep(dt)
 for _, item in ipairs(ofClass('Sound')) do
  local snd, id = item[1], item[2]
  pcall(function()
   if snd.Playing then
    local len = math.max(0.01, snd.TimeLength)
    local nextPos = snd.TimePosition + dt * math.max(0, snd.PlaybackSpeed)
    if nextPos >= len then
     if snd.Looped then
      snd.TimePosition = nextPos % len
     else
      snd.TimePosition = 0
      snd.Playing = false
      objectSignal(id, 'Ended')[2](snd.SoundId)
     end
    else
     snd.TimePosition = nextPos
    end
   end
  end)
 end
end
local function makeTrack(animatorId, anim)
 local stoppedSig, fireStopped = signal()
 local endedSig, fireEnded = signal()
 local keyframeSig, fireKeyframe = signal()
 local track = {
  Name = anim.Name .. 'Track',
  Animation = anim,
  IsPlaying = false,
  Length = 1.0,
  TimePosition = 0.0,
  Speed = 1.0,
  Looped = false,
  WeightCurrent = 1.0,
  Priority = 'Action',
  Stopped = stoppedSig,
  Ended = endedSig,
  KeyframeReached = keyframeSig,
  _fireStopped = fireStopped,
  _fireEnded = fireEnded,
 }
 function track:Play(fadeTime, weight, speed)
  if speed ~= nil then self.Speed = speed end
  if weight ~= nil then self.WeightCurrent = weight end
  self.TimePosition = 0
  self.IsPlaying = true
 end
 function track:Stop(fadeTime)
  if self.IsPlaying then
   self.IsPlaying = false
   fireStopped()
  end
 end
 function track:AdjustSpeed(speed) self.Speed = speed or 1 end
 function track:AdjustWeight(weight) self.WeightCurrent = weight or 1 end
 local list = animTracks[animatorId]
 if not list then list = {} animTracks[animatorId] = list end
 table.insert(list, track)
 return track
end
local function animStep(dt)
 for animatorId, list in pairs(animTracks) do
  for _, trk in ipairs(list) do
   if trk.IsPlaying then
    local len = math.max(0.01, trk.Length)
    local nxt = trk.TimePosition + dt * trk.Speed
    if nxt >= len then
     if trk.Looped then
      trk.TimePosition = nxt % len
     else
      trk.TimePosition = len
      trk.IsPlaying = false
      trk._fireEnded()
      trk._fireStopped()
     end
    else
     trk.TimePosition = nxt
    end
   end
  end
 end
end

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
 IsPlaying=function(id,obj) return obj.Playing end,
 Played=function(id) return objectSignal(id,'Played')[1] end,
 Stopped=function(id) return objectSignal(id,'Stopped')[1] end,
 Ended=function(id) return objectSignal(id,'Ended')[1] end,
 Paused=function(id) return objectSignal(id,'Paused')[1] end,
 Resumed=function(id) return objectSignal(id,'Resumed')[1] end,
 Play=function(id,obj) return function()
  obj.TimePosition=0
  obj.Playing=true
  local _v=effectiveVolume(obj)
  objectSignal(id,'Played')[2](obj.SoundId)
 end end,
 Stop=function(id,obj) return function()
  obj.Playing=false
  obj.TimePosition=0
  objectSignal(id,'Stopped')[2](obj.SoundId)
 end end,
 Pause=function(id,obj) return function()
  obj.Playing=false
  objectSignal(id,'Paused')[2](obj.SoundId)
 end end,
 Resume=function(id,obj) return function()
  obj.Playing=true
  objectSignal(id,'Resumed')[2](obj.SoundId)
 end end,
}
members.Animator={
 LoadAnimation=function(id,obj) return function(_,anim)
  assert(anim ~= nil and anim.ClassName == 'Animation', 'LoadAnimation expects an Animation')
  return makeTrack(id,anim)
 end end,
 GetPlayingAnimationTracks=function(id,obj) return function()
  local out={}
  for _,trk in ipairs(animTracks[id] or {}) do
   if trk.IsPlaying then table.insert(out,trk) end
  end
  return out
 end end,
}
members.AnimationController=members.Animator
members.ParticleEmitter={
 Emit=function(id,obj) return function(_,count)
  local n = math.max(0, math.floor(count or 16))
  particleBursts[id] = (particleBursts[id] or 0) + n
 end end,
 Clear=function(id,obj) return function()
  particleBursts[id] = 0
 end end,
}
members.Trail={
 Clear=function(id,obj) return function() end end,
}
members.TextBox={
 Focused=function(id) return objectSignal(id,'Focused')[1] end,
 FocusLost=function(id) return objectSignal(id,'FocusLost')[1] end,
 CaptureFocus=function(id,obj) return function() objectSignal(id,'Focused')[2]() end end,
 ReleaseFocus=function(id,obj) return function(_,submitted) objectSignal(id,'FocusLost')[2](submitted == true) end end,
}
members.ImageButton={
 MouseButton1Click=function(id) return objectSignal(id,'MouseButton1Click')[1] end,
 MouseButton1Down=function(id) return objectSignal(id,'MouseButton1Down')[1] end,
 MouseButton1Up=function(id) return objectSignal(id,'MouseButton1Up')[1] end,
 MouseEnter=function(id) return objectSignal(id,'MouseEnter')[1] end,
 MouseLeave=function(id) return objectSignal(id,'MouseLeave')[1] end,
}
members.TextButton=members.ImageButton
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
return {CollectionService=collection,RunService=run,TweenService=tween,UserInputService=input,InputService=input,Debris=debris}, function(dt,postPhase)
 if postPhase then
  after(dt)
  beat(dt)
  draw(dt)
  soundStep(dt)
  animStep(dt)
  promptStep(dt)
  gameStep(dt)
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
