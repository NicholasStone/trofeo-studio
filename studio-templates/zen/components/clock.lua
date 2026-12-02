return {
 api_version=1,id="clock.card",name="时钟与日期",default_background="#121217",
 properties={accent={type="color",default="#E8E8EC",label="文字颜色"},inline={type="boolean",default=false,label="时间与日期同行"}},
 inputs={time={default_binding="clock.time",type="string"},date={default_binding="clock.date",type="string"},seconds={default_binding="clock.seconds",type="string"}},
 render=function(c)
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local w,h=c.size.width,c.size.height local tiny=c.variant=="nano"
  if c.props.inline or w/h>=2.2 then
   local date=c.data.date or "等待时间"
   if tiny then local month,day=date:match("(%d+)月(%d+)日") if month then date=month.."/"..day end end
   local gap=math.min(16,w*.04) local left=(w-12-gap)*.52
   return {
    {type="text",x=6,y=0,width=left,height=h,align="left",valign="middle",text=c.data.time or "--:--",font_size=math.max(8,math.min(h*.65,w*.125,72)),color=c.props.accent},
    {type="text",x=6+left+gap,y=0,width=w-12-left-gap,height=h,align="right",valign="middle",text=date,font_size=math.max(8,math.min(h*.35,w*.05,24)),color=muted},
   }
  end
  local fs=math.min(w*.23,h*(tiny and .65 or .36),c.variant=="large" and 88 or 64)
  local n={{type="text",x=4,y=tiny and (h-fs)/2 or h*.24,width=w-8,align="center",text=c.data.time or "--:--",font_size=fs,color=c.props.accent}}
  if not tiny then n[#n+1]={type="text",x=6,y=h*.72,width=w-12,align="center",text=c.data.date or "等待时间",font_size=math.min(22,h*.16,w*.08),color=muted} end
  if c.variant=="large" then n[#n+1]={type="text",x=20,y=16,width=w-40,text="本地时间",font_size=20,color=muted} end
  return n
 end,
}
