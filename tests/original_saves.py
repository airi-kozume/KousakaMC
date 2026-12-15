"""Build local animal and optional player saves via protocol players on an operator-supplied server.

Omit --output for disposable saves. No jar or exported region is distributed.
"""

import argparse
from contextlib import nullcontext
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
TRIALS = {
    "KOUSAKA_ORIGINAL_FAMILY": ("--breed-sheep", "11", "14", "--export-breeding"),
    "KOUSAKA_ORIGINAL_WOLF": ("--tame-wolf", "survival", "--export-pets"),
    "KOUSAKA_ORIGINAL_WOLF_FAMILY": ("--breed-wolves", "same-owner", "--export-pets"),
    "KOUSAKA_ORIGINAL_CAT_FAMILY": ("--breed-cats", "standing", "--export-pets"),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("jar", type=Path)
    parser.add_argument(
        "--output", type=Path, help="retain the generated fixtures in a new directory"
    )
    parser.add_argument(
        "--full", action="store_true", help="also run the standard release suite"
    )
    parser.add_argument(
        "--players", action="store_true", help="also export and test original player records"
    )
    args = parser.parse_args()
    jar = args.jar.resolve(strict=True)
    if args.output:
        args.output.mkdir(parents=True, exist_ok=False)
    with (
        nullcontext(args.output) if args.output else tempfile.TemporaryDirectory()
    ) as folder:
        env = os.environ.copy()
        for key, trial in TRIALS.items():
            dest = Path(folder).resolve() / key.lower()
            print(f"Generating {key} at {dest}", flush=True)
            subprocess.run(
                [
                    sys.executable,
                    ROOT / "tests/reference_gameplay.py",
                    jar,
                    *trial,
                    dest,
                ],
                cwd=ROOT,
                check=True,
            )
            env[key] = str(dest)
        if args.players:
            dest = Path(folder).resolve() / "players"
            subprocess.run(
                [sys.executable, ROOT / "tests/reference_player_nbt.py", jar,
                 "--export-players", dest],
                cwd=ROOT,
                check=True,
            )
            env["KOUSAKA_ORIGINAL_PLAYERS"] = str(dest)
            if not args.full:
                subprocess.run(
                    ["cargo", "test", "--locked", "interop_tests::player_records::"],
                    cwd=ROOT,
                    env=env,
                    check=True,
                )
        selection = (
            ["--release", "--", "--include-ignored"]
            if args.full
            else ["--", "--ignored"]
        )
        subprocess.run(
            ["cargo", "test", "--locked", *selection], cwd=ROOT, env=env, check=True
        )


if __name__ == "__main__":
    main()
