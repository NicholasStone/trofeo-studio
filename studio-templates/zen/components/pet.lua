-- Independent pet; Agent reactions are optional. Artwork: CC BY-NC-SA 4.0.
local actions={thinking="thinking",running="working",working="working",tool="working",tool_result="result",result="result",reviewing="result",waiting_approval="waiting",waiting_input="waiting",completed="success",error="error"}
local labels={thinking="思考中",running="工作中",working="工作中",tool="工具执行",tool_result="清点归档",result="清点归档",reviewing="审核中",waiting_approval="等待授权",waiting_input="等待回答",completed="已完成",error="错误"}
return {
 api_version=1,id="pet.dsh",name="透明宠物",animated=true,pet_native_timing=true,default_background="#00000000",
 -- nano was removed in 0.18; old instances still render via their saved variant.
 sizes={mini={width=160,height=80},normal={width=320,height=160},large={width=480,height=320}},
 properties={
  pet={type="pet",label="宠物素材",default="dsh"},
  react_to_agents={type="boolean",label="响应 Agent（关闭后独立运行）",default=true},
  follow_music={type="boolean",label="跟随音乐",default=true},
  provider={type="enum",label="Agent",default="any",options={"any","dsh","codex","kimi","claude","cursor"}},
  framing={type="enum",label="画面范围",default="自动主体裁剪",options={"自动主体裁剪","完整画面"}},
  fit={type="enum",label="图片适配",default="contain",options={"contain","cover"}},
  scale={type="number",label="主体缩放（65%–100%）",default=1,min=0.65,max=1},
  fps={type="number",label="动画 FPS（不超过素材采样率）",default=12,min=1,max=12},
  idle_interval={type="number",label="待机间隔",default=5,min=0,max=60},
  show_status={type="boolean",label="显示状态",default=true}
 },
 inputs={state={type="string",default_binding="agents.any.state"},needs_attention={type="boolean",default_binding="agents.any.needs_attention"},media_state={type="string",default_binding="media.state"}},
 render=function(c)
  local w,h=c.size.width,c.size.height
  local ink=c.theme and c.theme.foreground or "#E8E8EC"
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local s=c.state local now=c.time.animation_elapsed local pet=c.pet
  if not pet then
   s.active=false s.animation_active=false
   return {{type="text",x=2,y=math.max(0,(h-14)/2),width=math.max(1,w-4),height=math.min(28,h),font_size=12,text="导入宠物素材",color=muted,align="center"}}
  end
  local exclusive=c.pet_control and c.pet_control.enabled
  local state=c.props.react_to_agents and c.data.state or "idle"
  local group=actions[state]
  -- Attention cannot revive unavailable/unbound states.
  if group and c.data.needs_attention then group="waiting" end
  if group and not pet.clips[group] and not (pet.groups and pet.groups[group]) then group=nil end
  local agent_identity=c.props.pet..":"..c.props.provider..":"..tostring(c.props.react_to_agents)..":"..tostring(exclusive)..":"..tostring(group)
  if s.agent_identity~=agent_identity then
   s.agent_identity=agent_identity s.started=now s.current=nil s.terminal_done=false
  end
  s.last=s.last or {}
  if group and s.current and (group=="success" or group=="error") and not s.terminal_done then
   local clip=pet.clips[s.current]
   local duration=clip.frames/math.min(c.props.fps,clip.fps)
   if now+1e-9>=s.started+duration then
    s.started=s.started+duration s.current=nil s.terminal_done=true
   end
  end
  if s.terminal_done then group=nil end
  -- 音乐动作只进播放中的待机池；普通 idle 分组与旧 v1 混合池保持原样。
  -- Agent 和第三方独占期间音乐不参与 identity，避免打断当前动作。
  local music=not group and not exclusive and c.props.follow_music and c.data.media_state=="playing" and pet.groups and pet.groups.idle and pet.clips.idle_hum~=nil or false
  local identity=agent_identity..":"..tostring(music)
  if s.identity~=identity then
   -- 换池重置已有片段，但不清除 terminal_done；终态刚播完时 current
   -- 已清空，保留其回待机时间边界，迟到 tick 仍按原时钟跳帧。
   s.identity=identity
   if s.current then s.started=now s.current=nil end
  end
  s.active=group~=nil
  local pool
  if group then
   pool=pet.groups and pet.groups[group] or {group}
  elseif exclusive then
   -- Empty/expired/revoked third-party control remains ordinary idle forever.
   pool={"idle"}
  elseif pet.groups and pet.groups.idle then
   pool=music and {"idle","idle_hum"} or pet.groups.idle
   if music then
    -- 旧素材可能只有哼歌；仅加入其实际提供的音乐片段。
    for _,a in ipairs({"idle_sway","idle_flute","idle_violin"}) do
     if pet.clips[a] then pool[#pool+1]=a end
    end
   end
  else
   -- v1 projects without groups retain their neutral mixed rest motions.
   pool={"idle"}
   for _,a in ipairs({"thinking","working","result"}) do
    if pet.clips[a] then pool[#pool+1]=a end
   end
  end
  local pool_key=group or "idle"
  if not s.current then
   local previous=group and s.last[pool_key] or nil
   local index=1
   if previous and #pool>1 then
    local old=1
    for i,a in ipairs(pool) do if a==previous then old=i end end
    s.rng=(s.rng*16807)%2147483647
    index=1+s.rng%(#pool-1)
    if index>=old then index=index+1 end
   end
   s.current=pool[index] s.last[pool_key]=s.current
  end
  local action=s.current local clip=pet.clips[action]
  -- Project-owned v1 packs keep their original idle/mixed-rest speed. Only
  -- the new reserved builtin follows the chosen rate during independent play.
  local idle_rate=pet.id=="@builtin/dsh" and c.props.fps or pet.clips.idle.fps
  local rate=math.min(group and c.props.fps or idle_rate,clip.fps)
  local duration=clip.frames/rate
  -- Both playback and rest use the freeze-aware monotonic animation clock.
  local interval=group and 0 or c.props.idle_interval
  if now+1e-9>=s.started+duration+interval and group~="success" and group~="error" then
   local old=1
   for i,a in ipairs(pool) do if a==action then old=i end end
   s.rng=(s.rng*16807)%2147483647
   local index=1
   if music then
    -- 从候选中移除刚播完的整段，再按 5/5/2/1/1 权重抽取，避免相邻重播。
    local weights={idle_hum=5,idle_sway=5,idle=2,idle_flute=1,idle_violin=1}
    local total=0
    for _,a in ipairs(pool) do if a~=action then total=total+weights[a] end end
    local pick=1+s.rng%total
    for i,a in ipairs(pool) do
     if a~=action then
      pick=pick-weights[a]
      if pick<=0 then index=i break end
     end
    end
   elseif #pool>1 then
    index=1+s.rng%(#pool-1)
    if index>=old then index=index+1 end
   end
   local boundary=s.started+duration+interval
   action=pool[index] clip=pet.clips[action] s.current=action s.last[pool_key]=action
   rate=math.min(group and c.props.fps or idle_rate,clip.fps)
   duration=clip.frames/rate
   -- Select at most once on a late tick; skip whole playback+rest cycles,
   -- leaving the next boundary in the future instead of queuing catch-up clips.
   s.started=now-((math.max(0,now-boundary))%(duration+interval))
  end
  local frame=math.floor(math.max(0,now-s.started)*rate+1e-9)%clip.frames
  -- Assets start at 000: hold frames-1 after playback, never wrap to 000.
  -- Keep the original modulo path exactly when the interval is zero.
  if interval>0 then frame=math.min(clip.frames-1,math.floor(math.max(0,now-s.started)*rate+1e-9)) end
  -- Agent/status activity remains separate from render demand. Holds sleep;
  -- animation_elapsed already excludes blackout time and resumes without backlog.
  s.animation_active=s.active or interval==0 or now+1e-9<s.started+duration
  local caption=group and (labels[state] or "休闲") or "休闲"
  local small=c.variant=="nano" or c.variant=="mini"
  local footer=c.props.show_status and (small and 14 or 20) or 0
  local area=math.max(1,h-footer) local scale=c.props.scale
  local n={{type="image",asset="pets/"..pet.id.."/"..action.."/"..string.format("%03d",frame)..".png",x=w*(1-scale)/2,y=area*(1-scale)/2,width=w*scale,height=area*scale,fit=c.props.fit}}
  if c.props.framing=="自动主体裁剪" then
   local crop=c.pet_crop[action]
   local fit=(c.props.fit=="cover" and math.max(w/crop[3],area/crop[4]) or math.min(w/crop[3],area/crop[4]))*scale
   -- Both fits share the source center/ground. Cover deliberately overflows;
   -- clip to the image area so enlarged artwork cannot paint over the footer.
   n[1].crop=crop n[1].width=crop[3]*fit n[1].height=crop[4]*fit
   n[1].x=(w-n[1].width)/2 n[1].y=area*(1+scale)/2-n[1].height
   if c.props.fit=="cover" then n[1].clip={0,0,w,area} end
  end
  if footer>0 then
   n[#n+1]={type="text",text=caption,x=2,y=math.max(0,h-footer),width=math.max(1,w-4),height=footer,font_size=small and 12 or 14,align="center",color=s.active and (state=="error" and (c.theme and c.theme.red or "#FF6B72") or ink) or muted}
  end
  return n
 end
}
