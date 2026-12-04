-- DSH artwork: CC BY-NC-SA 4.0; bundled default or project-owned import.
local actions={thinking="thinking",running="working",working="working",tool="working",tool_result="result",result="result",reviewing="result",waiting_approval="waiting",waiting_input="waiting",completed="success",error="error"}
local labels={idle="待机",thinking="思考中",running="工作中",working="工作中",tool="工具执行",tool_result="清点归档",result="清点归档",reviewing="审核中",waiting_approval="等待授权",waiting_input="等待回答",completed="已完成",error="错误",interrupted="已中止",offline="离线",unknown="未知",stale="状态过期"}
return {
 api_version=1,id="pet.dsh",name="透明宠物",animated=true,default_background="#00000000",
 properties={
  pet={type="pet",label="宠物素材",default="dsh"},
  provider={type="enum",label="Agent",default="dsh",options={"dsh","codex","kimi","claude","cursor"}},
  fps={type="number",label="工作动画 FPS（不超过素材采样率）",default=6,min=1,max=12},
  show_status={type="boolean",label="显示状态",default=true}
 },
 inputs={state={type="string",default_binding="agents.dsh.state"},needs_attention={type="boolean",default_binding="agents.dsh.needs_attention"}},
 render=function(c)
  local w,h=c.size.width,c.size.height
  local ink=c.theme and c.theme.foreground or "#E8E8EC"
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local state=c.data.state or "unknown"
  local unavailable=state=="offline" or state=="unknown" or state=="stale" or not labels[state]
  local action=unavailable and "idle" or (c.data.needs_attention and "waiting" or actions[state] or "idle")
  local identity=c.props.pet..":"..c.props.provider..":"..state..":"..tostring(c.data.needs_attention)
  local s=c.state local now=c.time.animation_elapsed
  if s.identity~=identity then s.identity=identity s.started=now end
  local pet=c.pet local caption=labels[state] or "未知"
  if not pet then
   s.active=false
   return {{type="text",x=2,y=math.max(0,(h-14)/2),width=math.max(1,w-4),height=math.min(28,h),font_size=12,text="导入宠物素材",color=muted,align="center"}}
  end
  local clip=pet.clips[action]
  if not clip then action="idle" clip=pet.clips.idle caption=caption.." · 待机回退" end
  local rate=action=="idle" and 2 or math.min(c.props.fps,clip.fps)
  local frame=math.floor(math.max(0,now-s.started)*rate)
  if (action=="success" or action=="error") and frame>=clip.frames then
   action="idle" clip=pet.clips.idle rate=2
   frame=math.floor(math.max(0,now-s.started-pet.clips[actions[state]].frames/math.min(c.props.fps,pet.clips[actions[state]].fps))*rate)
  end
  if unavailable then frame=0 end
  s.active=not unavailable and action~="idle"
  local small=c.variant=="nano" or c.variant=="mini"
  local footer=c.props.show_status and (small and 14 or 20) or 0
  local n={{type="image",asset="pets/"..pet.id.."/"..action.."/"..string.format("%03d",frame%clip.frames)..".png",x=0,y=0,width=w,height=math.max(1,h-footer),fit="contain"}}
  if footer>0 then
   n[#n+1]={type="text",text=caption,x=2,y=math.max(0,h-footer),width=math.max(1,w-4),height=footer,font_size=small and 12 or 14,align="center",color=state=="error" and (c.theme and c.theme.red or "#FF6B72") or ((unavailable or state=="idle") and muted or ink)}
  end
  return n
 end
}
