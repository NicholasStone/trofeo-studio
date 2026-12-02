return {
 api_version=1,id="agent.card",name="Agent 状态",
 properties={title={type="string",default="AGENT"},accent={type="color",default="#7AC6FF"}},
 inputs={status={type="string"},detail={type="string"},stats={type="string"}},
 render=function(c)
  return {
   {type="rect",x=0,y=0,width=c.size.width,height=c.size.height,radius=16,fill="#121217",stroke="#24242C"},
   {type="text",x=26,y=20,text=c.props.title,font_size=22,color="#6E6E78"},
   {type="circle",x=26,y=77,width=16,height=16,fill=c.props.accent},
   {type="text",x=56,y=70,width=c.size.width-82,text=c.data.status or "不可用",font_size=28,color="#E8E8EC"},
   {type="text",x=26,y=132,width=c.size.width-52,text=c.data.detail or "",font_size=22,color=c.props.accent},
   {type="text",x=26,y=196,width=c.size.width-52,text=c.data.stats or "",font_size=18,color="#6E6E78"},
  }
 end,
}
