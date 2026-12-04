"""Contact sheets and subject measurements from real isolated SceneVm renders."""
from pathlib import Path
import csv
import json
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from pet_subject_metrics import measure_subject, subject_mask, VIEWPORT

root = Path(__file__).resolve().parents[1]
out = root / 'artifacts/pet-visual-consistency'
pack = root / 'studio-assets/pets/dsh'
m = json.loads((pack / 'manifest.json').read_text())
before = json.loads((out / 'before-manifest.json').read_text())
font = ImageFont.truetype(str(root / 'studio-assets/fonts/NotoSansSC.ttf'), 15)
small = ImageFont.truetype(str(root / 'studio-assets/fonts/NotoSansSC.ttf'), 12)
sizes = {'nano': (80,40), 'mini': (160,80), 'normal': (320,160), 'large': (480,320), '4x4': (320,308), '4x4-gap8': (311,295)}
records = []
for action, clip in m['clips'].items():
    samples = [measure_subject(Image.open(pack / action / f'{i:03}.png')) for i in range(clip['frames'])]
    source = {key: {'min': min(v[key] for v in samples), 'p05': float(np.percentile([v[key] for v in samples],5)), 'median': float(np.median([v[key] for v in samples])), 'p95': float(np.percentile([v[key] for v in samples],95)), 'max': max(v[key] for v in samples)} for key in ['height','effective_area','blue_material_area']}
    renders = {}
    for size,(w,h) in sizes.items():
        versions = {}
        for version, crop, suffix in [('before',before['clips'][action]['crop'],'-before'),('after',clip['crop'],'')]:
            scale = min(w/crop[2],h/crop[3])
            im = Image.open(out / 'pixels' / f'{size}-{action}{suffix}.png')
            assert im.size == (w,h)
            rgba = np.asarray(im).astype(float)
            blue = (rgba[:,:,3]>16)&(rgba[:,:,2]>45)&(rgba[:,:,2]>rgba[:,:,0]*1.12)&(rgba[:,:,2]>rgba[:,:,1]*1.03)
            versions[version] = {'scale':scale, 'median_body_height':source['height']['median']*scale, 'median_body_effective_area':source['effective_area']['median']*scale**2, 'median_blue_material_area':source['blue_material_area']['median']*scale**2, 'rendered_midframe_blue_area':float((rgba[:,:,3]/255*blue).sum())}
        renders[size] = versions
    records.append({'action':action,'name':clip['name'],'frames':clip['frames'],'source':source,'render':renders,'samples':samples})

result = {'method':'Torso-connected original alpha>16; 3x3 gap joining before floodfill at source torso nearest (160,110); measure original pixels only. Effective silhouette area=sum(alpha/255 in component). Blue material proxy: B>45, B>1.12R, B>1.03G within component. Whole-clip median; attached props/brief FX contact can enter silhouette, blue proxy and overlays provide separate checks. Rendered body medians project measured source pixels using actual Lua contain geometry; direct rendered midframe blue area is reported separately, not whole-image alpha.', 'viewport':VIEWPORT,'sizes':sizes,'actions':records}
(out / 'subject-metrics.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n')
with (out / 'subject-metrics.csv').open('w') as f:
    writer=csv.writer(f);writer.writerow(['action','size','source_height_median','source_silhouette_effective_area_median','source_blue_area_median','before_body_height','after_body_height','before_body_effective_area','after_body_effective_area','before_blue_area','after_blue_area'])
    for r in records:
        for size,versions in r['render'].items():
            writer.writerow([r['action'],size,*[r['source'][k]['median'] for k in ['height','effective_area','blue_material_area']],*[versions[v][k] for k in ['median_body_height','median_body_effective_area','median_blue_material_area'] for v in ['before','after']]])

