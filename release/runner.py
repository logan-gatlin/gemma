import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import zipfile

parts = json.loads(Path("release/parts.json").read_text())
windows = sys.platform == "win32"
bin = Path("target/bin").resolve()
bin.mkdir(parents=True, exist_ok=True)
Path("target/report").mkdir(exist_ok=True)


def fetch(part):
    path = bin.parent / part["url"].split("/")[-1]
    subprocess.run(["curl", "-fsSL", "--retry", "3", part["url"], "-o", path], check=True)
    if hashlib.sha256(path.read_bytes()).hexdigest() != part["sha256"]:
        raise RuntimeError(f"Wrong checksum for {path.name}")
    return path


archive = fetch(parts["tools"]["bun for Windows"] if windows else parts["apple"]["bun"])
bun = bin / ("bun.exe" if windows else "bun")
with zipfile.ZipFile(archive) as files:
    entry, = [path for path in files.namelist() if path.endswith("/" + bun.name)]
    with files.open(entry) as source, bun.open("wb") as dest:
        shutil.copyfileobj(source, dest)
bun.chmod(0o755)
with open(os.environ["GITHUB_PATH"], "a") as path:
    print(bin, file=path)
with open(os.environ["GITHUB_ENV"], "a") as env:
    print(f"GEMMA_BUN_ARCHIVE={archive}", file=env)
    if windows:
        print(f"GEMMA_CRT={fetch(parts['runtime'])}", file=env)
subprocess.run([bun, "install", "--frozen-lockfile", "--ignore-scripts"], check=True)
