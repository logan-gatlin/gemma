from contextlib import contextmanager
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import time

windows = sys.platform == "win32"
report = Path("target/report").resolve()
root = Path(os.environ["RUNNER_TEMP"]) / "Zoë & Jürgen"
data = Path(os.environ["LOCALAPPDATA"]) if windows else Path.home() / "Library/Application Support"
projects = data / "gemma" / "Zoë & Jürgen"
root.mkdir(parents=True, exist_ok=True)
projects.mkdir(parents=True, exist_ok=True)
os.environ["GEMMA_PROJECTS"] = str(projects)
os.environ["GEMMA_LIBRARY"] = str(root / "Library")
gemma = Path(os.environ["GEMMA"])
shipped = projects / "Shipped"
own = projects / "Own"
mouse = ["pwsh", "-NoProfile", "-File", "release/mouse.ps1"] if windows else ["target/mouse"]


def run(*args, cwd=root):
    print(*args, flush=True)
    subprocess.run(args, check=True, cwd=cwd, timeout=240)


def wait_for(ready, what, child=None):
    until = time.monotonic() + 120
    while not ready():
        if child and child.poll() is not None:
            raise RuntimeError(f"Exited with {child.returncode} before {what}")
        if time.monotonic() > until:
            raise RuntimeError(f"Timed out waiting for {what}")
        time.sleep(0.25)


def saved(file):
    return file.is_file() and file.stat().st_size > 0


def says(file, text):
    try:
        return file.read_text() == text
    except (FileNotFoundError, PermissionError):
        return False


@contextmanager
def open_window(*args):
    child = subprocess.Popen(args, cwd=root, start_new_session=not windows)
    try:
        yield child
        if child.poll() is not None:
            raise RuntimeError(f"Window closed unexpectedly with {child.returncode}")
    finally:
        if child.poll() is None:
            if windows:
                subprocess.run(["taskkill", "/PID", str(child.pid), "/T", "/F"], timeout=15)
            else:
                os.killpg(child.pid, signal.SIGTERM)
            child.wait(timeout=15)


def picture(child, name):
    run(*mouse, str(child.pid), name, cwd=Path.cwd())


def film(path):
    wait_for(lambda: saved(path), path)
    probe = ["ffprobe", "-v", "error", "-show_entries", "stream=codec_type,duration", "-of", "json", path]
    streams = json.loads(subprocess.check_output(probe, timeout=30))["streams"]
    seconds = {item["codec_type"]: float(item["duration"]) for item in streams}
    sound = subprocess.check_output(["ffmpeg", "-nostdin", "-v", "error", "-i", path, "-af",
        "asetnsamples=4800,astats=metadata=1:reset=1,ametadata=print:key=lavfi.astats.Overall.RMS_level:file=-",
        "-f", "null", "-"], timeout=60, text=True)
    peak = max(float(n) for n in re.findall(r"RMS_level=(\S+)", sound))
    print(seconds, peak, "dB")
    if seconds["video"] <= 0.5 or abs(seconds["video"] - seconds["audio"]) >= 0.1 or not peak > -40:
        raise RuntimeError("Saved film has missing, silent or mismatched sound")


def check_project():
    shutil.copytree("release/projects/Shipped", shipped)
    (shipped / "assets").mkdir()
    (shipped / "images").mkdir()
    for item in ("libraries/graphics/demos/clip.webm", "libraries/sound/demos/beat.flac", "tests/models/house.obj", "tests/models/house.mtl"):
        shutil.copy(item, shipped / "assets")
    shutil.copy("tests/images/cutout.png", shipped / "images")
    with open_window(gemma) as child:
        time.sleep(6)
        picture(child, "start")
        try:
            for file in ["level.json", "render.png", "film.mp4"]:
                wait_for(lambda: saved(shipped / file), file, child)
            film(shipped / "film.mp4")
        finally:
            picture(child, "shipped")


def check_own():
    shutil.copytree("release/projects/Own", own)
    with open_window(gemma, own) as child:
        try:
            for file in ["proof.txt", "tsconfig.json"]:
                wait_for(lambda: saved(own / file), file, child)
            proof = own / "proof.txt"
            (own / "byte.ts").write_text("export const byte = (_part: number) => 871254;\n")
            wait_for(lambda: says(proof, "871254"), "an imported file change", child)
            node = own / "nodes" / "proof.ts"
            node.write_text(node.read_text().replace("String(byte(total))", "String(byte(total) + 1)"))
            wait_for(lambda: says(proof, "871255"), "an edited node", child)
        finally:
            picture(child, "own")
    run("bun", "node_modules/typescript/bin/tsc", "-p", own, cwd=Path.cwd())


def check_knob():
    project = projects / "Knob"
    project.mkdir()
    file = project / "workspace.json"
    dial = {"kind": "@gemma/basics#number", "at": [0, 0], "values": {"value": 17}}
    file.write_text(json.dumps({"view": {"zoom": 1.5, "center": [130, 90]}, "nodes": {"dial": dial}}))
    with open_window(gemma, project) as child:
        time.sleep(6)
        picture(child, "knob")
        wait_for(lambda: json.loads(file.read_text())["nodes"]["dial"]["values"]["value"] != 17, "knob value change", child)
        print(file.read_text())


def check_export():
    run(gemma, "export", shipped, "render", "image", report / "picture.png", "--size", "400x300")
    run(gemma, "export", shipped, "blur", "image", root / "film.mp4", "--frames", "10")
    run(gemma, "export", own, "square", "image", report / "square.png")
    run(gemma, "page", f"{shipped}#render.image", root / "page")


def check_program():
    program = root / ("Own.exe" if windows else "Own")
    (own / "proof.txt").unlink(missing_ok=True)
    run(gemma, "pack", own, program)
    cache = Path(os.environ["LOCALAPPDATA"]) if windows else Path.home() / "Library/Caches"
    shows = cache / "gemma/shows"
    try:
        with open_window(program) as child:
            wait_for(lambda: any(saved(f) for f in shows.rglob("proof.txt")), "standalone program output", child)
    finally:
        faults = data / "gemma/faults.log"
        if faults.is_file():
            print(faults.read_text())


{"shipped": check_project, "own": check_own, "knob": check_knob, "export": check_export, "program": check_program}[sys.argv[1]]()
