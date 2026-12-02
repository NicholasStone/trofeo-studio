return {
 api_version=1,id="memory.card",name="内存仪表",
 properties={accent={type="color",default="#7AC6FF"}},
 inputs={percent={type="number",unit="percent"},used={type="number",unit="GB"},total={type="number",unit="GB"}},
 render=function(c)
  local w,h=c.size.width,c.size.height local p=c.data.percent
  return {
   {type="rect",x=0,y=0,width=w,height=h,radius=16,fill="#121217",stroke="#24242C"},
   {type="text",x=26,y=20,text="内存",font_size=22,color="#6E6E78"},
   {type="ring",x=(w-148)/2,y=98,width=148,height=148,fraction=(p or 0)/100,thickness=9,color=c.props.accent},
   {type="text",x=0,y=150,width=w,align="center",text=p and string.format("%.0f%%",p) or "--",font_size=34,color="#E8E8EC"},
   {type="text",x=0,y=h-88,width=w,align="center",text=c.data.used and string.format("%.1f / %.0f GB",c.data.used,c.data.total or 0) or "--",font_size=18,color="#6E6E78"},
  }
 end,
}
