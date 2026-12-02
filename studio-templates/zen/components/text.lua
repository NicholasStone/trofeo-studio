return {
 api_version=1,id="basic.text",name="自定义文字",
 properties={text={type="string",default="你好，Trofeo"},color={type="color",default="#E8E8EC"},size={type="number",default=32,min=8,max=200}},
 render=function(c) return {{type="text",x=0,y=0,width=c.size.width,text=c.props.text,color=c.props.color,font_size=math.max(8,math.min(c.size.height,c.props.size*(({nano=.5,mini=.75,normal=1,large=1.5})[c.variant] or 1)))}} end,
}
