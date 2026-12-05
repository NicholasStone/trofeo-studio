-- Optional library only; copied project scripts keep their bytes and behavior.
return {
 api_version=1,id="usage.subscription",name="订阅用量",default_background="#121217",
 properties={
  enabled={type="boolean",default=true,label="启用采集"},
  source={type="enum",default="Codex 原生",options={"Codex 原生","OpenUsage","CodexBar"},label="数据源"},
  -- CodexBar-only extensions never widen OpenUsage's independent whitelist.
  provider={type="enum",default="codex",options={"codex","claude","cursor","amp","antigravity","copilot","devin","grok","muse","ollama","opencode","openrouter","zai","kimi","opencodego","deepseek"},label="额度提供方"},
  refresh_seconds={type="number",default=300,min=60,max=3600,label="刷新间隔（秒）"},
  accent={type="color",default="#7AC6FF",label="强调色"},
  display={type="enum",default="剩余",options={"剩余","已用"},label="显示比例"},
  show_reset={type="boolean",default=false,label="显示重置时间（normal起）"},
  show_updated={type="boolean",default=false,label="显示更新时间（large）"},
  show_pace={type="boolean",default=false,label="显示配速状态（normal起）"},
  show_source={type="boolean",default=false,label="显示来源短句（large）"},
  show_breakdown={type="boolean",default=false,label="显示充值／赠送余额（large）"},
  show_details={type="boolean",default=false,label="显示安全用量明细（large）"},
  -- 手填账户级充值计划；留空关闭，不从上游推测日期。
  next_recharge={type="text",default="",label="下次充值日期（YYYY-MM-DD，留空不显示）"},
  next_recharge_style={type="enum",default="日期",options={"日期","时间差"},label="下次充值显示形式"}
 },
 inputs={providers={type="array",default_binding="usage.providers"}},
 render=function(c)
  local w,h=c.size.width,c.size.height
  local nano=c.variant=="nano" local compact=nano or c.variant=="mini" local large=c.variant=="large"
  local pad=nano and 1 or compact and 6 or large and 16 or 12
  local width=math.max(1,w-pad*2)
  local fg=c.theme and c.theme.foreground or "#E8E8EC"
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local accent=c.props.accent
  local source=c.props.source=="CodexBar" and "codexbar" or c.props.source=="OpenUsage" and "openusage" or "codex_native"
  local kind=source~="codex_native" and c.props.provider or "codex"
  local names={codex="Codex",claude="Claude",cursor="Cursor",amp="Amp",antigravity="Antigravity",copilot="Copilot",devin="Devin",grok="Grok",muse="Muse",ollama="Ollama",opencode="OpenCode",openrouter="OpenRouter",zai="Z.ai",kimi="Kimi",opencodego="OpenCode Go",deepseek="DeepSeek"}
  local p
  for _,entry in ipairs(c.data.providers or {}) do if entry.source==source and entry.provider==kind then p=entry break end end
  local windows=p and p.windows or {} local balances=p and p.balances or {}
  local money=#balances>0 local stale=p and p.stale and c.props.enabled
  local list={} local accounts={} local account_count=0
  for i,v in ipairs(money and balances or windows) do
   list[#list+1]={v=v,index=i}
   local account=v.name:match("^账号(%d+)")
   if account and not accounts[account] then accounts[account]=true account_count=account_count+1 end
  end
  -- A stable most-constrained selection is readable at a glance; no carousel
  -- jumps. Copy the ordering rather than mutating the normalized snapshot.
  if not money then table.sort(list,function(a,b) if a.v.used_percent==b.v.used_percent then return a.index<b.index end return a.v.used_percent>b.v.used_percent end) end
  local nodes={}
  local function text(x,y,tw,th,value,size,color)
   nodes[#nodes+1]={type="text",x=x,y=y,width=tw,height=th,text=value,font_size=size,color=color or fg}
  end
  local function label(v)
   local minutes=v.duration_minutes
   local duration=money and "余额" or not minutes and (nano and "未知" or "周期未知") or minutes%1440==0 and string.format("%.0f天",minutes/1440) or minutes%60==0 and string.format("%.0f小时",minutes/60) or minutes.."分钟"
   local account=account_count>1 and v.name:match("^账号%d+") or nil
   if nano and account then account=account:match("%d+").."号" end
   return account and account..(nano and "·" or " · ")..duration or duration
  end
  local used=c.props.display=="已用"
  local function value(v) return money and v.amount_text or string.format("%.0f%%",used and v.used_percent or v.remaining_percent) end
  local empty=not c.props.enabled or #list==0
  local status=not c.props.enabled and "已关闭" or p and p.status=="waiting" and "待采集" or "待配置"
  if compact then
   -- Floors are 12/20px in nano and 14/28px in mini; drop metadata before
   -- reducing type. Explicit boxes ellipsize exceptional long monetary amounts.
   local v=list[1] and list[1].v
   local caption=empty and (names[kind] or "订阅") or label(v)
   if stale then caption=(nano and "过期·" or "STALE·")..caption end
   local reading=empty and status or value(v)
   if not empty and not money then reading=(nano and (used and "用" or "余") or c.props.display.." ")..reading end
   text(pad,pad,width,nano and 13 or 18,caption,nano and 12 or 14,stale and accent or muted)
   text(pad,nano and 16 or 30,width,nano and 22 or 36,reading,nano and 20 or 28,accent)
   return nodes
  end
  local title=names[kind] or "订阅"
  if empty then
   text(pad,pad,width,large and 26 or 22,title,large and 20 or 18)
   text(pad,large and 76 or 52,width,large and 54 or 40,status,large and 40 or 28,accent)
   return nodes
  end
  local top=large and 54 or 42
  local label_h=large and 22 or 20 local main_h=large and 54 or 40
  local detail_h=large and 22 or 20
  local reset=c.props.show_reset and not money local pace=c.props.show_pace and not money
  local breakdown=large and c.props.show_breakdown and money
  local footer={}
  if large and c.props.show_details then
   local labels={kimi_code_percent="代码",kimi_other_percent="其它功能",deepseek_requests="请求"}
   for _,metric in ipairs(p and p.metrics or {}) do
    if #footer<2 then
     local suffix=metric.kind=="deepseek_requests" and " 次" or "%"
     footer[#footer+1]=(account_count>1 and "账号"..metric.account.." · " or "")..labels[metric.kind].." "..string.format(metric.kind=="deepseek_requests" and "%.0f" or "%.1f",metric.value)..suffix
    end
   end
  end
  if large and c.props.show_updated then footer[#footer+1]="更新 "..p.updated_text end
  if large and c.props.show_source then footer[#footer+1]=source=="codexbar" and "CodexBar · CLI可刷新" or source=="openusage" and "OpenUsage · 缓存" or "Codex · 只读额度" end
  local footer_h=#footer*22
  local row_h=label_h+2+main_h+(reset and detail_h or 0)+(pace and detail_h or 0)+(breakdown and detail_h*2 or 0)
  local gap=large and 18 or 12 local cols=w>=300 and 2 or 1
  local rows=math.max(1,math.floor((h-pad-top-footer_h+gap)/(row_h+gap)))
  -- At most four cards. Extra options consume real height and reduce the card
  -- count; typography never shrinks to squeeze all eight source windows in.
  local count=math.min(#list,4,rows*cols)
  local cw=(width-gap*(cols-1))/cols
  local pitch=math.max(row_h+gap,(h-pad-top-footer_h+gap)/math.ceil(count/cols))
  text(pad,pad,width,large and 26 or 22,title..(stale and " · STALE" or "")..(#list>count and " · +"..(#list-count) or ""),large and 20 or 18,stale and accent or fg)
  for i=1,count do
   local v=list[i].v local x=pad+((i-1)%cols)*(cw+gap) local y=top+math.floor((i-1)/cols)*pitch
   text(x,y,cw,label_h,(money and "" or c.props.display.." · ")..label(v),large and 18 or 16,muted)
   text(x,y+label_h+2,cw,main_h,value(v),large and 44 or 32,accent)
   local dy=y+label_h+2+main_h
   if reset then text(x,dy,cw,detail_h,"重置 "..v.reset_text,large and 18 or 16,muted) dy=dy+detail_h end
   if pace then text(x,dy,cw,detail_h,v.pace and (v.pace.will_last_to_reset and "配速 · 可到重置" or "配速 · 可能提前耗尽") or "配速 · 暂无",large and 18 or 16,muted) dy=dy+detail_h end
   if breakdown then
    text(x,dy,cw,detail_h,"充值 "..(v.paid_text or "未知"),18,muted)
    text(x,dy+detail_h,cw,detail_h,"赠送 "..(v.granted_text or "未知"),18,muted)
   end
  end
  for i,line in ipairs(footer) do text(pad,h-pad-footer_h+(i-1)*22,width,22,line,16,muted) end
  return nodes
 end
}
