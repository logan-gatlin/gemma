import sys

import numpy
from PIL import Image, ImageFilter

source, target, tiles = sys.argv[1:]
picture = Image.open(source).convert("RGB")
pixels = numpy.asarray(picture).astype("float32")
paper = numpy.median(pixels[:40].reshape(-1, 3), axis=0)
share = (pixels @ paper) / (paper @ paper)
strange = numpy.abs(pixels - share[..., None] * paper).max(axis=2)
blue = (strange < 22) & (share < 1.6)

small = Image.fromarray((blue * 255).astype("uint8")).resize((picture.width // 4, picture.height // 4), Image.BOX)
wide = small.filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.MinFilter(5))
open_ground = numpy.asarray(wide) > 127
reached = numpy.zeros_like(open_ground)
reached[[0, -1]] = open_ground[[0, -1]]
reached[:, [0, -1]] = open_ground[:, [0, -1]]


def swept(line, ground):
    hit = numpy.where(line, numpy.arange(line.shape[1])[None], -1)
    wall = numpy.where(ground, -1, numpy.arange(line.shape[1])[None])
    ahead = numpy.maximum.accumulate(hit, 1) > numpy.maximum.accumulate(wall, 1)
    return ahead & ground


count = 0
while count != (count := int(reached.sum())):
    for _ in range(2):
        reached = swept(reached, open_ground) | swept(reached[:, ::-1], open_ground[:, ::-1])[:, ::-1]
        reached, open_ground = reached.T, open_ground.T
ground = Image.fromarray((reached * 255).astype("uint8")).filter(ImageFilter.MaxFilter(3)).resize(picture.size, Image.NEAREST)
ground = numpy.asarray(ground) > 127

dark = numpy.clip((0.88 - share) / 0.88, 0, 1)
near = numpy.clip((strange - 18) / 14, 0, 1)
light = numpy.clip((share - 1.55) / 0.3, 0, 1)
kept = numpy.maximum(near, light)
alpha = numpy.where(ground, kept + (1 - kept) * dark, 1)
tone = numpy.where((ground & (alpha > 0))[..., None], pixels * (kept / numpy.maximum(alpha, 1e-3))[..., None], pixels)
tone[alpha == 0] = 0
sheet = Image.fromarray(numpy.dstack([tone, alpha * 255]).round().clip(0, 255).astype("uint8"))
sheet.save(target)
for y in range(0, sheet.height, 1024):
    for x in range(0, sheet.width, 1024):
        sheet.crop((x, y, min(x + 1026, sheet.width), min(y + 1026, sheet.height))).save(f"{tiles}/{y // 1024}-{x // 1024}.png")
