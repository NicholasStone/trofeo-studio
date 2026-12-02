local function text(nodes,x,y,w,size,value,color,align)
 nodes[#nodes+1]={type="text",x=x,y=y,width=math.max(1,w),font_size=math.max(8,size),text=value or "",color=color,align=align or "left"}
end
local function moving(nodes,c,x,y,w,size,value,color,align)
 text(nodes,x,y,w,size,value,color,align)
 local node=nodes[#nodes]
 if c.props.scroll_text then
  node.overflow="marquee"
  node.scroll_elapsed=math.max(0,c.time.elapsed-c.state.text_started)
  node.scroll_speed=c.props.scroll_speed
  node.scroll_pause=c.props.scroll_pause
 end
end
local function credits(nodes,c,x,y,w,size,artist,album)
 if c.props.show_album and album~="" then
  local column=(w-12)/2
  moving(nodes,c,x,y,column,size,artist,"#B4C5DA")
  moving(nodes,c,x+column+12,y,column,size,album,(c.theme and c.theme.muted or "#B8B8C2"),"right")
 else
  moving(nodes,c,x,y,w,size,artist,"#B4C5DA")
 end
end
local function status_icon(n,cx,cy,size,state,color)
 local half=size/2
 if state=="playing" then
  n[#n+1]={type="line",points={{cx-half*.7,cy-half},{cx+half*.7,cy},{cx-half*.7,cy+half},{cx-half*.7,cy-half}},color=color,thickness=math.max(2,size*.12)}
 elseif state=="paused" then
  for _,offset in ipairs({-.38,.38}) do n[#n+1]={type="rect",x=cx+size*offset-size*.12,y=cy-half,width=size*.24,height=size,radius=1,fill=color} end
 elseif state=="loading" then
  n[#n+1]={type="ring",x=cx-half,y=cy-half,width=size,height=size,color=color,track_color="#00000000",thickness=math.max(2,size*.12),fraction=.75}
 elseif state=="unavailable" or state=="filtered" then
  n[#n+1]={type="circle",x=cx-half,y=cy-half,width=size,height=size,fill="#00000000",stroke=color,stroke_width=math.max(2,size*.1)}
  n[#n+1]={type="line",points={{cx-half*.7,cy+half*.7},{cx+half*.7,cy-half*.7}},color=color,thickness=math.max(2,size*.1)}
 else
  n[#n+1]={type="rect",x=cx-half*.8,y=cy-half*.8,width=size*.8,height=size*.8,radius=1,fill=color}
 end
end
local function time(value)
 if not value then return "--:--" end
 local s=math.max(0,math.floor(value))
 if s>=3600 then return string.format("%d:%02d:%02d",math.floor(s/3600),math.floor(s/60)%60,s%60) end
 return string.format("%d:%02d",math.floor(s/60),s%60)
end
return {
 api_version=1,id="media.now_playing",name="正在播放",default_background="#121217",animated=true,
 properties={accent={type="color",default="#7AC6FF",label="强调色"},show_cover={type="boolean",default=true,label="显示封面"},show_progress={type="boolean",default=true,label="显示进度"},show_album={type="boolean",default=true,label="显示专辑"},scroll_text={type="boolean",default=true,label="长文本往返滚动"},scroll_speed={type="number",default=32,min=8,max=120,label="滚动速度（像素/秒）"},scroll_pause={type="number",default=2,min=0,max=10,label="两端停留（秒）"}},
 inputs={
  title={type="string",default_binding="media.title"},artist={type="string",default_binding="media.artist"},album={type="string",default_binding="media.album"},
  player={type="string",default_binding="media.player"},state={type="string",default_binding="media.state"},status={type="string",default_binding="media.status"},message={type="string",default_binding="media.message"},
  cover={type="image",default_binding="media.cover"},
  position={type="number",unit="seconds",default_binding="media.position"},duration={type="number",unit="seconds",default_binding="media.duration"},
 },
 render=function(c)
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local roles=c.theme and c.theme.roles
  local w,h=c.size.width,c.size.height local n={}
  local active=c.data.state=="playing" local paused=c.data.state=="paused"
  local color=active and c.props.accent or (paused and "#D9BA79" or muted)
  local title=c.data.title
  if not title or title=="" then title=c.data.state=="loading" and "正在读取播放信息" or (c.data.state=="unavailable" and "媒体读取暂不可用" or "暂无播放信息") end
  if w<48 or h<24 then return {{type="circle",x=2,y=2,width=math.max(4,math.min(w,h)-4),height=math.max(4,math.min(w,h)-4),fill=color}} end
  local artist=c.data.artist or "" local album=c.data.album or ""
  local source=c.data.player if not source or source=="" then source="系统播放中" end
  local key=title.."\0"..artist.."\0"..album.."\0"..source
  if c.state.text_key~=key then c.state.text_key=key c.state.text_started=c.time.elapsed end
  if c.variant=="nano" then
   status_icon(n,14,h/2,14,c.data.state,color)
   moving(n,c,28,math.max(3,(h-14)/2),w-32,14,title,"#E8E8EC")
   return n
  end
  if c.variant=="mini" then
   moving(n,c,10,7,w-20,18,title,"#E8E8EC")
   credits(n,c,10,30,w-20,12,artist~="" and artist or source,album)
   status_icon(n,w-20,h-17,16,c.data.state,color)
   return n
  end
  local large=c.variant=="large" local pad=large and 24 or 14
  local badge=large and 36 or 28 local badge_x=w-pad-badge local badge_y=pad-4
  n[#n+1]={type="rect",x=badge_x,y=badge_y,width=badge,height=badge,radius=roles and math.min(roles.radius,8) or 8,fill=roles and roles.surface or "#252B38"}
  status_icon(n,badge_x+badge/2,badge_y+badge/2,large and 24 or 18,c.data.state,color)
  local source_size=large and 16 or 14
  moving(n,c,pad,badge_y+(badge-source_size)/2,w-2*pad-badge-10,source_size,source,muted)
  local body_y=math.max(h*.24,badge_y+badge+6) local text_x=pad local text_w=w-2*pad
  if c.props.show_cover then
   local side=math.max(8,math.min(w*.28,h*.4,h-(large and 78 or 52)-body_y-8))
   n[#n+1]={type="rect",x=pad,y=body_y,width=side,height=side,fill=roles and roles.surface or "#252B38",stroke=roles and roles.border or nil,stroke_width=1}
   if c.data.cover and c.data.cover~="" then
    n[#n+1]={type="image",x=pad,y=body_y,width=side,height=side,data_uri=c.data.cover,fit="cover"}
   else
    n[#n+1]={type="circle",x=pad+side*.2,y=body_y+side*.2,width=side*.6,height=side*.6,fill="#64748B"}
    n[#n+1]={type="circle",x=pad+side*.43,y=body_y+side*.43,width=side*.14,height=side*.14,fill="#252B38"}
   end
   text_x=pad+side+(large and 16 or 12) text_w=math.max(1,w-pad-text_x)
  end
  moving(n,c,text_x,body_y,text_w,large and 32 or 23,title,"#E8E8EC")
  credits(n,c,text_x,h*(large and .48 or .51),text_w,large and 21 or 15,artist,album)
  local duration=c.data.duration local position=c.data.position
  if c.props.show_progress and duration and duration>0 then
   local y=h-(large and 78 or 52) local bar=w-2*pad
   n[#n+1]={type="rect",x=pad,y=y,width=bar,height=roles and 4 or 3,radius=2,fill=roles and roles.surface or "#2A303B"}
   n[#n+1]={type="rect",x=pad,y=y,width=bar*math.max(0,math.min(1,(position or 0)/duration)),height=roles and 4 or 3,radius=2,fill=color}
   if roles then n[#n+1]={type="circle",x=math.max(pad,math.min(pad+bar-6,pad+bar*math.max(0,math.min(1,(position or 0)/duration))-3)),y=y-1,width=6,height=6,fill=roles.secondary} end
   text(n,pad,y+10,bar*.5,large and 28 or 18,time(position),"#B4C5DA")
   text(n,w*.5,y+10,bar*.5,large and 28 or 18,time(duration),"#B4C5DA","right")
  elseif c.data.message and c.data.message~="" then
   text(n,pad,h-(large and 38 or 21),w-2*pad,large and 13 or 10,c.data.message,muted)
  end
  return n
 end,
}
