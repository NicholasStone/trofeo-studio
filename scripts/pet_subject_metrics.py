"""Offline subject proxy, shared by acceptance and contact sheets (no ffmpeg).

Torso-connected silhouette excludes detached text/bubbles/FX. Median over a complete
clip resists a jumping pose or a decoration briefly touching the hair. Held props
can belong to the silhouette, so blue character material is also measured separately.
"""
from PIL import Image, ImageDraw, ImageFilter
import numpy as np

# Source animations share this spine/ground; this is independent of display crops.
SOURCE_CENTER = 160
SOURCE_GROUND = 174
# Keep the widest fan/tail pose and reserve the *same* overhead FX space for every
# action. This authored source-space viewport never changes with frame alpha bounds.
VIEWPORT = [71, 0, 178, 175]


def subject_mask(image, join_gaps=True):
    rgba = np.asarray(image)
    alpha = rgba[:, :, 3]
    # Join one-pixel alpha gaps in shoes/hair before flood fill; measure only original
    # visible pixels afterward, so dilation does not inflate the measured silhouette.
    pixels = Image.fromarray(np.uint8(alpha > 16) * 255)
    # Whole-clip medians tolerate transient FX contact after gap joining. Single
    # rendered frames must not bridge a nearby bubble into the character; copy
    # the unfiltered buffer so Pillow floodfill has writable pixels in that mode.
    joined = pixels.filter(ImageFilter.MaxFilter(3)) if join_gaps else pixels.copy()
    candidates = np.argwhere(np.asarray(joined)[80:145, 145:175] > 0)
    assert len(candidates), 'No character at the shared source spine'
    y, x = min(candidates, key=lambda p: (p[0] - 30)**2 + (p[1] - 15)**2)
    ImageDraw.floodfill(joined, (int(x + 145), int(y + 80)), 128)
    return (np.asarray(joined) == 128) & (alpha > 16)


def measure_subject(image):
    mask = subject_mask(image)
    rgba = np.asarray(image).astype(np.float64)
    y, x = np.where(mask)
    # Blue hair/tail/clothing is a second material proxy: neutral bubbles, text,
    # gold props and red hearts cannot inflate it. This is not total image alpha.
    blue = mask & (rgba[:, :, 2] > 45) & (rgba[:, :, 2] > rgba[:, :, 0] * 1.12) & (rgba[:, :, 2] > rgba[:, :, 1] * 1.03)
    return {'height': int(y.max() + 1 - y.min()),
            'effective_area': float((rgba[:, :, 3] / 255 * mask).sum()),
            'blue_material_area': float((rgba[:, :, 3] / 255 * blue).sum()),
            'bounds': [int(x.min()), int(y.min()), int(x.max() + 1), int(y.max() + 1)]}
