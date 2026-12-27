import base64, io, json, sys
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

def joined(font, text):
    names = {name: chr(code) for code, name in font.getBestCmap().items()}
    for lookup in font["GSUB"].table.LookupList.Lookup:
        for table in lookup.SubTable:
            for first, all in getattr(table, "ligatures", {}).items():
                for one in all:
                    if "".join(names.get(name, "\0") for name in [first, *one.Component]) in text: yield one.LigGlyph

made = []
for job in json.load(sys.stdin):
    font, text, weight, more = TTFont(job["font"]), job["text"], job.get("weight"), job.get("more", [])
    options = subset.Options(hinting=False, layout_closure=bool(more), layout_features=["calt", "ccmp", "kern", "liga", "locl", "mark", "mkmk", *more], name_IDs=[], notdef_outline=False, glyph_names=False)
    options.drop_tables += ["DSIG", "MVAR", "STAT", "cvar", "cvt ", "fpgm", "gasp", "meta", "prep"]
    cutter = subset.Subsetter(options)
    cutter.populate(text=text, glyphs=[] if more else joined(font, text)); cutter.subset(font)
    if "fvar" in font: font = instancer.instantiateVariableFont(font, {"wght": tuple(weight) if isinstance(weight, list) else weight})
    body = io.BytesIO()
    font.flavor = "woff2"; font.save(body)
    made.append(base64.b64encode(body.getvalue()).decode())
json.dump(made, sys.stdout)
