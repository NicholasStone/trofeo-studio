"""Make supervisor contact sheets from actual Rust-rendered pixel fixtures."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
import json

root = Path(__file__).resolve().parents[1]
out = root / 'artifacts/pet-motion-pack'
m = json.loads((root / 'studio-assets/pets/dsh/manifest.json').read_text())
font = ImageFont.truetype(str(root / 'studio-assets/fonts/NotoSansSC.ttf'), 16)
small = ImageFont.truetype(str(root / 'studio-assets/fonts/NotoSansSC.ttf'), 13)
sheet = Image.new('RGB', (1280, 6 * 350), '#252a33')
draw = ImageDraw.Draw(sheet)
for i, (a, c) in enumerate(m['clips'].items()):
    x, y = (i % 4) * 320, (i // 4) * 350
    image = Image.open(out / 'pixels' / f'4x4-{a}.png')
    sheet.paste(image, (x, y), image)
    draw.text((x + 6, y + 310), c['name'], font=font, fill='white')
    draw.text((x + 6, y + 332), a, font=small, fill='#b0bdcc')
sheet.save(out / 'contact-all-actions-4x4.png')

sheet = Image.new('RGB', (1120, 7 * 370), '#252a33')
draw = ImageDraw.Draw(sheet)
for row, group in enumerate(m['groups']):
    y = row * 370
    draw.text((8, y + 4), group + ' · ' + m['clips'][group]['name'], font=font, fill='white')
    for col, (size, before) in enumerate([('4x4', True), ('4x4', False), ('mini', True), ('mini', False), ('nano', True), ('nano', False)]):
        x = [0, 320, 640, 800, 960, 1040][col]
        image = Image.open(out / 'pixels' / f'{size}-{group}{"-before" if before else ""}.png')
        sheet.paste(image, (x, y + 40), image)
        draw.text((x + 4, y + 352), size + (' 前' if before else ' 后'), font=small, fill='#b0bdcc')
sheet.save(out / 'comparison-previous-vs-current.png')

# 1:1 screenshots, not CSS-scaled character samples.
sheet = Image.new('RGB', (1040, 370), '#252a33')
draw = ImageDraw.Draw(sheet)
for x, size in [(0, 'nano'), (80, 'mini'), (240, 'normal'), (560, 'large')]:
    image = Image.open(out / 'pixels' / f'{size}-idle.png')
    sheet.paste(image, (x, 28), image)
    draw.text((x + 4, 6), size, font=small, fill='white')
sheet.save(out / 'contact-four-sizes-native-pixels.png')
print('Wrote three contact sheets from actual 4x4 / four-size rendered PNGs.')
