local function usage_color(c,value)
 if c.props.auto_color and value then
  if value>=90 then return "#F2767A" end
  if value>=70 then return "#E7B95C" end
 end
 return (c.theme and c.theme.roles and c.theme.roles.secondary) or c.props.accent
end
return {
 api_version=1,id="memory.card",name="内存仪表",default_background="#121217",
 properties={accent={type="color",default="#7AC6FF",label="默认颜色"},auto_color={type="boolean",default=true,label="按占用率变色"}},
 inputs={percent={default_binding="system.memory.percent",type="number",unit="percent"},used={default_binding="system.memory.used_gb",type="number",unit="GB"},total={default_binding="system.memory.total_gb",type="number",unit="GB"}},
 render=function(c)
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local roles=c.theme and c.theme.roles
  local foreground=c.theme and c.theme.foreground or c.props.accent
  local w,h=c.size.width,c.size.height local p=c.data.percent
  if p then p=math.max(0,math.min(100,p)) end
  local indicator=usage_color(c,p)
  local value=p and string.format("%.0f%%",p) or "--"
  local gb=c.data.used and string.format("%.1f / %.0f GB",c.data.used,c.data.total or 0) or "等待采样"
  if c.variant=="nano" then return {{type="text",x=6,y=6,width=w-12,text="RAM "..value,font_size=math.min(16,h-12),color=indicator}} end
  if c.variant=="mini" then return {
   {type="text",x=10,y=8,width=w-20,text="内存 "..value,font_size=20,color=indicator},
   {type="text",x=10,y=h-26,width=w-20,text=gb,font_size=14,color=muted}} end
  local d=math.min(w*.44,h-52) local y=(h-d)/2
  local n={}
  if roles then n[#n+1]={type="rect",x=w*.52,y=h*.22,width=w*.46-8,height=h*.48,radius=roles.radius,fill=roles.surface} end
  local body={
   {type="ring",x=16,y=y,width=d,height=d,fraction=(p or 0)/100,thickness=math.max(4,d*.055),color=indicator},
   {type="text",x=16,y=y,width=d,height=d,align="center",valign="middle",text=value,font_size=math.min(36,d*.27),color=(c.props.auto_color and p and p>=70) and indicator or foreground},
   {type="text",x=w*.54,y=h*.27,width=w*.42,text="内存",font_size=20,color=muted},
   {type="text",x=w*.54,y=h*.53,width=w*.42,text=gb,font_size=c.variant=="large" and 22 or 16,color=indicator}}
  for _,node in ipairs(body) do n[#n+1]=node end
  return n
 end,
}
