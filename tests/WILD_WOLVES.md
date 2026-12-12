# Wild wolf behavior in protocol 29

## Health before taming

Two Java trials with `python3 tests/reference_gameplay.py "$JAR" --tame-wolf survival --wolf-angry` found the egg-spawned wolf's initial health field (index 18) was zero. Both peers then saw eight while the owner remained empty. A bare-handed hit while holding a bone lowered that field to seven and raised the anger bit. Three subsequent bone uses left the wolf wild and the stack intact.

Rust previously sent zero even for an injured wolf until it was tamed. The initial egg snapshot still uses zero. Later snapshots and changes now carry health regardless of ownership. The network regression `wild_wolf_health_follows_the_initial_egg_packet_hit_and_restart` compares the egg packet and both updates on two Survival peers, checks the saved Health tag, and observes seven on a new visitor's first packet after restart. The separate angry-wolf fixture starts with eight and still rejects bones. No graphical client was used.
