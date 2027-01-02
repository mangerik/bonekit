"""look.py <before> <now>, without the bar of Windows with its clock: how much the pictures of the two versions differ, and both beside each other, with what differs in red."""
import glob, sys
from PIL import Image, ImageChops
a, b = sys.argv[1:]
for f in sorted(glob.glob(f'out/{a}-*-[1sm]*.png')):
    n = f.split(f'{a}-', 1)[1]; x, y = Image.open(f).convert('RGB'), Image.open(f'out/{b}-{n}').convert('RGB'); x, y = [p.crop((0, 0, p.width, p.height - 50)) for p in (x, y)]; d = ImageChops.difference(x, y).convert('L')
    h = d.histogram(); some = sum(h[3:]); much = sum(h[40:]); print(f'LOOK {n}: {100 * some / (x.width * x.height):.3f} % differ, {100 * much / (x.width * x.height):.3f} % clearly, at {d.point(lambda v: 255 * (v > 40)).getbbox()}')
    red = y.copy(); red.paste((255, 0, 0), mask=d.point(lambda v: 255 * (v > 24))); all_ = Image.new('RGB', (x.width * 3, x.height))
    for i, p in enumerate((x, y, red)): all_.paste(p, (i * x.width, 0))
    all_.save(f'out/pair-{n}')
