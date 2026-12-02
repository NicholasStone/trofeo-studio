return {
 api_version=1,id="agent.card",name="Agent 状态",default_background="#121217",
 properties={title={type="string",default="AGENT"},accent={type="color",default="#7AC6FF"}},
 inputs={status={default_binding="agents.kimi.status",type="string"},detail={default_binding="agents.kimi.detail",type="string"},stats={default_binding="agents.kimi.stats",type="string"}},
 render=function(c)
  local w,h=c.size.width,c.size.height local pad=math.min(20,h*.1)
  if c.variant=="nano" then return {{type="text",x=6,y=6,width=w-12,text=c.data.status or "不可用",font_size=math.min(16,h-12),color=c.props.accent}} end
  local n={
   {type="text",x=pad,y=pad,width=w-2*pad,text=c.props.title,font_size=16,color="#8A8A96"},
   {type="circle",x=pad,y=h*.42+5,width=8,height=8,fill=c.props.accent},
   {type="text",x=pad+18,y=h*.42,width=w-2*pad-18,text=c.data.status or "不可用",font_size=math.min(28,h*.24),color="#E8E8EC"}}
  if c.variant=="normal" or c.variant=="large" then n[#n+1]={type="text",x=pad,y=h*.7,width=w-2*pad,text=c.data.detail or "",font_size=math.min(22,h*.13),color=c.props.accent} end
  if c.variant=="large" then n[#n+1]={type="text",x=pad,y=h*.85,width=w-2*pad,text=c.data.stats or "",font_size=18,color="#8A8A96"} end
  return n
 end,
}
