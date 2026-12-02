local function text(n,x,y,w,size,value,color,align)
 n[#n+1]={type="text",x=x,y=y,width=math.max(1,w),font_size=math.max(8,size),text=value,color=color or "#E8E8EC",align=align or "left"}
end
local function number(v,fmt,unit) return type(v)=="number" and string.format(fmt,v)..(unit or "") or "--" end
-- All documented Open-Meteo WMO codes; unknown values use a neutral cloud.
local function icon(n,x,y,s,code,day)
 local function shape(t,a,b,w,h,color) n[#n+1]={type=t,x=x+a*s,y=y+b*s,width=w*s,height=h*s,fill=color,radius=s*.09} end
 local function line(points,color,width)
  local p={} for _,v in ipairs(points) do p[#p+1]={x+v[1]*s,y+v[2]*s} end
  n[#n+1]={type="line",points=p,color=color,thickness=math.max(1,s*(width or .04))}
 end
 local sun=code==0 or code==1 or code==2
 if sun then
  shape("circle",.22,.12,.43,.43,day==false and "#C7D8EE" or "#FFD56A")
  if day~=false then for i=0,7 do local a=i*math.pi/4 line({{.435+math.cos(a)*.27,.335+math.sin(a)*.27},{.435+math.cos(a)*.34,.335+math.sin(a)*.34}},"#FFD56A",.035) end end
 end
 if code~=0 and code~=1 then
  shape("circle",.12,.35,.39,.36,"#B4C5DA") shape("circle",.35,.23,.45,.48,"#B4C5DA")
  shape("rect",.2,.48,.62,.23,"#B4C5DA")
 end
 if code==45 or code==48 then for j=0,2 do line({{.12,.58+j*.12},{.85,.58+j*.12}},"#B4C5DA") end
 elseif code==95 or code==96 or code==99 then line({{.56,.57},{.39,.8},{.59,.8},{.44,.98}},"#FFD56A",.07)
 elseif code==71 or code==73 or code==75 or code==77 or code==85 or code==86 then
  for j=0,2 do local a=.24+j*.23 line({{a,.77},{a,.94}},"#B9E8FF") line({{a-.065,.81},{a+.065,.9}},"#B9E8FF") line({{a-.065,.9},{a+.065,.81}},"#B9E8FF") end
 elseif code==51 or code==53 or code==55 or code==56 or code==57 or code==61 or code==63 or code==65 or code==66 or code==67 or code==80 or code==81 or code==82 then
  for j=0,2 do local a=.25+j*.23 line({{a,.77},{a-.06,.94}},"#7AC6FF",.055) end
 end
end
local function hm(v) return type(v)=="string" and v:match("T(%d%d:%d%d)") or "--:--" end
return {
 api_version=1,id="weather.current",name="天气",default_background="#121217",
 properties={city={type="string",default="上海",label="城市"},accent={type="color",default="#7AC6FF",label="强调色"},show_icon={type="boolean",default=true,label="天气图标"},forecast_days={type="number",default=5,min=3,max=5,label="预报天数"},show_sun={type="boolean",default=true,label="日出日落"},show_tomorrow={type="boolean",default=false,label="普通档次日预报"}},
 inputs={weather={type="array",default_binding="weather.locations"}},
 render=function(c)
  local city=c.props.city:match("^%s*(.-)%s*$") local value=nil
  for _,item in ipairs(c.data.weather or {}) do if item.city==city then value=item break end end
  value=value or {name=city,status="loading",message="正在读取天气"}
  local w,h=c.size.width,c.size.height local n={} local tiny=c.variant=="nano" local mini=c.variant=="mini" local large=c.variant=="large"
  local temp=number(value.temperature,"%.0f","°C") local name=value.name or city
  local description=value.description or (value.status=="loading" and "正在读取" or "天气不可用")
  if tiny then if c.props.show_icon then icon(n,3,3,h-6,value.code,value.is_day) end text(n,c.props.show_icon and h or 6,(h-16)/2,w-(c.props.show_icon and h or 6)-4,math.min(16,w*.13),city.." "..temp,c.props.accent) return n end
  if mini then
   text(n,10,6,w-20,14,name,"#8A8A96") text(n,10,25,w-20,24,temp,c.props.accent)
   if c.props.show_icon then icon(n,w-48,24,36,value.code,value.is_day) end
   text(n,10,h-20,w-20,11,description,"#B4C5DA") return n
  end
  local pad=large and 20 or 12 local daily=value.daily or {}
  text(n,pad,pad,w-2*pad,large and 24 or 18,name,"#B4C5DA")
  text(n,pad,large and 52 or 36,w*.5,large and 56 or 36,temp,c.props.accent)
  if c.props.show_icon then icon(n,w*.53,large and 42 or 32,large and 58 or 36,value.code,value.is_day) end
  text(n,w*.69,large and 70 or 48,w*.31-pad,large and 20 or 14,description,nil,"right")
  text(n,pad,large and 122 or 86,w-2*pad,large and 14 or 11,"湿度 "..number(value.humidity,"%.0f","%").."   风 "..number(value.wind,"%.1f"," m/s"),"#8A8A96")
  if large then
   local count=math.min(math.floor(c.props.forecast_days),#daily) local col=(w-2*pad)/math.max(1,count)
   for i=1,count do local d=daily[i] local x=pad+(i-1)*col
    text(n,x,154,col,13,(d.date or ""):sub(6),"#B4C5DA","center")
    if c.props.show_icon then icon(n,x+(col-36)/2,175,36,d.code,true) end
    text(n,x,216,col,14,number(d.high,"%.0f","°").." / "..number(d.low,"%.0f","°"),nil,"center")
   end
  elseif c.props.show_tomorrow and daily[2] then local d=daily[2] text(n,pad,h-48,w-2*pad,10,"明日 "..number(d.low,"%.0f","°").."–"..number(d.high,"%.0f","°"),"#B4C5DA") end
  if c.props.show_sun and daily[1] then text(n,pad,h-(large and 54 or 34),w-2*pad,large and 14 or 10,"日出 "..hm(daily[1].sunrise).."   日落 "..hm(daily[1].sunset),"#B4C5DA") end
  text(n,pad,h-(large and 26 or 18),w-2*pad,large and 11 or 9,"Open-Meteo · "..(value.status=="stale" and "更新延迟" or hm(value.updated)),"#6F7D90")
  return n
 end,
}
