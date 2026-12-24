#!/usr/bin/env python3
"""gallery-regression.py — which demos look different after a change?

`dump` renders every demo of both galleries and writes the scene graph of every ECharts demo, once after
the first render and once after each legend action of the scene manifest. Every demo runs in its own
process, so a crash is reported for that demo and does not stop the others. `compare` lists the
differences between two dumps of the same machine.

This compares the port with itself. To compare it with echarts.js use scene-sweep.sh or the capture
scripts. A difference is not wrong by itself: explain it, for example with `scene-diff.py` on the two
scene files, or by looking at both images.

Usage:
  scripts/gallery-regression.py dump build/regression/before      # on the commit before the change
  scripts/gallery-regression.py dump build/regression/after --manifest build/regression/before/manifest.json
  scripts/gallery-regression.py compare build/regression/before build/regression/after

  To find demos that are not deterministic, dump one commit twice and compare. Pass the second dump as
  `--noise` to have them marked.

Do not commit the output, `build/` is ignored by git. `compare` needs Pillow to measure images; without
it, it reports every image whose bytes differ. Exit status: 0 no difference, 1 differences or crashes.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GALLERIES = {"echarts": "EChartsDemoGallery", "zrender": "DemoGallery"}
TIMEOUT = 120
# Dictionary order must not differ between two runs.
ENV = dict(os.environ, SWIFT_DETERMINISTIC_HASHING="1")


def output(*command):
    return subprocess.run(command, check=True, text=True, stdout=subprocess.PIPE, env=ENV).stdout


def build():
    for product in GALLERIES.values():
        subprocess.run(["swift", "build", "--package-path", str(ROOT / "Examples/PainterGallery"), "--product", product], check=True)
    return Path(output("swift", "build", "--package-path", str(ROOT / "Examples/PainterGallery"), "--show-bin-path").strip())


def run(job):
    label, command = job
    try:
        code = subprocess.run(command, env=ENV, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                              timeout=TIMEOUT).returncode
    except subprocess.TimeoutExpired:
        code = "timeout"
    return label, code


def dump(args):
    out = args.out.resolve()
    if out.exists() and any(out.iterdir()):
        sys.exit(f"{out} is not empty")
    bin_dir = args.bin_dir.resolve() if args.bin_dir else build()
    only = re.compile(args.only)
    jobs = []

    for kind, product in GALLERIES.items():
        (out / "render" / kind).mkdir(parents=True)
        for line in output(bin_dir / product, "--list").splitlines():
            name = line.split("\t")[0]
            if "native:no" not in line.split("\t") and only.search(name):
                jobs.append((f"render/{kind}/{name}",
                             [bin_dir / product, "--render", name, out / "render" / kind / f"{name}.png"]))

    manifest = out / "manifest.json"
    if args.manifest:
        shutil.copyfile(args.manifest, manifest)
    else:
        output(bin_dir / GALLERIES["echarts"], "--scene-manifest", manifest)
    (out / "scene").mkdir()
    for name, actions in sorted(json.loads(manifest.read_text()).items()):
        if not only.search(name):
            continue
        for slot, action in enumerate([None] + actions):
            label = f"{name}##{slot}"
            command = [bin_dir / GALLERIES["echarts"], "--scene-native", name, out / "scene" / f"{label}.json"]
            if action is not None:
                command.append(json.dumps(action, sort_keys=True))
            jobs.append((f"scene/{label}", command))

    with ThreadPoolExecutor(args.jobs) as pool:
        failed = [(label, code) for label, code in pool.map(run, jobs) if code != 0]
    (out / "failed.txt").write_text("".join(f"{label}\t{code}\n" for label, code in failed))
    print(f"{out}: {len(jobs)} dumps, {len(failed)} failed")
    for label, code in failed:
        print(f"  {label}  exit status {code}")
    return 1 if failed else 0


def changed_pixels(a, b):
    """Share of the pixels that differ visibly; None if the images can not be compared."""
    try:
        from PIL import Image, ImageChops
    except ImportError:
        return None
    x, y = Image.open(a).convert("RGBA"), Image.open(b).convert("RGBA")
    if x.size != y.size:
        return 1.0
    bands = ImageChops.difference(x, y).split()
    largest = bands[0]
    for band in bands[1:]:
        largest = ImageChops.lighter(largest, band)
    histogram = largest.histogram()
    return sum(histogram[9:]) / sum(histogram)


def difference(pair):
    """None, or a short text that says how the two files differ."""
    before, after = pair
    if not after.exists():
        return "missing"
    if not before.exists():
        return "new"
    if before.read_bytes() == after.read_bytes():
        return None
    if before.suffix != ".png":
        return "changed"
    share = changed_pixels(before, after)
    return "changed" if share is None else f"{share:.3%} of the pixels"


def differences(before, after):
    names = sorted({str(path.relative_to(root)) for root in (before, after)
                    for kind in ("render", "scene") for path in (root / kind).rglob("*") if path.is_file()})
    with ProcessPoolExecutor() as pool:
        found = pool.map(difference, [(before / name, after / name) for name in names], chunksize=16)
        return len(names), {name: text for name, text in zip(names, found) if text}


def compare(args):
    for root in (args.before, args.after, args.noise):
        if root and not (root / "render").is_dir():
            sys.exit(f"{root} is not a dump")
    noise = differences(args.before, args.noise)[1] if args.noise else {}
    count, found = differences(args.before, args.after)
    for name, text in found.items():
        print(f"{text:>24}  {name}" + ("   [not deterministic]" if name in noise else ""))
    failed = (args.after / "failed.txt").read_text()
    print(f"{count} files compared, {len(found)} differ, {len(set(found) - set(noise))} beyond the noise")
    if failed:
        print("failed in the second dump:\n" + failed, end="")
    return 1 if set(found) - set(noise) or failed else 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    p = commands.add_parser("dump", help="render all demos and write their scene graphs")
    p.add_argument("out", type=Path)
    p.add_argument("--bin-dir", type=Path, help="directory of the gallery executables; default: build them")
    p.add_argument("--manifest", type=Path, help="use the actions of an earlier dump instead of deriving them")
    p.add_argument("--only", default="", help="regular expression for demo names")
    p.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 2) // 2))
    p.set_defaults(run=dump)
    p = commands.add_parser("compare", help="list the differences between two dumps")
    p.add_argument("before", type=Path)
    p.add_argument("after", type=Path)
    p.add_argument("--noise", type=Path, help="a second dump of the first commit")
    p.set_defaults(run=compare)
    args = parser.parse_args()
    sys.exit(args.run(args))


if __name__ == "__main__":
    main()
