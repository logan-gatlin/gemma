import sys

import numpy
from PIL import Image

VIEW, BAR, SOFT, ROWS = (1920, 1200), 40, 12, (600, 1150, 1800)
DOWN = ((760, 1260), (580, 1260))

folder, name, wide, high, left, top, seam, soft = sys.argv[1], sys.argv[2], *map(int, sys.argv[3:9])
columns = (left + VIEW[0] // 2, left + wide - VIEW[0] // 2)


def ramp(size, start, end, soft=SOFT):
    at = numpy.arange(2 * size) / 2
    into = 1 if start is None else numpy.clip((at - start) / (2 * soft) + 0.5, 0, 1)
    out = 1 if end is None else numpy.clip((end - at) / (2 * soft) + 0.5, 0, 1)
    return numpy.minimum(into, out) * numpy.ones(2 * size)


sheet, share = numpy.zeros((2 * high, 2 * wide, 3)), numpy.zeros((2 * high, 2 * wide, 1))
for column, x in enumerate(columns):
    seams = (None, *DOWN[column], None)
    across = ramp(wide, *((None, seam) if column == 0 else (seam, None)), soft)
    for row, y in enumerate(ROWS):
        shot = numpy.asarray(Image.open(f"{folder}/{name}-{column}-{row}.png").convert("RGB"), dtype=float)
        x0, y0 = 2 * (x - VIEW[0] // 2 - left), 2 * (y - VIEW[1] // 2 - top)
        skip = max(2 * BAR if row else 0, -y0)
        from_x, to_x = max(0, x0), min(2 * wide, x0 + shot.shape[1])
        from_y, to_y = y0 + skip, min(2 * high, y0 + shot.shape[0])
        part = shot[from_y - y0 : to_y - y0, from_x - x0 : to_x - x0]
        weight = (ramp(high, seams[row], seams[row + 1])[from_y:to_y, None] * across[None, from_x:to_x])[..., None]
        sheet[from_y:to_y, from_x:to_x] += part * weight
        share[from_y:to_y, from_x:to_x] += weight
Image.fromarray((sheet / numpy.maximum(share, 1e-6)).round().astype("uint8")).save(f"{folder}/{name}.png")
