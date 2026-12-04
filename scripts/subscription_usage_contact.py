"""Compose synthetic SceneVm evidence; never capture a user's screen or account."""
from PIL import Image, ImageDraw
from pathlib import Path
root=Path(__file__).resolve().parent.parent/'artifacts/subscription-usage/pixels'
for state in ['ok','stale','empty','long']:
    canvas=Image.new('RGB',(1100,720),'#505050')
    draw=ImageDraw.Draw(canvas)
    for row,palette in enumerate(['macos-dark','macos-light']):
        x=15
        for name,w,h in [('nano',80,40),('mini',160,80),('normal',320,160),('large',480,320)]:
            image=Image.open(root/f'{name}-{palette}-{state}-r0.png').crop((10,10,10+w,10+h)).convert('RGB')
            canvas.paste(image,(x,row*355+30))
            draw.text((x,row*355+8),name+' / '+palette,fill='white')
            x+=w+10
    canvas.save(root/f'contact-{state}.png')
