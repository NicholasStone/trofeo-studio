local rank={waiting_approval=6,waiting_input=5,reviewing=4,error=3,running=3,thinking=3,completed=2,interrupted=2,idle=1}
local colors={waiting_approval={"#F4BC58","yellow"},waiting_input={"#F4BC58","yellow"},reviewing={"#F4BC58","yellow"},error={"#FF6B72","red"},running={"#72D9A0","green"},thinking={"#72D9A0","green"},completed={"#7AC6FF","accent"},interrupted={"#B8B8C2","muted"},idle={"#B8B8C2","muted"},unknown={"#B8B8C2","muted"},offline={"#A8A8B4","muted"}}
local logos={codex="codex",kimi="kimi",["claude code"]="claude",claude="claude",cursor="cursor"}
local function clip(value,limit)
 if utf8.len(value)<=limit then return value end
 return value:sub(1,utf8.offset(value,limit)-1).."…"
end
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
  local w,h=c.size.width,c.size.height
  local theme=c.theme local roles=theme and theme.roles
  local foreground=theme and theme.foreground or "#E8E8EC"
  local muted=theme and theme.muted or "#B8B8C2"
  local secondary=roles and roles.secondary or c.props.accent
  local surface=roles and roles.surface or "#1C202B"
  local border=roles and roles.border or "#303745"
  local radius=roles and roles.radius or 8
  local selected=nil
  if c.props.provider~="按数据绑定" then
   for _,a in ipairs(c.data.agents or {}) do
    if c.props.provider=="自动" or c.props.provider==a.name then
     if not selected or (rank[a.state] or 0)>(rank[selected.state] or 0) or ((rank[a.state] or 0)==(rank[selected.state] or 0) and (a.updated_at or 0)>(selected.updated_at or 0)) then selected=a end
    end
   end
  end
  local a=selected or {status=c.data.status or "未发现会话",detail=c.data.detail or "",stats=c.data.stats or "",state="unknown",project="",activity="",tool="",source=""}
  local status=a.status or "未发现会话"
  local hook_missing=a.hook_status=="not_installed"
  local spec=colors[a.state] or colors.unknown
  local color=c.props.status_color and ((theme and theme[spec[2]]) or spec[1]) or c.props.accent
  if w<48 or h<24 then return {{type="circle",x=2,y=2,width=math.max(2,math.min(w,h)-4),height=math.max(2,math.min(w,h)-4),fill=color}} end
  local tiny=c.variant=="nano" local small=c.variant=="mini" or h<100 local expanded=c.variant=="large" or h>=230
  local pad=tiny and 4 or math.max(6,math.min(16,h*.08,w*.06))
  local logo_size=tiny and 16 or (small and 22 or (expanded and 32 or 30))
  local logo_x=w-pad-logo_size
  local provider=selected and selected.name or c.props.provider
  if provider=="自动" or provider=="按数据绑定" then provider=c.props.title end
  local logo=logos[string.lower(provider)]
  if logo=="codex" and (not theme or theme.appearance=="dark") then logo="codex-dark" end
  if logo=="kimi" then logo=theme and theme.appearance=="light" and "kimi-light" or "kimi-dark" end
  local n={}
  local function label(x,y,width,size,txt,ink,height,wrap)
   n[#n+1]={type="text",x=x,y=y,width=math.max(1,width),font_size=size,text=txt or "",color=ink,height=height,wrap=wrap or false}
  end
  if logo then n[#n+1]={type="image",asset="builtin/agents/"..logo..".png",x=logo_x,y=pad,width=logo_size,height=logo_size,fit="contain"}
  else
   n[#n+1]={type="rect",x=logo_x,y=pad,width=logo_size,height=logo_size,radius=math.min(radius,6),fill=surface,stroke=border,stroke_width=1}
   label(logo_x,pad,logo_size,logo_size*.55,">_",secondary,logo_size)
   n[#n].align="center" n[#n].valign="middle"
  end
  if tiny then label(pad,(h-12)/2,logo_x-pad-6,12,hook_missing and "安装 Hook" or status,color) return n end
  local title=c.props.title
  if selected then title=(title=="AGENT" or string.upper(title)==string.upper(a.name)) and a.name or title.." · "..a.name end
  local header_w=logo_x-pad-10
  label(pad,pad,header_w,14,title,foreground)
  local state_size=small and 16 or (expanded and 24 or 22)
  local state_y=pad+20
  local state_w=math.min(header_w,utf8.len(status)*state_size+28)
  n[#n+1]={type="rect",x=pad,y=state_y-3,width=state_w,height=state_size+8,radius=math.min(radius,6),fill=string.sub(color,1,7).."18"}
  n[#n+1]={type="circle",x=pad+7,y=state_y+state_size*.34,width=6,height=6,fill=color}
  label(pad+20,state_y,state_w-24,state_size,status,color)
  local body_y=math.max(pad+logo_size+10,state_y+state_size+(small and 6 or 12))
  local project=(a.project or "")~="" and "项目 · "..a.project or (a.source or "")
  if c.props.show_project and project~="" then
   local project_x=pad+state_w+10 local project_w=logo_x-10-project_x
   if project_w>=90 and not small then label(project_x,state_y+5,project_w,13,project,muted)
   elseif not small and h>=190 then label(pad,body_y,w-2*pad,13,project,muted) body_y=body_y+23 end
  end
  local stats=hook_missing and "未安装 Hook · 请在 Studio 中安装" or (a.stats or "")
  local footer=not small and stats~=""
  local footer_y=h-pad-13
  local available=(footer and footer_y-13 or h-pad)-body_y
  if c.props.show_activity and available>=(small and 24 or 35) then
   local detail=(a.detail or ""):gsub("%s+"," ")
   if small and hook_missing then detail="未安装 Hook · 请在 Studio 中安装" end
   if detail=="" then detail=(a.activity or ""):gsub("%s+"," ") end
   if detail=="" then detail=small and c.props.show_project and project~="" and project or "等待任务信息" end
   local inset=small and 5 or (h<190 and 8 or 10) local size=small and 14 or (expanded and 17 or 15)
   local text_w=w-2*pad-2*inset
   local caption=not small and available>=80
   local caption_h=caption and 21 or 0
   local lines=math.max(1,math.min(expanded and 4 or 3,math.floor((available-2*inset-caption_h)/(size*1.25))))
   local columns=math.max(1,math.floor(text_w/size))
   detail=clip(detail,columns*lines)
   local used_lines=math.min(lines,math.max(1,math.ceil(utf8.len(detail)/columns)))
   local panel_h=math.min(available,2*inset+caption_h+used_lines*size*1.25)
   n[#n+1]={type="rect",x=pad,y=body_y,width=w-2*pad,height=panel_h,radius=radius,fill=surface,stroke=border,stroke_width=1}
   n[#n+1]={type="rect",x=pad,y=body_y+4,width=2,height=math.max(2,panel_h-8),fill=c.props.accent}
   if caption then label(pad+inset,body_y+inset,text_w,12,"当前任务",secondary) end
   label(pad+inset,body_y+inset+caption_h,text_w,size,detail,foreground,panel_h-2*inset-caption_h,true)
   local activity=(a.activity or ""):gsub("%s+"," ")
   local activity_y=body_y+panel_h+10
   if expanded and activity~="" and activity~=detail and activity_y+18<(footer and footer_y-10 or h-pad) then
    local activity_lines=math.min(2,math.floor(((footer and footer_y-10 or h-pad)-activity_y)/(14*1.25)))
    local max=math.max(1,math.floor((w-2*pad)/14))*activity_lines
    activity=clip(activity,max)
    label(pad,activity_y,w-2*pad,14,activity,muted,activity_lines*14*1.25,true)
   end
  end
  if footer then
   n[#n+1]={type="rect",x=pad,y=footer_y-9,width=w-2*pad,height=1,fill=border}
   label(pad,footer_y,w-2*pad,13,stats,muted)
  end
  return n
 end,
}
