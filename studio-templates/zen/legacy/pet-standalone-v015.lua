-- Independent pet; Agent reactions are optional. Artwork: CC BY-NC-SA 4.0.
local actions={thinking="thinking",running="working",working="working",tool="working",tool_result="result",result="result",reviewing="result",waiting_approval="waiting",waiting_input="waiting",completed="success",error="error"}
local labels={thinking="思考中",running="工作中",working="工作中",tool="工具执行",tool_result="清点归档",result="清点归档",reviewing="审核中",waiting_approval="等待授权",waiting_input="等待回答",completed="已完成",error="错误"}
return {
 api_version=1,id="pet.dsh",name="透明宠物",animated=true,default_background="#00000000",
 properties={
  pet={type="pet",label="宠物素材",default="dsh"},
  react_to_agents={type="boolean",label="响应 Agent（关闭后独立运行）",default=true},
  provider={type="enum",label="Agent",default="any",options={"any","dsh","codex","kimi","claude","cursor"}},
  framing={type="enum",label="画面范围",default="自动主体裁剪",options={"自动主体裁剪","完整画面"}},
  scale={type="number",label="主体缩放（65%–100%）",default=1,min=0.65,max=1},
  fps={type="number",label="工作动画 FPS（不超过素材采样率）",default=6,min=1,max=12},
  show_status={type="boolean",label="显示状态",default=true}
 },
 inputs={state={type="string",default_binding="agents.any.state"},needs_attention={type="boolean",default_binding="agents.any.needs_attention"}},
 render=function(c)
  local w,h=c.size.width,c.size.height
  local ink=c.theme and c.theme.foreground or "#E8E8EC"
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local s=c.state local now=c.time.animation_elapsed local pet=c.pet
  if not pet then
   s.active=false
   return {{type="text",x=2,y=math.max(0,(h-14)/2),width=math.max(1,w-4),height=math.min(28,h),font_size=12,text="导入宠物素材",color=muted,align="center"}}
  end
  local exclusive=c.pet_control and c.pet_control.enabled
  if s.exclusive~=exclusive then s.rest_action=nil s.exclusive=exclusive end
  local state=c.props.react_to_agents and c.data.state or "idle"
  local action=actions[state]
  -- Unavailable/unbound values cannot turn a stale attention flag into a wait.
  if action and c.data.needs_attention then action="waiting" end
  local identity=c.props.pet..":"..c.props.provider..":"..tostring(c.props.react_to_agents)..":"..tostring(exclusive)..":"..tostring(state)..":"..tostring(action)
  if s.identity~=identity then s.identity=identity s.started=now end
  local clip=action and pet.clips[action] local frame=0 local caption=labels[state] or "休闲"
  local rate=clip and math.min(c.props.fps,clip.fps) or 2
  local rest_at=now
  if clip then
   frame=math.floor(math.max(0,now-s.started)*rate+1e-9)
   if (action=="success" or action=="error") and frame>=clip.frames then
    rest_at=s.started+clip.frames/rate clip=nil
   end
  end
  s.active=clip~=nil
  if clip then
   s.rest_action=nil
  else
   caption="休闲"
   -- Safe neutral motions only: no authorization, error or celebration cues.
   local choices={"idle"}
   for _,a in ipairs({"thinking","working","result"}) do
    if not exclusive and pet.clips[a] then choices[#choices+1]=a end
   end
   if not s.rest_action then s.rest_action="idle" s.rest_started=rest_at end
   local duration=pet.clips[s.rest_action].frames/2
   if now>=s.rest_started+duration then
    local previous=1
    for i,a in ipairs(choices) do if a==s.rest_action then previous=i end end
    s.rng=(s.rng*16807)%2147483647
    local next_index=1
    if #choices>1 then
     next_index=1+s.rng%(#choices-1)
     if next_index>=previous then next_index=next_index+1 end
    end
    s.rest_action=choices[next_index]
    -- Jump over missed frames; never enqueue or replay skipped segments.
    local boundary=s.rest_started+duration
    local next_duration=pet.clips[s.rest_action].frames/2
    s.rest_started=now-((now-boundary)%next_duration)
   end
   action=s.rest_action clip=pet.clips[action] rate=2
   frame=math.floor(math.max(0,now-s.rest_started)*rate)
  end
  local small=c.variant=="nano" or c.variant=="mini"
  local footer=c.props.show_status and (small and 14 or 20) or 0
  local area=math.max(1,h-footer) local scale=c.props.scale
  local n={{type="image",asset="pets/"..pet.id.."/"..action.."/"..string.format("%03d",frame%clip.frames)..".png",x=w*(1-scale)/2,y=area*(1-scale)/2,width=w*scale,height=area*scale,fit="contain"}}
  if c.props.framing=="自动主体裁剪" then n[1].crop=c.pet_crop end
  if footer>0 then
   n[#n+1]={type="text",text=caption,x=2,y=math.max(0,h-footer),width=math.max(1,w-4),height=footer,font_size=small and 12 or 14,align="center",color=s.active and (state=="error" and (c.theme and c.theme.red or "#FF6B72") or ink) or muted}
  end
  return n
 end
}
