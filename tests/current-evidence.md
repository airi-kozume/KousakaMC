# Boat currents and stationary swimmer

Set JAR to the operator's original 1.2.5 server and OUT to a new temporary directory.

```sh
KOUSAKA_QA_CURRENTS="$OUT" cargo test --locked interop_tests::currents
for c in east south diagonal shallow; do
    python3 tests/reference_gameplay.py "$JAR" --boats currents --boat-world "$OUT/$c" --at 4 4 12
done
```

Each run uses two network clients. On the original server, opposite channels of water levels 0 to 7 drove two unpowered boats into their downstream banks. Each wreck released three planks and two sticks. A third boat stayed in still water. In the rotated course the sailor rode one boat without paddling. The motion and both wrecks occurred there too. A stationary simulated player in a fourth moving channel sent no swimming input. The observer continued seeing the player's submitted position. This says nothing about local movement calculations by a graphical client.

The original reported packed horizontal speeds of 220, 543 and 856 during a continuous eastward drift. In the diagonal channel the early paired components included (308, 308), (532, 532) and (749, 749). These fit a net 0.014 impulse per submerged tick before existing drag. The shallow trial showed a horizontal impulse during descent before lift started. Additional height pairs in a rotated course on layer 3 showed the initial horizontal impulse at 3.8989 and none at 3.8991.

Kousaka's two viewers previously saw zero horizontal speed throughout the opposing streams. They now verify both directions, a still control, an unsteered passenger, bank wrecks, dismount, salvage, shallow entry and diagonal acceleration. The implementation covers horizontal gradients. Falling water, currents at vertical drops, interactions between intersecting streams, arbitrary terrain and genuine-client sailing remain unverified.

## Dropped stacks

The course export also contains `diamonds`. Run `python3 tests/reference_gameplay.py "$JAR" --boats item-flow --boat-world "$OUT/diamonds" --at 14 4 12` to observe loose items without boats or swimmers in their path.

Each lane holds a diamond on the bed and falling iron and gold ingots. The iron starts at Y=4.1249 and the gold at Y=4.1251. With water at block layer 3, the iron's lower face enters one tick earlier. Two original-server trials both showed packed initial horizontal velocities of 5 and 3 for iron and gold on the eastward course, with corresponding negative velocities on the westward course. In those samples the iron led by four fixed-point units after 2.1 seconds. The diamond also traveled downstream despite resting on the bed. All three still-water stacks retained their initial horizontal positions.

Two Kousaka clients check downstream travel, the iron's lead, all nine stack counts, the stationary controls and continued travel after a clean restart. This adds horizontal current to dropped item stacks. Experience orbs, player movement, vertical waterfalls and exact client interpolation are outside the comparison.

The initial Windows suite and one isolated repeat failed to find the southbound hull. The client attempted to mount after seeing a chat checkpoint, which sometimes arrived before the first vehicle update. The replay now waits for the specific boat in a spawn-object packet before sending the mount operation. Velocity, debris, still water and dismount assertions are unchanged.
