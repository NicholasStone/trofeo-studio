local mode="progress"
return {
 api_version=1,id="external.progress",name="外部进度",default_background="#121217",
 properties={title={type="string",default="外部进度"},unit={type="string",default=""},accent={type="color",default="#7AC6FF"}},
 inputs={value={type="number"}},
 render=function(c)
  local w,h=c.size.width,c.size.height
  local foreground=c.theme and c.theme.foreground or "#E8E8EC"
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local accent=c.theme and c.theme.accent or c.props.accent
  local status=c.status.value
  local label=({ok="正常",stale="已过期",unavailable="不可用"})[status] or "等待绑定"
  local value=c.data.value
  local text="--"
  if status=="ok" and value~=nil then
   if mode=="text" then
    local endbyte=utf8.offset(value,257)
    text=endbyte and string.sub(value,1,endbyte-1).."…" or value
   elseif mode=="badge" then text=value and "开启" or "关闭"
   else
    local unit=c.props.unit
    if unit=="" then unit=(c.sources.value and c.sources.value.unit) or (mode=="progress" and "%" or "") end
    text=string.format("%.5g",value)..(unit~="" and " "..unit or "")
   end
  end
  if c.variant=="nano" then
   return {{type="text",x=6,y=4,width=w-12,height=h-8,text=status=="ok" and (label.." · "..text) or label,font_size=math.max(8,math.min(14,h-8)),color=status=="ok" and foreground or muted}}
  end
  local pad=c.variant=="mini" and 8 or 14
  local title_size=c.variant=="mini" and 12 or 16
  local main_size=c.variant=="large" and 30 or c.variant=="normal" and 24 or 18
  local nodes={
   {type="text",x=pad,y=pad,width=w-pad*2,height=title_size+3,text=c.props.title.." · "..label,font_size=title_size,color=muted},
   {type="text",x=pad,y=pad+title_size+6,width=w-pad*2,height=math.max(12,h-pad*2-title_size-8),text=text,font_size=main_size,color=status=="ok" and foreground or muted}}
  if mode=="progress" then
   local y=h-pad-5
   nodes[2].height=math.max(12,y-nodes[2].y-4)
   nodes[#nodes+1]={type="rect",x=pad,y=y,width=w-pad*2,height=5,radius=2,fill=c.theme and c.theme.track or "#3A3A46"}
   if status=="ok" and value then
    nodes[#nodes+1]={type="rect",x=pad,y=y,width=(w-pad*2)*math.max(0,math.min(100,value))/100,height=5,radius=2,fill=accent}
   end
  end
  return nodes
 end,
}
