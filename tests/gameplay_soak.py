"""Replay seeded multiplayer construction and loot recovery on the native release server.

Run from any directory with Python 3.9+ and cargo on PATH. Each scenario owns
its disposable worlds. All packet and action traces stay in the printed log directory.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SCENARIOS = (
    "interop_tests::courtyard::seeded_multiplayer_courtyard_mutations",
    "interop_tests::house::build_visit_and_resume_house_seed_12529",
    "interop_tests::pantry::seeded_food_stand_across_three_service_days",
    "interop_tests::survival::a_defeated_player_scatters_nine_stacks_across_the_seam",
)


def build_suite():
    built = subprocess.run(
        ["cargo", "test", "--locked", "--release", "--no-run", "--message-format=json"],
        cwd=ROOT, stdout=subprocess.PIPE, text=True, check=True,
    )
    for line in built.stdout.splitlines():
        artifact = json.loads(line)
        if (artifact.get("reason") == "compiler-artifact"
                and artifact["target"]["name"] == "kousaka-mc"
                and artifact["profile"]["test"] and artifact.get("executable")):
            executable = Path(artifact["executable"])
            break
    else:
        raise RuntimeError("Cargo did not return the KousakaMC test executable")
    listed = subprocess.check_output([executable, "--list"], text=True, cwd=ROOT).splitlines()
    for name in SCENARIOS:
        if f"{name}: test" not in listed:
            raise RuntimeError(f"Missing gameplay scenario {name}")
    return executable


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed", type=int, default=12529, help="unsigned 32-bit starting seed")
    parser.add_argument("--rounds", type=int, default=6, help="number of seeds to exercise")
    parser.add_argument("--logs", type=Path, help="parent for a new directory of packet traces")
    args = parser.parse_args()
    if not 0 <= args.seed <= 0xffffffff or args.rounds <= 0:
        parser.error("use a 32-bit unsigned seed and a positive number of rounds")
    if args.logs:
        args.logs.mkdir(parents=True, exist_ok=True)
    logs = Path(tempfile.mkdtemp(prefix="kousaka-gameplay-", dir=args.logs)).resolve()
    print(f"Gameplay traces in {logs}", flush=True)
    suite = build_suite()
    seed = args.seed
    for _ in range(args.rounds):
        env = dict(os.environ, KOUSAKA_QA_SEED=str(seed), KOUSAKA_QA_TRACE="1")
        for name in SCENARIOS:
            path = logs / f"{seed}-{name.split('::')[-1]}.log"
            with path.open("w", encoding="utf-8") as log:
                print(f"seed {seed}, scenario {name}, fresh temporary flat world", file=log, flush=True)
                result = subprocess.run([suite, name, "--exact", "--nocapture"],
                                        env=env, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)
            if result.returncode:
                print(f"Failure in {name} with seed {seed}. Trace in {path}", file=sys.stderr)
                print(f"Replay with python tests/gameplay_soak.py --seed {seed} --rounds 1", file=sys.stderr)
                return 1
        print(f"Seed {seed} passed all {len(SCENARIOS)} scenarios", flush=True)
        seed = (1664525 * seed + 1013904223) & 0xffffffff
    print(f"{args.rounds * len(SCENARIOS)} multiplayer scenarios passed", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
