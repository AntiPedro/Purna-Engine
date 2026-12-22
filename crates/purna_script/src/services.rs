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
  promptStep(dt)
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
