return {
 api_version=1,id="audio.spectrum",name="音频频谱",
 properties={accent={type="color",default="#7AC6FF"}},inputs={bars={type="array"}},
 render=function(c)
  local bars=c.data.bars or {} local n=math.min(#bars,128)
  local out={} if n==0 then return {{type="rect",x=0,y=c.size.height-2,width=c.size.width,height=2,fill="#24242C"}} end
  local step=c.size.width/n
  for i=1,n do
   local h=math.max(2,math.min(1,math.max(0,bars[i]))*(c.size.height-2))
   out[#out+1]={type="rect",x=(i-1)*step,y=c.size.height-h,width=math.max(1,step-4),height=h,radius=2,fill="#6E6E78"}
   out[#out+1]={type="rect",x=(i-1)*step,y=c.size.height-h,width=math.max(1,step-4),height=math.min(3,h),fill=c.props.accent}
  end
  return out
 end,
}
