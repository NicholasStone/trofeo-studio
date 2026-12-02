local function text(n,x,y,w,size,value,color,align)
 n[#n+1]={type="text",x=x,y=y,width=math.max(1,w),font_size=math.max(8,size),text=value,color=color or "#E8E8EC",align=align or "left"}
end
local function number(value,format,unit)
 return type(value)=="number" and string.format(format,value)..(unit or "") or "--"
end
return {
 api_version=1,id="weather.current",name="天气",default_background="#121217",
 properties={city={type="string",default="上海",label="城市"},accent={type="color",default="#7AC6FF",label="强调色"}},
 inputs={weather={type="array",default_binding="weather.locations"}},
 render=function(c)
  local city=c.props.city:match("^%s*(.-)%s*$") local value=nil
  for _,item in ipairs(c.data.weather or {}) do if item.city==city then value=item break end end
  value=value or {name=city,status="loading",message="正在读取天气"}
  local w,h=c.size.width,c.size.height local n={}
  local temp=number(value.temperature,"%.0f","°C") local name=value.name or city
  local description=value.description or (value.status=="loading" and "正在读取" or "天气不可用")
  if c.variant=="nano" then text(n,6,(h-16)/2,w-12,math.min(16,w*.15),city.." "..temp,c.props.accent) return n end
  if c.variant=="mini" then
   text(n,10,6,w-20,14,name,"#8A8A96") text(n,10,25,w-20,24,temp,c.props.accent)
   text(n,10,h-20,w-20,11,description,"#B4C5DA") return n
  end
  local large=c.variant=="large" local pad=large and 24 or 14
  text(n,pad,pad,w-2*pad,large and 26 or 18,name,"#B4C5DA")
  text(n,pad,h*.27,w*.52,large and 64 or 40,temp,c.props.accent)
  text(n,w*.58,h*.35,w*.42-pad,large and 24 or 17,description,"#E8E8EC","right")
  if value.temperature then
   text(n,pad,h*.65,(w-2*pad)/2,large and 17 or 12,"湿度 "..number(value.humidity,"%.0f","%"),"#8A8A96")
   text(n,w*.5,h*.65,w*.5-pad,large and 17 or 12,"风 "..number(value.wind,"%.1f"," m/s"),"#8A8A96","right")
  end
  local updated=type(value.updated)=="string" and value.updated:match("T(%d%d:%d%d)") or ""
  local status=value.status=="stale" and "更新延迟" or (value.temperature and updated or (value.message or ""))
  text(n,pad,h-(large and 36 or 22),w-2*pad,large and 13 or 9,"Open-Meteo · "..status,"#6F7D90")
  return n
 end,
}
