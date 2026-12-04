"""Offline regressions on measured character pixels, never total image alpha/crop size."""
from pathlib import Path
from tempfile import TemporaryDirectory
import json
import unittest
import numpy as np
from PIL import Image
from build_pet_motion_pack import reset_generated_actions
from pet_subject_metrics import measure_subject, VIEWPORT

ROOT = Path(__file__).resolve().parents[1]
PACK = ROOT / 'studio-assets/pets/dsh'
MANIFEST = json.loads((PACK / 'manifest.json').read_text())


class PetVisualConsistency(unittest.TestCase):
    def test_cleanup_removes_retired_actions_and_stale_frame_numbers_only_in_generated_target(self):
        with TemporaryDirectory(prefix='trofeo-pet-build-') as tmp:
            repo = Path(tmp)
            pack = repo / 'studio-assets/pets/dsh'
            for action in ['thinking_deep', 'idle']:
                (pack / action).mkdir(parents=True)
                (pack / action / '999.png').write_bytes(b'stale')
            (pack / 'manifest.json').write_text('{}')
            outside = repo / 'keep/idle/999.png'
            outside.parent.mkdir(parents=True)
            outside.write_bytes(b'keep')
            reset_generated_actions(repo)
            self.assertEqual(list(pack.iterdir()), [pack / 'manifest.json'])
            self.assertEqual(outside.read_bytes(), b'keep')

    def test_manifest_pools_and_output_have_no_retired_or_orphan_actions(self):
        self.assertNotIn('thinking_deep', MANIFEST['clips'])
        pool = [a for p in MANIFEST['groups'].values() for a in p]
        self.assertNotIn('thinking_deep', pool)
        self.assertEqual(len(pool), len(set(pool)))
        self.assertEqual(set(pool), set(MANIFEST['clips']))
        baseline = json.loads((ROOT/'tests/fixtures/pet-v0160-crops.json').read_text())
        self.assertEqual(set(MANIFEST['clips']), set(baseline), 'Retain every other action')
        self.assertEqual({p.name for p in PACK.iterdir() if p.is_dir()}, set(pool))
        for action, clip in MANIFEST['clips'].items():
            self.assertEqual({p.name for p in (PACK / action).iterdir()}, {f'{i:03}.png' for i in range(clip['frames'])})

    def test_character_height_and_effective_area_at_each_render_size(self):
        medians = {}
        for action, clip in MANIFEST['clips'].items():
            samples = [measure_subject(Image.open(PACK / action / f'{i:03}.png')) for i in range(clip['frames'])]
            medians[action] = {key: float(np.median([m[key] for m in samples])) for key in ['height', 'effective_area', 'blue_material_area']}
            # Preserve *all* visible pixels, including hair, tails and disconnected
            # decorations, rather than trusting the subject mask as a safety crop.
            x,y,w,h = clip['crop']
            for i in range(clip['frames']):
                alpha = np.asarray(Image.open(PACK / action / f'{i:03}.png'))[:,:,3]
                yy,xx = np.where(alpha > 4)
                self.assertTrue(xx.min() >= x and xx.max() < x+w and yy.min() >= y and yy.max() < y+h)
        for size,(width,height) in {'mini-roomy':(200,100),'mini':(160,80),'normal':(320,160),'large':(480,320),'4x4':(320,308),'4x4-gap8':(311,295)}.items():
            projected = {}
            for action, clip in MANIFEST['clips'].items():
                scale = min(width/clip['crop'][2], height/clip['crop'][3])
                projected[action] = {k:v*scale**(1 if k=='height' else 2) for k,v in medians[action].items()}
            for action,m in projected.items():
                for key,low,high in [('height',.90,1.10),('effective_area',.85,1.20),('blue_material_area',.85,1.15)]:
                    ratio = m[key]/projected['idle'][key]
                    self.assertTrue(low <= ratio <= high, (size,action,key,ratio))
        # Failure control: restoring the old action crops must fail this same body
        # criterion, despite identical RGBA frames. Equal crop sizes alone prove nothing.
        old = json.loads((ROOT/'tests/fixtures/pet-v0160-crops.json').read_text())
        old_height = {a:medians[a]['height']*min(320/c[2],308/c[3]) for a,c in old.items()}
        self.assertTrue(any(not .90 <= h/old_height["idle"] <= 1.10 for h in old_height.values()))


if __name__ == '__main__':
    unittest.main()
