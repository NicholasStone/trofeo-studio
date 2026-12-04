-- Optional library component: no instance or account service is activated by opening the editor.
return {
 api_version=1,id="usage.subscription",name="订阅用量",default_background="#121217",
 properties={
  enabled={type="boolean",default=true,label="启用采集"},
  source={type="enum",default="Codex 原生",options={"Codex 原生","OpenUsage","CodexBar"},label="数据源"},
  -- The final three IDs are CodexBar-only; the process boundary keeps OpenUsage's 13 IDs.
  provider={type="enum",default="codex",options={"codex","claude","cursor","amp","antigravity","copilot","devin","grok","muse","ollama","opencode","openrouter","zai","kimi","opencodego","deepseek"},label="额度提供方"},
  refresh_seconds={type="number",default=300,min=60,max=3600,label="刷新间隔（秒）"},
  accent={type="color",default="#7AC6FF",label="强调色"},
  display={type="enum",default="剩余",options={"剩余","已用"},label="显示比例"}
 },
 inputs={providers={type="array",default_binding="usage.providers"}},
 render=function(c)
  local w,h=c.size.width,c.size.height
  local pad=math.min(12,w*.06,h*.09)
  local width=math.max(1,w-pad*2)
  local fg=c.theme and c.theme.foreground or "#E8E8EC"
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local track=c.theme and c.theme.track or "#3A3A46"
  local accent=c.props.accent
  local source=c.props.source=="CodexBar" and "codexbar" or c.props.source=="OpenUsage" and "openusage" or "codex_native"
  local kind=source~="codex_native" and c.props.provider or "codex"
  local names={codex="Codex",claude="Claude",cursor="Cursor",amp="Amp",antigravity="Antigravity",copilot="Copilot",devin="Devin",grok="Grok",muse="Muse",ollama="Ollama",opencode="OpenCode",openrouter="OpenRouter",zai="Z.ai",kimi="Kimi",opencodego="OpenCode Go",deepseek="DeepSeek"}
  local p
  for _,entry in ipairs(c.data.providers or {}) do
   if entry.source==source and entry.provider==kind then p=entry break end
  end
  local name=names[kind] or "订阅"
  local windows=p and p.windows or {}
  local balances=p and p.balances or {}
  local stale=p and p.stale
  local status=not c.props.enabled and "采集已关闭" or stale and "STALE · 已过期" or (#windows==0 and #balances==0) and "待配置" or ""
  local message=not c.props.enabled and "启用后由已应用场景采集" or p and p.message or "应用此场景后查询；草稿不采集"
  local nodes={}
  -- Every text node has explicit width/height and one line; the renderer ellipsizes.
  -- Dense variants select the most used window, independent of primary/secondary slots.
  local main=windows[1]
  for _,v in ipairs(windows) do if not main or v.used_percent>main.used_percent then main=v end end
  local used=c.props.display=="已用"
  local value=main and string.format("%.0f%%",used and main.used_percent or main.remaining_percent) or "--"
  if c.variant=="nano" then
   nodes[1]={type="text",x=pad,y=pad,width=width,height=h*.36,text=name..(#balances>0 and " · 余额" or "")..(stale and " · STALE" or ""),font_size=math.max(8,math.min(12,h*.28)),color=stale and accent or muted}
   nodes[2]={type="text",x=pad,y=h*.48,width=width,height=h*.4,text=not c.props.enabled and "已关闭" or balances[1] and (balances[1].amount_text..(#balances>1 and " +"..(#balances-1) or "")) or main and (c.props.display.." "..value) or status,font_size=math.max(8,math.min(14,h*.33)),color=fg}
   return nodes
  end
  local title=#balances>0 and name.." · 余额" or c.variant=="mini" and name or name.." · "..(p and p.plan or "未知套餐")
  nodes[1]={type="text",x=pad,y=pad,width=width,height=18,text=title..(status~="" and " · "..status or ""),font_size=c.variant=="mini" and 12 or 16,color=fg}
  -- Money is not a percentage: no remaining/used toggle, synthetic 100% or bar.
  -- Separate anonymous account amounts; never sum balances across accounts.
  if #balances>0 and c.props.enabled then
   if c.variant=="mini" then
    nodes[2]={type="text",x=pad,y=h*.4,width=width,height=h*.35,text=balances[1].amount_text..(#balances>1 and " +"..(#balances-1).."账号" or ""),font_size=20,color=accent}
   else
    local limit=c.variant=="large" and 4 or 2
    local count=math.min(#balances,limit)
    local row=(h-pad*2-58)/count
    for i=1,count do
     nodes[#nodes+1]={type="text",x=pad,y=pad+28+(i-1)*row,width=width*.5,height=18,text=balances[i].name,font_size=12,color=muted}
     nodes[#nodes+1]={type="text",x=pad+width*.5,y=pad+28+(i-1)*row,width=width*.5,height=20,text=balances[i].amount_text,align="right",font_size=18,color=accent}
    end
    nodes[#nodes+1]={type="text",x=pad,y=h-pad-24,width=width,height=13,text=(stale and "STALE · " or "更新 ")..p.updated_text..(#balances>count and " · +"..(#balances-count).."账号" or ""),font_size=11,color=stale and accent or muted}
    nodes[#nodes+1]={type="text",x=pad,y=h-pad-11,width=width,height=12,text=message,font_size=10,color=muted}
   end
   return nodes
  end
  if #windows==0 or not c.props.enabled then
   nodes[2]={type="text",x=pad,y=math.min(h*.44,pad+28),width=width,height=math.max(12,h*.24),text=status,font_size=c.variant=="mini" and 14 or 20,color=accent}
   if c.variant~="mini" then nodes[3]={type="text",x=pad,y=h*.7,width=width,height=math.max(12,h*.2-pad),text=message,font_size=12,color=muted} end
   return nodes
  end
  if c.variant=="mini" then
   nodes[2]={type="text",x=pad,y=h*.36,width=width,height=h*.35,text=c.props.display.." "..value..(stale and " · STALE" or ""),font_size=20,color=accent}
   nodes[3]={type="rect",x=pad,y=h-pad-4,width=width,height=4,radius=2,fill=track}
   nodes[4]={type="rect",x=pad,y=h-pad-4,width=width*(used and main.used_percent or main.remaining_percent)/100,height=4,radius=2,fill=accent}
   return nodes
  end
  -- Normal shows two windows; large fits all eight bounded windows, and reports overflow.
  local limit=c.variant=="large" and 8 or 2
  local available=h-pad*2-58
  local count=math.min(#windows,limit,math.max(1,math.floor(available/26)))
  local row=available/count
  local y=pad+26
  for i=1,count do
   local v=windows[i]
   local percent=used and v.used_percent or v.remaining_percent
   nodes[#nodes+1]={type="text",x=pad,y=y,width=width*.65,height=16,text=v.name,font_size=12,color=muted}
   nodes[#nodes+1]={type="text",x=pad+width*.65,y=y,width=width*.35,height=16,text=c.props.display..string.format(" %.0f%%",percent),align="right",font_size=13,color=accent}
   local show_reset=row>=26
   if show_reset then nodes[#nodes+1]={type="text",x=pad,y=y+14,width=width,height=14,text="重置 "..v.reset_text,font_size=10,color=muted} end
   local by=y+(show_reset and 26 or 18)
   nodes[#nodes+1]={type="rect",x=pad,y=by,width=width,height=3,radius=1,fill=track}
   nodes[#nodes+1]={type="rect",x=pad,y=by,width=width*percent/100,height=3,radius=1,fill=accent}
   y=y+row
  end
  local more=#windows>count and " · +"..(#windows-count).."窗口" or ""
  nodes[#nodes+1]={type="text",x=pad,y=h-pad-24,width=width,height=13,text=(stale and "STALE · " or "更新 ")..(p.updated_text or "未知")..more,font_size=11,color=stale and accent or muted}
  nodes[#nodes+1]={type="text",x=pad,y=h-pad-11,width=width,height=12,text=message,font_size=10,color=muted}
  return nodes
 end,
}
