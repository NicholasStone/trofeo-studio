local function text(n,x,y,w,size,value,color,align,height)
 n[#n+1]={type="text",x=x,y=y,width=math.max(1,w),height=height,font_size=math.max(14,size),text=value,color=color or "#E8E8EC",align=align or "left",valign=height and "middle" or nil}
end
local function number(v,fmt,unit) return type(v)=="number" and string.format(fmt,v)..(unit or "") or "--" end
-- All documented Open-Meteo WMO codes; unknown values use a neutral cloud.
local function icon(n,x,y,s,code,day,theme,backdrop)
 local cloud=theme and theme.foreground or "#DCE6F2"
 local sun_color=theme and theme.yellow or "#FFD56A"
 local rain=theme and theme.accent or "#7AC6FF"
 local snow=theme and theme.roles and theme.roles.secondary or "#B9E8FF"
 local moon=theme and theme.foreground or "#C7D8EE"
 local function shape(t,a,b,w,h,color) n[#n+1]={type=t,x=x+a*s,y=y+b*s,width=w*s,height=h*s,fill=color,radius=s*.09} end
 local function line(points,color,width)
  local p={} for _,v in ipairs(points) do p[#p+1]={x+v[1]*s,y+v[2]*s} end
  n[#n+1]={type="line",points=p,color=color,thickness=math.max(1,s*(width or .04))}
 end
 local sun=code==0 or code==1 or code==2
 if sun then
  if day==false then
   -- 月牙只在显式底板上同色挖空，旧透明图标调用保留圆月。
   if backdrop then shape("circle",.13,.11,.64,.64,moon) shape("circle",.34,.06,.56,.56,backdrop)
   else shape("circle",.22,.12,.43,.43,moon) end
  else
   shape("circle",.22,.12,.43,.43,sun_color)
   for i=0,7 do local a=i*math.pi/4 line({{.435+math.cos(a)*.27,.335+math.sin(a)*.27},{.435+math.cos(a)*.34,.335+math.sin(a)*.34}},sun_color,.035) end
  end
 end
 if code~=0 and code~=1 then
  shape("circle",.12,.35,.39,.36,cloud) shape("circle",.35,.23,.45,.48,cloud)
  shape("rect",.2,.48,.62,.23,cloud)
 end
 if code==45 or code==48 then for j=0,2 do line({{.12,.58+j*.12},{.85,.58+j*.12}},cloud) end
 elseif code==95 or code==96 or code==99 then line({{.56,.57},{.39,.8},{.59,.8},{.44,.98}},sun_color,.07)
 elseif code==71 or code==73 or code==75 or code==77 or code==85 or code==86 then
  for j=0,2 do local a=.24+j*.23 line({{a,.77},{a,.94}},snow) line({{a-.065,.81},{a+.065,.9}},snow) line({{a-.065,.9},{a+.065,.81}},snow) end
 elseif code==51 or code==53 or code==55 or code==56 or code==57 or code==61 or code==63 or code==65 or code==66 or code==67 or code==80 or code==81 or code==82 then
  for j=0,2 do local a=.25+j*.23 line({{a,.77},{a-.06,.94}},rain,.055) end
 end
end
local function hm(v) return type(v)=="string" and v:match("T(%d%d:%d%d)") or "--:--" end
return {
 api_version=1,id="weather.current",name="天气",default_background="#121217",
 properties={use_device_location={type="boolean",default=false,label="使用设备位置"},provider={type="enum",default="自动（按位置/时区）",label="天气源",options={"自动（按位置/时区）","中国 CMA","日本 JMA","德国 DWD","美国 NOAA","英国 UKMO","Open-Meteo 自动"}},city={type="string",default="上海",label="城市"},accent={type="color",default="#7AC6FF",label="强调色"},show_icon={type="boolean",default=true,label="天气图标"},forecast_days={type="number",default=5,min=3,max=5,label="预报天数"},show_sun={type="boolean",default=true,label="日出日落"},show_tomorrow={type="boolean",default=false,label="普通档次日预报"}},
 inputs={weather={type="array",default_binding="weather.locations"}},
 render=function(c)
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local roles=c.theme and c.theme.roles
  local city=c.props.city:match("^%s*(.-)%s*$") local value=nil
  for _,item in ipairs(c.data.weather or {}) do if item.city==city and (not item.requested_provider or item.requested_provider==c.props.provider) and (item.use_device_location==nil or item.use_device_location==c.props.use_device_location) then value=item break end end
  value=value or {name=city,status="loading",message="正在读取天气"}
  local w,h=c.size.width,c.size.height local n={} local tiny=c.variant=="nano" local mini=c.variant=="mini" local large=c.variant=="large"
  local temp=number(value.temperature,"%.0f","°C") local name=value.name or city
  local description=value.description or (value.status=="loading" and "正在读取" or "天气不可用")
  local wide=w/h>=2.2
  local tall=w/h<.9
  if wide then
   local pad=math.min(12,h*.08) local s=math.min(h*.62,large and 80 or 56)
   local left=pad
   if c.props.show_icon then icon(n,pad,(h-s)/2,s,value.code,value.is_day,c.theme) left=pad+s+8 end
   local col=math.min(w*.35,math.max(80,w-left-pad)*.45)
   text(n,left,pad,col,math.min(large and 24 or 18,h*.2),name,muted)
   text(n,left,math.max(pad+16,h*.38),col,math.min(large and 54 or 36,h*.4),temp,c.props.accent)
   if not tiny then
    local x=left+col+8 local width=w-x-pad
    text(n,x,pad,width,math.min(20,h*.22),description,nil)
    if not mini then
     text(n,x,math.max(pad+20,h*.34),width,16,"湿度 "..number(value.humidity,"%.0f","%").."   风 "..number(value.wind,"%.1f"," m/s"),muted)
     local daily=value.daily or {}
     if large and h>=110 then
      local count=math.min(math.floor(c.props.forecast_days),#daily) local step=width/math.max(1,count)
      for i=1,count do local d=daily[i] text(n,x+(i-1)*step,h*.61,step,14,(d.date or ""):sub(6).." "..number(d.low,"%.0f","°").."/"..number(d.high,"%.0f","°"),muted) end
     elseif c.props.show_tomorrow and daily[2] and h>=100 then
      text(n,x,h*.62,width,14,"明日 "..number(daily[2].low,"%.0f","°").."/"..number(daily[2].high,"%.0f","°"),muted)
     end
     if h>=90 then text(n,x,h-20,width,14,value.source or "Open-Meteo",muted) end
    end
   end
   return n
  end
  if tall and not tiny and h>=220 then
   local pad=large and 18 or 12 local width=w-pad*2
   local fg=c.theme and c.theme.foreground or "#E8E8EC"
   local daily=value.daily or {} local today=daily[1]
   local footer_h=18 local bottom=h-pad-footer_h
   local title_h=large and 28 or 24
   text(n,pad,pad,width,large and 22 or 18,name,fg,"center",title_h)
   local y=pad+title_h+8
   if c.props.show_icon then
    local s=math.min(w*.4,h*.24,large and 88 or 72)
    local backdrop=(roles and roles.surface or c.theme and c.theme.card or "#1E2533"):sub(1,7)
    n[#n+1]={type="circle",x=(w-s*1.16)/2,y=y-s*.04,width=s*1.16,height=s*1.16,fill=backdrop}
    icon(n,(w-s)/2,y,s,value.code,value.is_day,c.theme,backdrop)
    y=y+s+4
   end
   local ts=math.min(w*.34,h*.22,large and 72 or 64)
   -- 小高度旧实例仍保留主信息；先减少装饰与细节预算，不缩小正文。
   ts=math.max(24,math.min(ts,bottom-y-54))
   text(n,pad,y,width,ts,number(value.temperature,"%.0f","°"),c.props.accent,"center",ts+6)
   y=y+ts+10
   text(n,pad,y,width,large and 20 or 16,description,fg,"center",22)
   y=y+26
   if today and y+20<=bottom then
    text(n,pad,y,width,14,"最高 "..number(today.high,"%.0f","°").."   最低 "..number(today.low,"%.0f","°"),muted,"center",20)
    y=y+24
   end
   -- 竖卡先保证图标、温度与天气层级；次要信息只占剩余整行，来源独立留底。
   local line=large and 24 or 20
   local room=math.floor((bottom-y)/line)
   local function row(t)
    if room<1 then return false end
    text(n,pad,y,width,14,t,muted,"center",line)
    y=y+line room=room-1 return true
   end
   if type(value.temperature)=="number" then
    local feels=type(value.feels_like)=="number" and "体感 "..number(value.feels_like,"%.0f","°") or nil
    row((feels and feels.." · " or "").."湿度 "..number(value.humidity,"%.0f","%"))
    row("风速 "..number(value.wind,"%.1f"," m/s"))
    local count=math.min(math.floor(c.props.forecast_days),#daily)
    for i=2,count do
     local d=daily[i]
     if not row((i==2 and "明日 " or (d.date or ""):sub(6).." ")..number(d.low,"%.0f","°").." / "..number(d.high,"%.0f","°")) then break end
    end
    if c.props.show_sun and today then row("日出 "..hm(today.sunrise).." · 日落 "..hm(today.sunset)) end
   end
   local footer=value.status=="stale" and "更新延迟 · "..hm(value.updated) or value.source or "Open-Meteo"
   text(n,pad,h-pad-footer_h,width,14,footer,muted,"center",footer_h)
   return n
  end
  if tiny then
   local left=c.props.show_icon and 36 or 6
   if c.props.show_icon then icon(n,3,(h-28)/2,28,value.code,value.is_day,c.theme) end
   text(n,left,2,w-left-4,14,name,muted)
   text(n,left,h-18,w-left-4,16,temp,c.props.accent)
   return n
  end
  if mini then
   text(n,10,6,w-20,14,name,muted) text(n,10,25,w-20,24,temp,c.props.accent)
   if c.props.show_icon then icon(n,w-48,24,36,value.code,value.is_day,c.theme) end
   text(n,10,h-20,w-20,14,description,"#B4C5DA") return n
  end
  local pad=large and 20 or 12 local daily=value.daily or {}
  if roles then n[#n+1]={type="rect",x=pad-6,y=large and 48 or 28,width=w-2*pad+12,height=large and 70 or 44,radius=roles.radius,fill=roles.surface} end
  text(n,pad,large and pad or 8,w-2*pad,large and 24 or 18,name,"#B4C5DA")
  text(n,pad,large and 52 or 28,w*.5,large and 56 or (h<155 and 32 or 36),temp,c.props.accent)
  if c.props.show_icon then icon(n,w*.53,large and 42 or 28,large and 58 or 36,value.code,value.is_day,c.theme) end
  text(n,w*.69,large and 70 or 42,w*.31-pad,large and 20 or 16,description,nil,"right")
  local humidity="湿度 "..number(value.humidity,"%.0f","%").."   风 "..number(value.wind,"%.1f"," m/s")
  local sun=daily[1] and ("日出 "..hm(daily[1].sunrise).."   日落 "..hm(daily[1].sunset))
  local source=(value.source or "Open-Meteo")..(value.fallback and "（备用）" or "").." · "..(value.status=="stale" and "更新延迟" or hm(value.updated))
  if large then
   text(n,pad,122,w-2*pad,18,humidity,muted)
   local count=math.min(math.floor(c.props.forecast_days),#daily) local col=(w-2*pad)/math.max(1,count)
   if roles and count>0 then n[#n+1]={type="rect",x=pad+2,y=148,width=math.max(1,col-4),height=94,radius=roles.radius,fill=roles.surface,stroke=roles.border,stroke_width=1} end
   for i=1,count do local d=daily[i] local x=pad+(i-1)*col
    text(n,x,154,col,16,(d.date or ""):sub(6),"#B4C5DA","center")
    if c.props.show_icon then icon(n,x+(col-36)/2,175,36,d.code,true,c.theme) end
    text(n,x,216,col,18,number(d.high,"%.0f","°").." / "..number(d.low,"%.0f","°"),nil,"center")
   end
   if c.props.show_sun and sun then text(n,pad,h-54,w-2*pad,16,sun,"#B4C5DA") end
   text(n,pad,h-26,w-2*pad,16,source,muted)
  else
   local rows={{value=humidity,color=muted}}
   if c.props.show_tomorrow and daily[2] then local d=daily[2] rows[#rows+1]={value="明日 "..number(d.low,"%.0f","°").."–"..number(d.high,"%.0f","°"),color="#B4C5DA"} end
   if c.props.show_sun and sun then rows[#rows+1]={value=sun,color="#B4C5DA"} end
   rows[#rows+1]={value=source,color=muted}
   local line=#rows==4 and 18 or 20 local top=h-6-#rows*line
   for i,row in ipairs(rows) do text(n,pad,top+(i-1)*line,w-2*pad,(i==1 and #rows<4) and 16 or 14,row.value,row.color) end
  end
  return n
 end,
}
