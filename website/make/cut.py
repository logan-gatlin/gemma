import json, os, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from PIL import Image
import numpy as np

shots, out, *names = sys.argv[1:]
states = json.load(open(os.path.join(os.path.dirname(__file__), "states.json")))


def cut(name):
    picture = Image.open(f"{shots}/{name}.{states[name]}.png" if name in states else f"{shots}/{name}.png").convert("RGB")
    light = np.asarray(picture).mean(2)
    across = np.where(light[46] > 150)[0]
    down = np.where(light[:, across[-1] - 59] > 100)[0]
    return picture.crop((across[0], down[0], across[-1] + 1, down[-1] + 5))


def save(picture, name, quality):
    raw = f"{shots}/{name}.cut.png"
    picture.save(raw)
    subprocess.run(["avifenc", "-d", "8", "-q", str(quality), "-s", "4", "-j", "1", raw, f"{out}/{name}.avif"], check=True, capture_output=True)
    os.remove(raw)


def make(name):
    large = cut(name)
    small = large.resize((round(large.width * 0.64), round(large.height * 0.64)), Image.LANCZOS)
    save(large, f"{name}-large", 60)
    save(small, name, 62)
    return name, [large.width // 2, large.height // 2, large.width, large.height]


with ThreadPoolExecutor(8) as pool:
    print(json.dumps(dict(pool.map(make, names))))
