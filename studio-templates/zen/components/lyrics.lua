local function label(nodes,c,x,y,w,h,size,value,color,alpha,scroll)
 local opacity=tonumber(color:sub(8,9),16) or 255
 local node={type="text",x=x,y=y,width=math.max(1,w),height=h,font_size=size,text=value,color=color:sub(1,7)..string.format("%02X",math.floor(opacity*alpha)),align="center",valign="middle"}
 if scroll then
  node.overflow="marquee"
  node.scroll_elapsed=math.max(0,c.state.scroll_elapsed or 0)
  node.scroll_speed=28
  node.scroll_pause=1.5
 end
 nodes[#nodes+1]=node
end
return {
 api_version=1,id="media.lyrics",name="歌词",default_background="#12121788",animated=true,
 properties={
  accent={type="color",default="#7AC6FF",label="当前句颜色"},
  font_size={type="number",default=24,min=14,max=60,label="当前句字号"},
  translation_size={type="number",default=16,min=12,max=32,label="译文字号"},
  show_translation={type="boolean",default=true,label="显示译文"},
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
  if w<48 or h<24 then return {{type="rect",x=2,y=math.max(1,h/2-1),width=math.max(1,w-4),height=2,fill=c.props.accent}} end
  local pad=h<65 and 3 or 6
  local available=h-2*pad
  local status=c.data.lyrics_status or "stopped"
  if status=="synced" and c.data.position==nil then status="plain" end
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
  local translated=false
  if c.props.show_translation then
   for _,line in ipairs(lines) do if line.text:find("\n",1,true) then translated=true break end end
  end
  local row_count=math.max(1,math.min(9,math.floor(available/(14*1.15+(translated and 12*1.15 or 0)+4))))
  if row_count%2==0 then row_count=row_count-1 end
  local radius=math.floor(row_count/2)
  local row_h=available/row_count
  local size=math.max(14,math.min(c.props.font_size+(c.variant=="large" and 8 or 0),(row_h-4)/(1.15+(translated and .7*1.15 or 0))))
  local subtitle=math.max(12,math.min(c.props.translation_size,size*.7))
  if size*1.15+subtitle*1.15>row_h then translated=false size=math.max(14,math.min(size,row_h/1.15)) end
  local key=(c.data.title or "").."\0"..(c.data.artist or "").."\0"..(c.data.source or "").."\0"..#lines.."\0"..status
  local seek=math.abs(position-(c.state.previous_position or position))>1.5
  local changed=c.state.index~=index
  if c.state.key~=key or seek or not synced or (changed and (index~=(c.state.index or index)+1 or c.data.state~="playing")) then
   c.state.from=index c.state.progress=1 c.state.scroll_elapsed=0
  elseif changed then
   c.state.from=c.state.display or c.state.index c.state.progress=0 c.state.scroll_elapsed=0
  end
  if c.data.state=="playing" then
   c.state.progress=math.min(1,(c.state.progress or 1)+math.max(0,c.time.dt)/.5)
   c.state.scroll_elapsed=(c.state.scroll_elapsed or 0)+c.time.dt
  end
  local progress=c.state.progress or 1
  local eased=progress*progress*(3-2*progress)
  local display=(c.state.from or index)+(index-(c.state.from or index))*eased
  c.state.key=key c.state.index=index c.state.display=display c.state.previous_position=position
  if index==0 then
   local text=synced and #lines>0 and "♪ 前奏" or (c.data.message or "等待播放音乐")
   label(n,c,pad,h/2-size*.575,w-2*pad,size*1.15,size,text,foreground,1,false)
   if not synced then return n end
  end
  if status=="plain" then display=radius+1 end
  local first,last=math.max(1,math.floor(display)-radius),math.min(#lines,math.ceil(display)+radius)
  for i=first,last do
   local relative=i-display
   local alpha=math.max(0,math.min(1,radius+.5-math.abs(relative)))
   if row_count==1 then alpha=i==index and 1 or 0 end
   if alpha>0 then
    local text=lines[i].text
    if text=="" then text="♪ 间奏" end
    local original=text:match("^[^\n]*") or text
    local translation=translated and text:match("\n(.+)") or nil
    if translation then translation=translation:gsub("\n"," / ") end
    local current=i==index and status~="plain"
    local font=current and size or math.max(14,size*.82)
    local small=math.max(12,math.min(subtitle,font*.7))
    local main_h=font*1.15 local sub_h=translation and small*1.15 or 0
    local y=h/2+relative*row_h-(main_h+sub_h)/2
    local color=current and c.props.accent or (status=="plain" and foreground or muted)
    label(n,c,pad,y,w-2*pad,main_h,font,original,color,alpha,c.props.scroll_text and current)
    if translation then label(n,c,pad,y+main_h,w-2*pad,sub_h,small,translation,muted,alpha,c.props.scroll_text and current) end
   end
  end
  return n
 end,
}
