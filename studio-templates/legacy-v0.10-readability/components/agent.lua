local rank={waiting_approval=6,waiting_input=5,reviewing=4,error=3,running=3,thinking=3,completed=2,interrupted=2,idle=1}
local colors={waiting_approval="#F4BC58",waiting_input="#F4BC58",reviewing="#F4BC58",error="#FF6B72",running="#72D9A0",thinking="#72D9A0",completed="#7AC6FF",interrupted="#B8B8C2",idle="#B8B8C2",unknown="#B8B8C2",offline="#A8A8B4"}
return {
 api_version=1,id="agent.card",name="Agent 状态",default_background="#121217",
 properties={
  title={type="string",label="标题",default="AGENT"},
  provider={type="enum",label="监控 Agent",default="自动",options={"自动","Kimi","Codex","Claude Code","Cursor","DSH","按数据绑定"}},
  accent={type="color",label="强调色",default="#7AC6FF"},
  status_color={type="boolean",label="按状态变色",default=true},
  show_project={type="boolean",label="显示项目",default=true},
  show_activity={type="boolean",label="显示任务详情",default=true}
 },
 inputs={agents={default_binding="agents.snapshots",type="array"},status={default_binding="agents.kimi.status",type="string"},detail={default_binding="agents.kimi.detail",type="string"},stats={default_binding="agents.kimi.stats",type="string"}},
 render=function(c)
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local w,h=c.size.width,c.size.height local pad=math.min(18,h*.09)
  local selected=nil
  if c.props.provider~="按数据绑定" then
   for _,a in ipairs(c.data.agents or {}) do
    if c.props.provider=="自动" or c.props.provider==a.name then
     if not selected or (rank[a.state] or 0)>(rank[selected.state] or 0) or ((rank[a.state] or 0)==(rank[selected.state] or 0) and (a.updated_at or 0)>(selected.updated_at or 0)) then selected=a end
    end
   end
  end
  local a=selected or {status=c.data.status or "未发现会话",detail=c.data.detail or "",stats=c.data.stats or "",state="unknown",project="",activity="",tool="",source=""}
  local color=c.props.status_color and (colors[a.state] or c.props.accent) or c.props.accent
  if c.theme and (color=="#B8B8C2" or color=="#A8A8B4") then color=c.theme.muted end
  local function label(x,y,width,size,txt,ink,height,wrap)
   return {type="text",x=x,y=y,width=width,font_size=size,text=txt or "",color=ink,height=height,wrap=wrap or false}
  end
  if c.variant=="nano" then return {
   {type="circle",x=5,y=h/2-3,width=6,height=6,fill=color},
   label(16,h*.25,w-20,math.min(14,h*.44),a.status,color)
  } end
  local title=c.props.title
  if selected then title=(title=="AGENT" or title==a.name or string.upper(title)==string.upper(a.name)) and a.name or title.." · "..a.name end
  local small=c.variant=="mini"
  local expanded=c.variant=="large" or h>=200
  local n={label(pad,pad,w-2*pad,small and 11 or 13,title,muted),
   {type="circle",x=pad,y=h*.3+6,width=7,height=7,fill=color},
   label(pad+15,h*.3,w-2*pad-15,math.min(26,h*.21),a.status,color)}
  if small then
   n[#n+1]=label(pad,h*.66,w-2*pad,math.min(12,h*.15),a.tool~="" and a.tool or a.project,c.props.accent)
   return n
  end
  local y=h*.51
  if c.props.show_project then n[#n+1]=label(pad,y,w-2*pad,math.min(14,h*.1),a.project~="" and "项目 · "..a.project or a.source,muted) y=y+h*.13 end
  if c.props.show_activity then
   local detail=a.detail or ""
   if detail=="" then detail=a.activity or "" end
   local size=math.min(17,h*.11)
   local cutoff=utf8.offset(detail,math.floor((w-2*pad)/size)*(expanded and 1 or 2)+1)
   if cutoff then detail=string.sub(detail,1,cutoff-1).."…" end
   n[#n+1]=label(pad,y,w-2*pad,size,detail,c.props.accent,math.max(15,h*.22),true)
   if expanded and (a.activity or "")~="" and a.activity~=a.detail then
    local activity=a.activity local cut=utf8.offset(activity,math.floor((w-2*pad)/14)*2+1)
    if cut then activity=string.sub(activity,1,cut-1).."…" end
    n[#n+1]=label(pad,h*.75,w-2*pad,14,activity,"#CBD4E0",h*.11,true)
   end
  end
  if expanded then n[#n+1]=label(pad,h*.88,w-2*pad,math.min(13,h*.07),a.stats,muted) end
  return n
 end,
}
