local function usage_color(c,value)
 if c.props.auto_color and value then
  if value>=90 then return "#F2767A" end
  if value>=70 then return "#E7B95C" end
 end
 return c.props.accent
end
return {
 api_version=1, id="cpu.card", name="CPU 仪表", default_background="#121217",
 properties={title={type="string",default="CPU",label="标题"},accent={type="color",default="#7AC6FF",label="默认颜色"},auto_color={type="boolean",default=true,label="按占用率变色"}},
 inputs={usage={default_binding="system.cpu.usage_percent",type="number",unit="percent"},cores={default_binding="system.cpu.cores",type="array"}},
 render=function(c)
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local roles=c.theme and c.theme.roles
  local foreground=c.theme and c.theme.foreground or c.props.accent
  local secondary=roles and roles.secondary or c.props.accent
  local w,h=c.size.width,c.size.height local u=c.data.usage
  if u then u=math.max(0,math.min(100,u)) end
  local indicator=usage_color(c,u)
  local value=u and string.format("%.0f%%",u) or "--"
  if c.variant=="nano" then return {{type="text",x=6,y=6,width=w-12,text=c.props.title.." "..value,font_size=math.min(16,h-12),color=indicator}} end
  local pad=math.min(20,w*.06,h*.1)
  local n={{type="text",x=pad,y=pad,width=w-2*pad,text=c.props.title,font_size=16,color=muted}}
  if c.variant=="mini" then
   n[#n+1]={type="text",x=pad,y=h*.38,width=w-2*pad,text=value,font_size=math.min(26,h*.35),color=indicator}
   n[#n+1]={type="rect",x=pad,y=h-10,width=(w-2*pad)*math.max(0,math.min(1,(u or 0)/100)),height=4,fill=indicator}
   return n
  end
  local d=math.min(w*.42,h-2*pad-32) local y=pad+30
  if roles then n[#n+1]={type="rect",x=w*.53,y=y-6,width=w*.43,height=d+12,radius=roles.radius,fill=roles.surface} end
  n[#n+1]={type="ring",x=pad,y=y,width=d,height=d,fraction=(u or 0)/100,thickness=math.max(4,d*.055),color=indicator}
  n[#n+1]={type="text",x=pad,y=y,width=d,height=d,align="center",valign="middle",text=value,font_size=math.min(38,d*.27),color=(c.props.auto_color and u and u>=70) and indicator or foreground}
  local cores=c.data.cores or {} local count=math.min(#cores,c.variant=="large" and 20 or 8)
  for i=1,count do
   local yy=y+(i-1)*(d/math.max(count,1))
   n[#n+1]={type="rect",x=w*.55,y=yy,width=w*.38,height=math.max(3,d/math.max(count,1)-5),fill="#24242C"}
   n[#n+1]={type="rect",x=w*.55,y=yy,width=w*.38*math.max(0,math.min(1,cores[i]/100)),height=math.max(3,d/math.max(count,1)-5),fill=(c.props.auto_color and cores[i]>=70) and usage_color(c,cores[i]) or (i%2==0 and secondary or c.props.accent)}
  end
  return n
 end,
}
