return {
 api_version=1,id="audio.spectrum",name="音频频谱",
 properties={accent={type="color",default="#7AC6FF"}},inputs={bars={default_binding="audio.spectrum",type="array"}},
 render=function(c)
  local faint=c.theme and c.theme.muted or "#A8A8B4"
  local roles=c.theme and c.theme.roles
  local body=roles and c.props.accent or faint
  local peak=roles and roles.secondary or c.props.accent
  local bars=c.data.bars or {} local limit=({nano=8,mini=16,normal=48,large=96})[c.variant] or 48 local n=math.min(#bars,limit)
  local out={} if n==0 then return {{type="rect",x=0,y=c.size.height-2,width=c.size.width,height=2,fill="#24242C"}} end
  local step=c.size.width/n
  for i=1,n do
   local h=math.max(2,math.min(1,math.max(0,bars[math.min(#bars,math.floor((i-1)*#bars/n)+1)]))*(c.size.height-2))
   out[#out+1]={type="rect",x=(i-1)*step,y=c.size.height-h,width=math.max(1,step-4),height=h,radius=2,fill=body}
   out[#out+1]={type="rect",x=(i-1)*step,y=c.size.height-h,width=math.max(1,step-4),height=math.min(3,h),fill=peak}
  end
  return out
 end,
}
