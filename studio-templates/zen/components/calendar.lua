return {
 api_version=1,id="calendar.month",name="月历",default_background="#121217",
 properties={accent={type="color",default="#FF786E",label="今天强调色"}},
 inputs={calendar={type="array",default_binding="clock.calendar"}},
 render=function(c)
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local n={} local w,h=c.size.width,c.size.height local d=c.data.calendar
  local function text(x,y,width,height,size,value,color) n[#n+1]={type="text",x=x,y=y,width=width,height=height,valign="middle",align="center",font_size=size,text=value,color=color or "#E8E8EC"} end
  if not d or #d<5 then text(0,0,w,h,14,"等待日期") return n end
  if c.variant=="nano" then text(0,0,w,h,math.min(h*.8,48),tostring(d[3]),c.props.accent) return n end
  local mini=c.variant=="mini" local pad=mini and 4 or 12 local title=mini and 13 or (c.variant=="large" and 28 or 18)
  local top=mini and 18 or (c.variant=="large" and 48 or 30)
  text(pad,0,w-2*pad,top,title,string.format("%d年%d月",d[1],d[2]),c.props.accent)
  local col=(w-2*pad)/7 local row=(h-top-pad)/7 local size=math.max(6,math.min(row*.65,col*.65,c.variant=="large" and 24 or 16))
  for i,v in ipairs({"一","二","三","四","五","六","日"}) do text(pad+(i-1)*col,top,col,row,size,v,muted) end
  for day=1,d[5] do local cell=d[4]+day-1 local x=pad+(cell%7)*col local y=top+(math.floor(cell/7)+1)*row
   if day==d[3] then local diameter=math.min(col,row)*.92 n[#n+1]={type="circle",x=x+(col-diameter)/2,y=y+(row-diameter)/2,width=diameter,height=diameter,fill=c.props.accent} end
   text(x,y,col,row,size,tostring(day),day==d[3] and "#121217" or "#E8E8EC")
  end
  return n
 end,
}
