return {
 api_version=1,id="clock.analog",name="表盘时钟",default_background="#121217",
 properties={dial={type="color",default="#24242D",label="表盘颜色"},hand={type="color",default="#E8E8EC",label="指针颜色"},accent={type="color",default="#FF786E",label="秒针颜色"},ticks={type="enum",default="线",options={"线","点","数字"},label="刻度样式"},show_seconds={type="boolean",default=true,label="显示秒针"}},
 inputs={parts={type="array",default_binding="clock.parts"},time={type="string",default_binding="clock.time"},date={type="string",default_binding="clock.date"}},
 render=function(c)
  local muted=c.theme and c.theme.muted or "#B8B8C2"
  local w,h=c.size.width,c.size.height local n={}
  local function text(x,y,width,height,size,value,color) n[#n+1]={type="text",x=x,y=y,width=width,height=height,valign="middle",align="center",font_size=size,text=value,color=color} end
  if c.variant=="nano" then text(0,0,w,h,math.min(h*.65,32),c.data.time or "--:--",c.props.hand) return n end
  local mini=c.variant=="mini" local vertical=not mini and w/h<1.5
  local size=math.min((mini or vertical) and w-8 or w*.58,vertical and h*.62 or h-12) local cx=(mini or vertical) and w/2 or size/2+8 local cy=vertical and size/2+8 or h/2 local r=size/2-3
  n[#n+1]={type="circle",x=cx-r,y=cy-r,width=2*r,height=2*r,fill=c.props.dial}
  local function line(angle,from,to,color,thickness)
   local a=angle-math.pi/2 n[#n+1]={type="line",points={{cx+math.cos(a)*r*from,cy+math.sin(a)*r*from},{cx+math.cos(a)*r*to,cy+math.sin(a)*r*to}},color=color,thickness=thickness}
  end
  for i=1,12 do local a=i*math.pi/6 local px=cx+math.sin(a)*r*.77 local py=cy-math.cos(a)*r*.77
   if c.props.ticks=="数字" then text(px-r*.15,py-r*.15,r*.3,r*.3,math.max(6,r*.22),tostring(i),c.props.hand)
   elseif c.props.ticks=="点" then n[#n+1]={type="circle",x=px-1.5,y=py-1.5,width=3,height=3,fill=c.props.hand}
   else line(a,.83,.94,c.props.hand,math.max(1,r*.025)) end
  end
  local p=c.data.parts
  if p and #p>=3 then
   line((p[1]%12+p[2]/60)*math.pi/6,0,.51,c.props.hand,math.max(2,r*.065))
   line((p[2]+p[3]/60)*math.pi/30,0,.72,c.props.hand,math.max(1.5,r*.04))
   if c.props.show_seconds then line(p[3]*math.pi/30,-.12,.78,c.props.accent,math.max(1,r*.02)) end
  end
  n[#n+1]={type="circle",x=cx-3,y=cy-3,width=6,height=6,fill=c.props.accent}
  if vertical then text(6,size+18,w-12,h*.14,math.min(w*.23,h*.12,54),c.data.time or "--:--",c.props.hand) text(6,size+24+h*.14,w-12,h*.12,math.min(18,w*.1),c.data.date or "等待日期",muted)
  elseif not mini then local x=size+14 local width=w-x-10 text(x,h*.23,width,h*.3,math.min(width*.26,h*.23,64),c.data.time or "--:--",c.props.hand) text(x,h*.58,width,h*.2,math.min(18,width*.1),c.data.date or "等待日期",muted) end
  return n
 end,
}
