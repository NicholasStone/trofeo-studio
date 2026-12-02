return {
 api_version=1, id="cpu.card", name="CPU 仪表",
 properties={title={type="string",default="CPU"},accent={type="color",default="#7AC6FF"}},
 inputs={usage={type="number",unit="percent"},cores={type="array"}},
 render=function(ctx)
  local w,h=ctx.size.width,ctx.size.height
  local usage=ctx.data.usage
  local nodes={
   {type="rect",x=0,y=0,width=w,height=h,radius=16,fill="#121217",stroke="#24242C"},
   {type="text",x=26,y=20,text=ctx.props.title,font_size=22,color="#6E6E78"},
   {type="ring",x=38,y=98,width=148,height=148,fraction=(usage or 0)/100,thickness=9,color=ctx.props.accent},
   {type="text",x=38,y=150,width=148,align="center",text=usage and string.format("%.0f%%",usage) or "--",font_size=34,color="#E8E8EC"},
  }
  local cores=ctx.data.cores or {}
  for i,v in ipairs(cores) do
   if i<=20 then
    local y=90+(i-1)*math.min(22,(h-130)/math.max(#cores,1))
    nodes[#nodes+1]={type="rect",x=w*0.59,y=y,width=w*0.35,height=8,radius=4,fill="#222228"}
    nodes[#nodes+1]={type="rect",x=w*0.59,y=y,width=w*0.35*math.max(0,math.min(1,v/100)),height=8,radius=4,fill=ctx.props.accent}
   end
  end
  nodes[#nodes+1]={type="text",x=26,y=h-44,text=#cores>0 and tostring(#cores).." 核负载" or "等待采样",font_size=16,color="#6E6E78"}
  return nodes
 end,
}
