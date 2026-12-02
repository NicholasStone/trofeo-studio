return {
 api_version=1,id="clock.card",name="时钟与日期",
 properties={accent={type="color",default="#E8E8EC"}},
 inputs={time={type="string"},date={type="string"},seconds={type="string"}},
 render=function(c)
  return {
   {type="rect",x=0,y=0,width=c.size.width,height=c.size.height,radius=16,fill="#121217",stroke="#24242C"},
   {type="text",x=26,y=20,text="本地时间",font_size=22,color="#6E6E78"},
   {type="text",x=0,y=126,width=c.size.width,align="center",text=c.data.time or "--:--",font_size=64,color=c.props.accent},
   {type="text",x=0,y=214,width=c.size.width,align="center",text=c.data.date or "等待时间",font_size=20,color="#6E6E78"},
  }
 end,
}
