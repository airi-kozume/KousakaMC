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


VILLAGES = (
    "interop_tests::overworld::access::two_residents_make_room_behind_the_cottage_door",
    "interop_tests::overworld::access::two_residents_make_room_in_the_extended_south_lane",
    "interop_tests::overworld::settlement::long_lane_neighbors_walk_past_a_second_field_and_two_more_homes",
    "interop_tests::overworld::access::night_on_mirrored_cottage_roads",
    "interop_tests::overworld::access::night_at_the_chapel_and_library",
    "interop_tests::overworld::access::night_on_the_smithy_approach",
    "interop_tests::overworld::access::night_at_the_second_library_and_butcher",
    "interop_tests::overworld::access::night_at_the_south_cottage_and_butcher",
    "interop_tests::overworld::settlement::two_librarians_work_on_opposite_sides_of_a_mirrored_village_after_restart",
    "interop_tests::overworld::irrigation::generated_wheat_draws_water_across_chunks_and_can_be_replanted_after_reload",
    "interop_tests::village_patrol::guards_recognize_a_top_half_four_below_but_not_a_base_four_above",
    "interop_tests::village_waves::lighting_border_zombie_only_reaches_the_observer_in_range",
    "interop_tests::village_shelter::two_observers_track_one_block_steps_to_shelter",
    "interop_tests::village_shelter::plains_villagers_venture_out_and_return_during_daytime_rain",
    "interop_tests::overworld::settlement::two_neighbors_climb_a_gravel_approach_across_a_generation_cell",
    "interop_tests::village_shelter::two_neighbors_watch_courtyard_detours_at_night",
    "interop_tests::trains::village::seated_residents_leave_their_doors_closed_at_night",
    "interop_tests::trains::village::mounted_residents_still_count_toward_the_defender_population",
    "interop_tests::village_waves::village_observers_above_the_roofs_and_near_the_radius",
    "interop_tests::overworld::settlement::two_neighbors_leave_the_library_harvest_and_revisit_all_five_professions",
    "interop_tests::village_families::villagers_have_a_child_after_the_ninth_house_and_keep_cooldowns",
    "interop_tests::village_shelter::eight_keepers_watch_villagers_head_indoors_at_dusk",
    "interop_tests::village_shelter::rain_sends_desert_villagers_indoors_in_daylight",
    "interop_tests::village_guardians::shelter_last_wooden_door_to_gain_one_wild_guardian",
    "interop_tests::village_defense::natural_guard_identifies_punch_throw_and_lethal_blow",
    "interop_tests::village_patrol::golems_of_both_origins_walk_back_to_an_occupied_home",
    "interop_tests::village_waves::a_bright_siege_crosses_a_chunk_seam_and_survivors_reload",
    "interop_tests::roses::wild_guard_displays_a_rose_to_an_adult_for_twenty_seconds",
)


def build_suite(names):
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
    for name in names:
        if f"{name}: test" not in listed:
            raise RuntimeError(f"Missing gameplay scenario {name}")
    return executable


def play(suite, name, logs, seed=None):
    label = "village" if seed is None else f"seed-{seed}"
    path = logs / f"{label}-{name.split('::')[-1]}.log"
    env = dict(os.environ, KOUSAKA_QA_TRACE="1")
    env.pop("KOUSAKA_QA_SEED", None)
    if seed is not None:
        env["KOUSAKA_QA_SEED"] = str(seed)
    with path.open("w", encoding="utf-8") as log:
        print(f"{label}, scenario {name}", file=log, flush=True)
        result = subprocess.run([suite, name, "--exact", "--nocapture"],
                                env=env, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)
    with path.open("rb") as log:
        passed = any(line.startswith(b"test result: ok. 1 passed; 0 failed; 0 ignored;") for line in log)
    if result.returncode or not passed:
        print(f"Failure in {name} ({label}). Trace in {path}", file=sys.stderr)
        prefix = "" if seed is None else f"KOUSAKA_QA_SEED={seed} "
        print(f"Replay with {prefix}cargo test --locked --release {name} -- --exact --nocapture",
              file=sys.stderr)
        return False
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed", type=int, default=12529, help="unsigned 32-bit starting seed")
    parser.add_argument("--rounds", type=int, default=6, help="number of seeds to exercise")
    parser.add_argument("--logs", type=Path, help="parent for a new directory of packet traces")
    parser.add_argument("--villages", action="store_true",
                        help="also exercise fixed village scenarios once per run")
    args = parser.parse_args()
    if not 0 <= args.seed <= 0xffffffff or args.rounds <= 0:
        parser.error("use a 32-bit unsigned seed and a positive number of rounds")
    if args.logs:
        args.logs.mkdir(parents=True, exist_ok=True)
    logs = Path(tempfile.mkdtemp(prefix="kousaka-gameplay-", dir=args.logs)).resolve()
    print(f"Gameplay traces in {logs}", flush=True)
    extra = VILLAGES if args.villages else ()
    suite = build_suite(SCENARIOS + extra)
    for name in extra:
        if not play(suite, name, logs):
            return 1
        print(f"Village scenario passed {name}", flush=True)
    seed = args.seed
    for _ in range(args.rounds):
        for name in SCENARIOS:
            if not play(suite, name, logs, seed):
                return 1
        print(f"Seed {seed} passed all {len(SCENARIOS)} scenarios", flush=True)
        seed = (1664525 * seed + 1013904223) & 0xffffffff
    print(f"{args.rounds * len(SCENARIOS) + len(extra)} multiplayer scenarios passed", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
