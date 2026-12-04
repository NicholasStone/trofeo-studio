"""Direct pixel checks on isolated SceneVm outputs; run after studio_pet_motion_pack."""
from pathlib import Path
import json
import unittest
import os
import numpy as np
from PIL import Image
from pet_subject_metrics import subject_mask

ROOT = Path(__file__).resolve().parents[1]
PACK = ROOT / 'studio-assets/pets/dsh'
MANIFEST = json.loads((PACK / 'manifest.json').read_text())
SIZES = {'mini-roomy':(200,100),'mini':(160,80),'normal':(320,160),'large':(480,320),'4x4':(320,308),'4x4-gap8':(311,295)}


class RenderedCharacterPixels(unittest.TestCase):
    def test_real_renderer_subject_pixels_have_consistent_height_area_and_material(self):
        for size,(w,h) in SIZES.items():
            measured={}
            for action,clip in MANIFEST['clips'].items():
                rgba=np.asarray(Image.open(Path(os.environ.get('TROFEO_TEST_OUTPUT', ROOT/'artifacts/pet-visual-consistency/pixels'))/f'{size}-{action}.png')).astype(float)
                source=Image.open(PACK/action/f'{clip["frames"]//2:03}.png')
                # A 3x3 gap join bridges working/060's gear bubble into its hair:
                # Only original connected character pixels belong to this measurement.
                # Single-frame pixels use direct connectivity; source whole-clip
                # medians keep their existing gap-join method and all thresholds.
                x,y,cw,ch=clip['crop'];scale=min(w/cw,h/ch);left=(w-cw*scale)/2;top=h-ch*scale
                mask=Image.fromarray(np.uint8(subject_mask(source, join_gaps=False))*255).transform((w,h),Image.Transform.AFFINE,(1/scale,0,x-left/scale,0,1/scale,y-top/scale),Image.Resampling.NEAREST)
                body=(np.asarray(mask)>0)&(rgba[:,:,3]>16)
                yy,xx=np.where(body)
                blue=(rgba[:,:,3]>16)&(rgba[:,:,2]>45)&(rgba[:,:,2]>rgba[:,:,0]*1.12)&(rgba[:,:,2]>rgba[:,:,1]*1.03)
                measured[action]={'height':int(yy.max()+1-yy.min()),'area':float((rgba[:,:,3]/255*body).sum()),'blue':float((rgba[:,:,3]/255*blue).sum())}
            for action,values in measured.items():
                # Mid-frame bowing is naturally shorter; the stricter whole-clip
                # median height criterion is in test_pet_visual_consistency.py.
                for key,low,high in [('height',.80,1.15),('area',.85,1.20),('blue',.85,1.15)]:
                    ratio=values[key]/measured['idle'][key]
                    self.assertTrue(low<=ratio<=high,(size,action,key,ratio))

    def test_working_bubble_gap_join_is_a_failing_control(self):
        # Reintroducing the old single-frame morphology must reproduce the
        # rejected ratio, while the body-only path passes the unchanged bound.
        heights={}
        w,h=SIZES['mini']
        for action in ['idle','working']:
            clip=MANIFEST['clips'][action]
            source=Image.open(PACK/action/f'{clip["frames"]//2:03}.png')
            rgba=np.asarray(Image.open(Path(os.environ.get('TROFEO_TEST_OUTPUT', ROOT/'artifacts/pet-visual-consistency/pixels'))/f'mini-{action}.png'))
            x,y,cw,ch=clip['crop'];scale=min(w/cw,h/ch);left=(w-cw*scale)/2;top=h-ch*scale
            for join in [False,True]:
                mask=Image.fromarray(np.uint8(subject_mask(source,join_gaps=join))*255).transform((w,h),Image.Transform.AFFINE,(1/scale,0,x-left/scale,0,1/scale,y-top/scale),Image.Resampling.NEAREST)
                yy,_=np.where((np.asarray(mask)>0)&(rgba[:,:,3]>16))
                heights[action,join]=int(yy.max()+1-yy.min())
        self.assertGreater(heights['working',True]/heights['idle',False],1.15)
        self.assertTrue(.80<=heights['working',False]/heights['idle',False]<=1.15)


if __name__=='__main__':
    unittest.main()
