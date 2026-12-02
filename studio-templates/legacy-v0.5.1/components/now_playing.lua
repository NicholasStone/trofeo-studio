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
  moving(nodes,c,x+column+12,y,column,size,album,"#8A8A96","right")
 else
  moving(nodes,c,x,y,w,size,artist,"#B4C5DA")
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
 properties={accent={type="color",default="#7AC6FF"},show_progress={type="boolean",default=true},show_album={type="boolean",default=true},scroll_text={type="boolean",default=true},scroll_speed={type="number",default=32,min=8,max=120},scroll_pause={type="number",default=2,min=0,max=10}},
 inputs={
  title={type="string",default_binding="media.title"},artist={type="string",default_binding="media.artist"},album={type="string",default_binding="media.album"},
  player={type="string",default_binding="media.player"},state={type="string",default_binding="media.state"},status={type="string",default_binding="media.status"},message={type="string",default_binding="media.message"},
  position={type="number",unit="seconds",default_binding="media.position"},duration={type="number",unit="seconds",default_binding="media.duration"},
 },
 render=function(c)
  local w,h=c.size.width,c.size.height local n={}
  local active=c.data.state=="playing" local paused=c.data.state=="paused"
  local color=active and c.props.accent or (paused and "#D9BA79" or "#8A8A96")
  local title=c.data.title
  if not title or title=="" then title=c.data.state=="loading" and "正在读取播放信息" or (c.data.state=="unavailable" and "媒体读取暂不可用" or "暂无播放信息") end
  if w<48 or h<24 then return {{type="circle",x=2,y=2,width=math.max(4,math.min(w,h)-4),height=math.max(4,math.min(w,h)-4),fill=color}} end
  local status=c.data.status or "未绑定"
  local artist=c.data.artist or "" local album=c.data.album or ""
  local source=c.data.player if not source or source=="" then source="系统播放中" end
  local key=title.."\0"..artist.."\0"..album.."\0"..source
  if c.state.text_key~=key then c.state.text_key=key c.state.text_started=c.time.elapsed end
  if c.variant=="nano" then
   n[#n+1]={type="circle",x=6,y=(h-8)/2,width=8,height=8,fill=color}
   moving(n,c,20,math.max(3,(h-14)/2),w-24,14,title,"#E8E8EC")
   return n
  end
  if c.variant=="mini" then
   moving(n,c,10,7,w-20,18,title,"#E8E8EC")
   credits(n,c,10,30,w-20,12,artist~="" and artist or source,album)
   text(n,10,h-23,w-20,11,status,color)
   return n
  end
  local large=c.variant=="large" local pad=large and 24 or 14
  moving(n,c,pad,pad,w-2*pad-78,large and 15 or 11,source,"#8A8A96")
  text(n,w-pad-78,pad,78,large and 15 or 11,status,color,"right")
  moving(n,c,pad,h*.27,w-2*pad,large and 32 or 23,title,"#E8E8EC")
  credits(n,c,pad,h*(large and .48 or .51),w-2*pad,large and 21 or 15,artist,album)
  local duration=c.data.duration local position=c.data.position
  if c.props.show_progress and duration and duration>0 then
   local y=h-(large and 78 or 52) local bar=w-2*pad
   n[#n+1]={type="rect",x=pad,y=y,width=bar,height=3,fill="#2A303B"}
   n[#n+1]={type="rect",x=pad,y=y,width=bar*math.max(0,math.min(1,(position or 0)/duration)),height=3,fill=color}
   text(n,pad,y+10,bar*.5,large and 28 or 18,time(position),"#B4C5DA")
   text(n,w*.5,y+10,bar*.5,large and 28 or 18,time(duration),"#B4C5DA","right")
  elseif c.data.message and c.data.message~="" then
   text(n,pad,h-(large and 38 or 21),w-2*pad,large and 13 or 10,c.data.message,"#8A8A96")
  end
  return n
 end,
}
