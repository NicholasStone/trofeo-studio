return {
 api_version=1,id="clock.card",name="时钟与日期",default_background="#121217",
 properties={accent={type="color",default="#E8E8EC"}},
 inputs={time={default_binding="clock.time",type="string"},date={default_binding="clock.date",type="string"},seconds={default_binding="clock.seconds",type="string"}},
 render=function(c)
  local w,h=c.size.width,c.size.height local tiny=c.variant=="nano"
  local fs=math.min(w*.23,h*(tiny and .65 or .36),c.variant=="large" and 88 or 64)
  local n={{type="text",x=4,y=tiny and (h-fs)/2 or h*.24,width=w-8,align="center",text=c.data.time or "--:--",font_size=fs,color=c.props.accent}}
  if not tiny then n[#n+1]={type="text",x=6,y=h*.72,width=w-12,align="center",text=c.data.date or "等待时间",font_size=math.min(22,h*.16,w*.08),color="#8A8A96"} end
  if c.variant=="large" then n[#n+1]={type="text",x=20,y=16,width=w-40,text="本地时间",font_size=20,color="#8A8A96"} end
  return n
 end,
}
