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
  show_reset={type="boolean",default=true,label="右侧显示重置时间（normal起）"},
  show_updated={type="boolean",default=false,label="显示更新时间（large）"},
  show_pace={type="boolean",default=false,label="显示配速状态（normal起）"},
  show_source={type="boolean",default=false,label="显示来源短句（large）"},
  show_breakdown={type="boolean",default=false,label="显示充值／赠送余额（large）"},
  show_details={type="boolean",default=false,label="显示安全用量明细（large）"},
  -- 手填账户级充值计划；留空关闭，不从上游推测日期。
  next_recharge={type="text",default="",label="下次充值日期（YYYY-MM-DD，留空不显示）"},
  next_recharge_style={type="enum",default="日期",options={"日期","时间差"},label="下次充值显示形式"}
 },
 inputs={providers={type="array",default_binding="usage.providers"},now={type="number",default_binding="studio.now"}},
 render=function(c)
  local w,h=c.size.width,c.size.height
  local nano=c.variant=="nano" local compact=nano or c.variant=="mini" local large=c.variant=="large"
  local recharge
  local raw=c.props.next_recharge
  if not compact and raw and raw~="" then
   local y,m,d=raw:match("^(%d%d%d%d)%-(%d%d)%-(%d%d)$")
   local date=raw
   if y then
    y,m,d=tonumber(y),tonumber(m),tonumber(d)
    -- Hinnant civil_days: UTC civil date -> days since 1970-01-01; no os library.
    local function civil_days(year,month,day)
     year=year-(month<=2 and 1 or 0)
     local era=math.floor(year/400) local yoe=year-era*400
     local doy=math.floor((153*(month+(month>2 and -3 or 9))+2)/5)+day-1
     local doe=yoe*365+math.floor(yoe/4)-math.floor(yoe/100)+doy
     return era*146097+doe-719468
    end
    local today=c.data.now and math.floor(c.data.now/86400)
    if today and today>=civil_days(y,1,1) and today<civil_days(y+1,1,1) then date=raw:sub(6) end
    if today and c.props.next_recharge_style=="时间差" then
     local days=civil_days(y,m,d)-today
     date=days<0 and "已到期" or days==0 and "今天" or days==1 and "明天" or string.format("%.0f天后",days)
    end
   end
   recharge="下次充值 · "..date
  end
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
  -- 保留旧 nano/余额的顺序；环布局另按实际时长选窗口，不改规范化快照。
  if not money then table.sort(list,function(a,b) if a.v.used_percent==b.v.used_percent then return a.index<b.index end return a.v.used_percent>b.v.used_percent end) end
  local ring_layout=not nano and not money and c.props.enabled and #list>0
  local nodes={}
  local function text(x,y,tw,th,value,size,color)
   nodes[#nodes+1]={type="text",x=x,y=y,width=tw,height=th,text=value,font_size=size,color=color or fg,valign=ring_layout and "middle" or nil}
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
  if compact and not ring_layout then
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
  if large and recharge and not money then footer[#footer+1]=recharge end
  local footer_h=#footer*22
  -- nano 的 80×40 可读性与余额的金额语义沿用旧文本；只有百分比路径画环。
  if not money then
   local outer,inner
   for i,v in ipairs(windows) do
    if v.duration_minutes and (not outer or v.duration_minutes>windows[outer].duration_minutes) then outer=i end
   end
   if outer then
    -- 等长按原序稳定选取，排除外环本身；一个已知窗口只显示一个主读数。
    for i,v in ipairs(windows) do
     if i~=outer and v.duration_minutes and (not inner or v.duration_minutes<windows[inner].duration_minutes) then inner=i end
    end
   else outer=list[1].index end
   local a=windows[outer] local b=inner and windows[inner]
   local square=not large and w>=300 and h>=300
   local big=large or square
   local content_top=compact and pad or big and 54 or reset and 34 or 38
   local content_h=h-pad-footer_h-content_top
   local cap=compact and 60 or square and 128 or large and 112 or 84
   local side=math.min(content_h,cap)
   local thick=math.max(6,math.min(12,math.floor(side*0.11+0.5)))
   local gap=math.max(3,math.floor(side*0.055+0.5))
   local inset=thick+gap local inside=side-2*inset
   local ry=content_top+(content_h-side)/2
   nodes[#nodes+1]={type="ring",x=pad,y=ry,width=side,height=side,thickness=thick,fraction=(used and a.used_percent or a.remaining_percent)/100,color=accent}
   if b then nodes[#nodes+1]={type="ring",x=pad+inset,y=ry+inset,width=inside,height=inside,thickness=math.max(5,math.min(10,math.floor(inside*0.13+0.5))),fraction=(used and b.used_percent or b.remaining_percent)/100,color=fg} end
   local tx=pad+side+12 local tw=w-pad-tx
   if compact then
    local v=b or a
    -- 窄档 caption 分两行，让常见时长与 STALE 前缀都可读，不缩小主读数。
    local caption=(stale and "STALE·" or c.props.display).."\n"..label(v)
    text(tx,pad,tw,34,caption,14,stale and accent or muted)
    text(tx,42,tw,32,value(v),28,accent)
    return nodes
   end
   if reset then
    -- 右侧逐项对应额度与绝对重置时间；窄列分两行，不挤小字号。
    local ordered={}
    for i,v in ipairs(windows) do
     ordered[#ordered+1]={v=v,index=i,color=i==outer and accent or i==inner and fg or muted}
    end
    -- 按窗口时长从短到长列出；未知放最后，等长保持数据原序与圆环配色。
    table.sort(ordered,function(a,b)
     local left=a.v.duration_minutes or math.huge local right=b.v.duration_minutes or math.huge
     if left==right then return a.index<b.index end
     return left<right
    end)
    local narrow=tw<180
    local line_h=big and 24 or 19
    local row_h=line_h*(narrow and 2 or 1)
    local heading_h=big and 22 or 20
    local pace_h=pace and b and 20 or 0
    local count=math.min(#ordered,math.max(1,math.floor((content_h-heading_h-pace_h)/row_h)))
    text(pad,pad,width,large and 26 or 22,title..(stale and " · STALE" or "")..(#list>count and " · +"..(#list-count) or ""),large and 20 or 18,stale and accent or fg)
    local y=content_top+(content_h-heading_h-count*row_h-pace_h)/2
    text(tx,y,tw,heading_h,"重置时间",big and 18 or 16,muted)
    y=y+heading_h
    for i=1,count do
     local entry=ordered[i] local v=entry.v
     local caption=label(v):gsub("^账号(%d+) · ","%1号·")
     local bucket=source=="codex_native" and v.name:match("^(.-) · ")
     if bucket then caption=bucket.." · "..caption end
     if narrow then
      text(tx,y,tw,line_h,caption,16,entry.color)
      text(tx,y+line_h,tw,line_h,v.reset_text or "时间未知",16,muted)
     else
      -- 固定留出日期列；额度名过长也不能把真正的重置时间挤掉。
      local time_w=large and 120 or 96
      if tw-time_w-6<120 then caption=caption:gsub("^额度桶(%d+) · ","桶%1·"):gsub(" · ","·") end
      text(tx,y,tw-time_w-6,line_h,caption,large and 18 or 16,entry.color)
      text(w-pad-time_w,y,time_w,line_h,v.reset_text or "时间未知",large and 18 or 16,entry.color)
     end
     y=y+row_h
     if v==b and pace then
      text(tx,y,tw,20,v.pace and (v.pace.will_last_to_reset and "配速 · 可到重置" or "配速 · 可能提前耗尽") or "配速 · 暂无",16,muted)
      y=y+20
     end
    end
    for i,line in ipairs(footer) do text(pad,h-pad-footer_h+(i-1)*22,width,22,line,16,muted) end
    return nodes
   end
   local primary_h=big and 54 or 36 local secondary_h=big and 34 or 26
   local info_h=big and 22 or 16
   local primary_size=big and 44 or 32 local secondary_size=big and 28 or 22
   local heading_h=square and 22 or 0
   local main_total=heading_h+primary_h+(b and (heading_h+secondary_h+(pace and info_h or 0)) or 0)
   local middle={}
   for _,entry in ipairs(list) do if entry.index~=outer and entry.index~=inner then middle[#middle+1]=entry.v end end
   local extra_h=big and 22 or 20
   local count=math.min(#middle,big and 3 or 2,math.max(0,math.floor((content_h-main_total)/extra_h)))
   local shown=1+(b and 1 or 0)+count
   text(pad,pad,width,large and 26 or 22,title..(stale and " · STALE" or "")..(#list>shown and " · +"..(#list-shown) or ""),large and 20 or 18,stale and accent or fg)
   local y=content_top+(content_h-main_total-count*extra_h)/2
   for i,v in ipairs(b and {a,b} or {a}) do
    local row_h=i==1 and primary_h or secondary_h
    local size=i==1 and primary_size or secondary_size
    local color=i==1 and accent or fg
    local caption=c.props.display.." · "..label(v)
    if square then
     text(tx,y,tw,heading_h,caption,18,muted)
     y=y+heading_h
     text(tx,y,tw,row_h,value(v),size,color)
    else
     local number_w=large and 124 or 88
     text(tx,y,number_w,row_h,value(v),size,color)
     text(tx+number_w+6,y+row_h-info_h-2,tw-number_w-6,info_h,caption,big and 18 or 16,muted)
    end
    y=y+row_h
    if i==2 and pace then text(tx,y,tw,info_h,v.pace and (v.pace.will_last_to_reset and "配速 · 可到重置" or "配速 · 可能提前耗尽") or "配速 · 暂无",big and 18 or 16,muted) y=y+info_h end
   end
   for i=1,count do
    text(tx,y,tw,extra_h,label(middle[i]).." · "..c.props.display.." "..value(middle[i]),large and 18 or 16,muted)
    y=y+extra_h
   end
   for i,line in ipairs(footer) do text(pad,h-pad-footer_h+(i-1)*22,width,22,line,16,muted) end
   return nodes
  end
  local row_h=label_h+2+main_h+(reset and detail_h or 0)+(pace and detail_h or 0)+(recharge and detail_h or 0)+(breakdown and detail_h*2 or 0)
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
   if reset then text(x,dy,cw,detail_h,"重置 "..(v.reset_text or "时间未知"),large and 18 or 16,muted) dy=dy+detail_h end
   if pace then text(x,dy,cw,detail_h,v.pace and (v.pace.will_last_to_reset and "配速 · 可到重置" or "配速 · 可能提前耗尽") or "配速 · 暂无",large and 18 or 16,muted) dy=dy+detail_h end
   -- Recharge is account-level: reserve the same row budget, draw it only once.
   if i==1 and recharge then text(x,dy,cw,detail_h,recharge,large and 18 or 16,muted) dy=dy+detail_h end
   if breakdown then
    text(x,dy,cw,detail_h,"充值 "..(v.paid_text or "未知"),18,muted)
    text(x,dy+detail_h,cw,detail_h,"赠送 "..(v.granted_text or "未知"),18,muted)
   end
  end
  for i,line in ipairs(footer) do text(pad,h-pad-footer_h+(i-1)*22,width,22,line,16,muted) end
  return nodes
 end
}