# Each action uses the same actual render dimension, with no per-tile rescaling.
for size,(w,h) in sizes.items():
    if size=='4x4-gap8': continue
    cols=4 if w>=320 else 6
    tile_w=max(w,190);tile_h=h+48
    for suffix in (['','-before'] if size=='4x4' else ['']):
        sheet=Image.new('RGB',(cols*tile_w,((len(records)+cols-1)//cols)*tile_h),'#252a33');draw=ImageDraw.Draw(sheet)
        for i,r in enumerate(records):
            x=(i%cols)*tile_w;y=(i//cols)*tile_h
            im=Image.open(out/'pixels'/f'{size}-{r["action"]}{suffix}.png');sheet.paste(im,(x+(tile_w-w)//2,y),im)
            draw.text((x+5,y+h+3),r['name'],font=font,fill='white');draw.text((x+5,y+h+25),r['action'],font=small,fill='#b0bdcc')
        sheet.save(out/f'contact-all-actions-{size}{suffix}.png')

selected=['idle','idle_hum','working','waiting','success','error','idle_fan','result_gift']
sheet=Image.new('RGB',(1280,4*370),'#252a33');draw=ImageDraw.Draw(sheet)
for i,a in enumerate(selected):
    x=i%2*640;y=i//2*370
    for j,suffix in enumerate(['-before','']):
        im=Image.open(out/'pixels'/f'4x4-{a}{suffix}.png');sheet.paste(im,(x+j*320,y+24),im)
        draw.text((x+j*320+6,y+4),a+(' · 0.16.0' if suffix else ' · 0.16.1'),font=font,fill='white')
sheet.save(out/'comparison-before-after.png')

# Visible source-mask overlays make the material/connected-component method auditable.
sheet=Image.new('RGB',(1280,6*215),'#252a33');draw=ImageDraw.Draw(sheet)
for i,r in enumerate(records):
    a=r['action'];im=Image.open(pack/a/f'{m["clips"][a]["frames"]//2:03}.png');mask=subject_mask(im)
    x=i%4*320;y=i//4*215;sheet.paste(im,(x,y),im)
    overlay=np.zeros((180,320,4),np.uint8);overlay[mask]=[255,0,80,85];ov=Image.fromarray(overlay);sheet.paste(ov,(x,y),ov)
    draw.rectangle((x+VIEWPORT[0],y+VIEWPORT[1],x+VIEWPORT[0]+VIEWPORT[2]-1,y+VIEWPORT[1]+VIEWPORT[3]-1),outline='#7197a8')
    draw.text((x+4,y+184),a,font=font,fill='white')
sheet.save(out/'subject-mask-overlays.png')

# Extreme source frames, not just midpoints, reveal edges around fan, hair, FX and feet.
sheet=Image.new('RGB',(4*320,len(records)*205),'#252a33');draw=ImageDraw.Draw(sheet)
for row,r in enumerate(records):
    a=r['action'];files=[pack/a/f'{i:03}.png' for i in range(m['clips'][a]['frames'])];bounds=[]
    for file in files:
        yy,xx=np.where(np.asarray(Image.open(file))[:,:,3]>4);bounds.append((int(xx.min()),int(yy.min()),int(xx.max()),int(yy.max())))
    choices=[min(range(len(files)),key=lambda i:bounds[i][0]),min(range(len(files)),key=lambda i:bounds[i][1]),max(range(len(files)),key=lambda i:bounds[i][2]),max(range(len(files)),key=lambda i:bounds[i][3])]
    for col,frame in enumerate(choices):
        im=Image.open(files[frame]);x=col*320;y=row*205;sheet.paste(im,(x,y),im)
        draw.text((x+4,y+182),f'{a} / {frame:03} / '+['left','top','right','bottom'][col],font=small,fill='white')
sheet.save(out/'edge-audit-source-extremes.png')
for page,start in enumerate(range(0,sheet.height,4*205),1):
    sheet.crop((0,start,sheet.width,min(start+4*205,sheet.height))).save(out/f'edge-audit-{page:02}.png')
print(f'Wrote subject metrics for {len(records)} actions, before/after renders and contact/edge inspection sheets.')
