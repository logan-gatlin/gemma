import json, sys
from fontTools.ttLib import TTFont
from fontTools.pens.recordingPen import DecomposingRecordingPen

font = TTFont(sys.argv[1]); names = font.getBestCmap(); glyphs = font.getGlyphSet(location={"wght": float(sys.argv[4])} if len(sys.argv) > 4 else None); scale = float(sys.argv[3]) / font["head"].unitsPerEm
x, rings = 0, []
for letter in sys.argv[2]:
    pen = DecomposingRecordingPen(glyphs); glyphs[names[ord(letter)]].draw(pen)
    own = []
    for kind, points in pen.value:
        if kind == "moveTo": own.append([points[0]])
        elif kind == "lineTo": own[-1].append(points[0])
        elif kind == "qCurveTo":
            offs = list(points[:-1]); ends = [((a[0] + b[0]) / 2, (a[1] + b[1]) / 2) for a, b in zip(offs, offs[1:])] + [points[-1]]
            for off, end in zip(offs, ends):
                a = own[-1][-1]
                for i in range(1, 9):
                    t = i / 8; own[-1].append(tuple((1 - t) ** 2 * a[k] + 2 * t * (1 - t) * off[k] + t * t * end[k] for k in (0, 1)))
    clean = []
    for ring in own:
        ring = [p for i, p in enumerate(ring) if abs(p[0] - ring[i - 1][0]) + abs(p[1] - ring[i - 1][1]) > 0.5]
        clean.append([[(p[0] + x) * scale, p[1] * scale] for p in ring])
    rings.append(clean); x += glyphs[names[ord(letter)]].width
print(json.dumps({"width": x * scale, "letters": rings}))
