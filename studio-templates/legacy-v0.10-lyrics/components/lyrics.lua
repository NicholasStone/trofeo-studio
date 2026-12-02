local function label(nodes,c,x,y,w,h,size,value,color,scroll)
 local node={type="text",x=x,y=y,width=math.max(1,w),height=h,font_size=size,text=value,color=color,align="center",valign="middle"}
 if scroll then
  node.overflow="marquee"
  node.scroll_elapsed=math.max(0,c.state.scroll_elapsed or 0)
  node.scroll_speed=28
  node.scroll_pause=1.5
 end
 nodes[#nodes+1]=node
end
return {
 api_version=1,id="media.lyrics",name="歌词",default_background="#121217",animated=true,
 properties={
  accent={type="color",default="#7AC6FF",label="当前句颜色"},
  font_size={type="number",default=24,min=14,max=60,label="当前句字号"},
  context_lines={type="number",default=1,min=0,max=2,label="前后句数"},
  show_title={type="boolean",default=true,label="显示歌曲信息"},
  show_translation={type="boolean",default=true,label="显示同时间译文"},
  show_source={type="boolean",default=true,label="显示歌词来源/状态"},
  scroll_text={type="boolean",default=true,label="长句往返滚动"},
  offset={type="number",default=0,min=-10,max=10,label="歌词提前（秒）"},
 },
 inputs={
  lines={type="array",default_binding="media.lyrics"},
  lyrics_status={type="string",default_binding="media.lyrics_status"},
  message={type="string",default_binding="media.lyrics_message"},
  source={type="string",default_binding="media.lyrics_source"},
  title={type="string",default_binding="media.title"},artist={type="string",default_binding="media.artist"},
  state={type="string",default_binding="media.state"},position={type="number",unit="seconds",default_binding="media.position"},
 },
 render=function(c)
  local w,h=c.size.width,c.size.height local n={}
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local foreground=c.theme and c.theme.foreground or "#E8E8EC"
  local roles=c.theme and c.theme.roles
  if w<48 or h<24 then return {{type="rect",x=2,y=math.max(1,h/2-1),width=math.max(1,w-4),height=2,fill=c.props.accent}} end
  local compact=c.variant=="nano" or h<65
  local pad=compact and 5 or math.max(8,math.min(18,w*.04))
  local top=pad local bottom=h-pad
  local title=c.data.title or ""
  local artist=c.data.artist or ""
  if not compact and c.props.show_title and h>=110 then
   label(n,c,pad,top,w-2*pad,20,14,title~="" and (title..(artist~="" and " · "..artist or "")) or "歌词",muted)
   top=top+26
  end
  local status=c.data.lyrics_status or "stopped"
  local missing_position=status=="synced" and c.data.position==nil
  if missing_position then status="plain" end
  if not compact and c.props.show_source and h>=130 then
   local info=c.data.source or ""
   if status=="plain" then info=info..(missing_position and " · 等待播放进度" or " · 无时间轴") end
   if c.data.state=="paused" then info=info.." · 已暂停" end
   label(n,c,pad,bottom-18,w-2*pad,18,14,info,muted)
   bottom=bottom-23
  end
  local lines=c.data.lines or {}
  local synced=status=="synced" and c.data.position~=nil
  local index=0 local position=math.max(0,(c.data.position or 0)+c.props.offset)
  if synced then
   local low,high=1,#lines
   while low<=high do
    local mid=math.floor((low+high)/2)
    if (lines[mid].time or 0)<=position then index=mid low=mid+1 else high=mid-1 end
   end
  elseif status=="plain" and #lines>0 then index=1 end
  local text=index>0 and lines[index].text or (synced and #lines>0 and "♪ 前奏" or (c.data.message or "等待播放音乐"))
  if text=="" then text="♪ 间奏" end
  local original=text:match("^[^\n]*") or text
  local translation=not compact and c.props.show_translation and text:match("\n(.+)") or nil
  if translation then translation=translation:gsub("\n"," / ") end
  local key=title.."\0"..artist.."\0"..index.."\0"..status
  if c.state.key~=key or math.abs(position-(c.state.previous_position or position))>1.5 then c.state.key=key c.state.scroll_elapsed=0 end
  if c.data.state=="playing" then c.state.scroll_elapsed=(c.state.scroll_elapsed or 0)+c.time.dt end
  c.state.previous_position=position
  local available=math.max(14,bottom-top)
  local secondary_size=h>=260 and 18 or 14
  if translation and available<14*1.35+secondary_size*1.4 then translation=nil end
  local size=compact and math.min(16,c.props.font_size) or (c.props.font_size+(c.variant=="large" and 8 or 0))
  size=math.max(14,math.min(size,(available-(translation and secondary_size*1.4 or 0))/1.35))
  local current_h=math.min(available,size*1.35+(translation and secondary_size*1.4 or 0))
  local context=compact and 0 or math.min(math.floor(c.props.context_lines),math.floor((available-current_h)/(secondary_size*1.5*2)))
  local center=top+available/2
  local row_h=secondary_size*1.5
  if status=="plain" then context=0 center=top+current_h/2 end
  local y=center-current_h/2
  if synced and index>0 and not compact then
   n[#n+1]={type="rect",x=pad,y=y,width=w-2*pad,height=current_h,radius=roles and roles.radius or 8,fill=roles and roles.surface or "#1C202B",stroke=roles and roles.border or "#303745",stroke_width=1}
  end
  label(n,c,pad+6,y,w-2*pad-12,translation and size*1.35 or current_h,size,original,synced and index>0 and c.props.accent or foreground,c.props.scroll_text and index>0)
  if translation then label(n,c,pad+6,y+size*1.35,w-2*pad-12,secondary_size*1.4,secondary_size,translation,roles and roles.secondary or muted,c.props.scroll_text) end
  for distance=1,context do
   local previous=lines[index-distance]
   local following=lines[index+distance]
   if previous then label(n,c,pad,y-distance*row_h,w-2*pad,row_h,secondary_size,previous.text:match("^[^\n]*") or "",muted) end
   if following then label(n,c,pad,y+current_h+(distance-1)*row_h,w-2*pad,row_h,secondary_size,following.text:match("^[^\n]*") or "",muted) end
  end
  if status=="plain" and not compact then
   local remaining=math.min(#lines-1,math.floor((bottom-y-current_h)/row_h))
   for i=1,remaining do label(n,c,pad,y+current_h+(i-1)*row_h,w-2*pad,row_h,secondary_size,lines[i+1].text,foreground) end
  end
  return n
 end,
}
