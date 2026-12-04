"""Compare actual isolated Rust pet renders; no redrawing or per-tile scaling."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
root=Path(__file__).resolve().parents[1]
out=root/'artifacts/codexbar-fit'
font=ImageFont.truetype(str(root/'studio-assets/fonts/NotoSansSC.ttf'),16)
sheet=Image.new('RGB',(1280,592),'#252a33');draw=ImageDraw.Draw(sheet)
for row,(size,h) in enumerate([('4x4',308),('normal',160)]):
    top=0 if row==0 else 360
    for col,(mode,fit) in enumerate([('crop','contain'),('crop','cover'),('full','contain'),('full','cover')]):
        x=col*320
        im=Image.open(out/'pixels'/f'fit-{size}-{mode}-{fit}.png')
        sheet.paste(im,(x,top+30),im)
        draw.text((x+5,top+5),f'idle · {size} · {mode} · {fit}',font=font,fill='white')
        draw.text((x+5,top+h+33),'自动主体裁剪' if mode=='crop' else '完整画面',font=font,fill='#b0bdcc')
sheet.save(root/'artifacts/pet-visual-consistency/contain-cover-comparison.png')
sheet.save(out/'contain-cover-comparison.png')
print('Wrote contain/cover comparisons from identical action/frame/size for both framings.')
