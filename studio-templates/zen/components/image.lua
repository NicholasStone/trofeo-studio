return {
 api_version=1,id="basic.image",name="图片",
 properties={asset={type="asset",default=""},fit={type="enum",default="contain",options={"contain","cover"}}},
 render=function(c)
  if c.props.asset=="" then return {{type="rect",x=0,y=0,width=c.size.width,height=c.size.height,radius=12,fill="#1C2330"},{type="text",x=16,y=16,text="请选择图片资源",width=c.size.width-32,font_size=math.min(20,c.size.height*.28),color="#7AC6FF"}} end
  return {{type="image",x=0,y=0,width=c.size.width,height=c.size.height,asset=c.props.asset,fit=c.props.fit}}
 end,
}
