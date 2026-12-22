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
local context,tagged=purnaContext,purnaTagged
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
local hooks={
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
