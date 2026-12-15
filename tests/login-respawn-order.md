# Login and same-dimension death on protocol 29

Run `python3 tests/reference_login_respawn.py /path/to/server.jar` against a
local original 1.2.5 jar. The harness uses disposable flat worlds with view
distance three and counts packets starting at one. It decodes allocation
and unload flags on `32` and records the coordinates of chunk data in `33`.
The existing `reference_gameplay.py --respawn` test checks the adjacent
`09 0D` pair. This replay includes the packets on either side.

## Login

The first fresh Survival and Creative sessions in their respective worlds
both produced this sequence through the first terrain packet. IDs are hex.

```text
01 06 CA 04 32×49 C9 0D 04 68 67 08 33
```

The single `CA` had bytes `0 0 0 0` in Survival and `1 0 1 1` in Creative.
The landing column was allocated at packet 5. The camera position arrived
at packet 55 and the actual landing column data at packet 60. A Survival
player with a staged position far from world spawn sometimes also received
metadata `28` before health `08`, moving the first column data to packet 61.

## Survival death and respawn

After login protection elapsed, each Survival player sent `/kill`. Neither
`09` nor `0D` arrived during a one-second pause after lethal health.
After the player requested respawn the observed sequence was

```text
32×49 (unload) CA CA 09 0D 04 32×49 (allocate) 68 67 08 33
```

Both abilities packets had four zero bytes. There was no new `06`.
Packet 53 was the camera position, packet 55 allocated its column and
packet 107 carried that column's data. The near player's destination was
among the columns unloaded before respawn. The distant player's destination
was outside the old view. Both received consecutive `09 0D` and returned
to 20 HP in dimension zero.

These observations describe a local synthetic client. Keep Kousaka's
terrain safeguard for graphical clients. Retain shared terrain and send
a missing landing column before releasing the camera. Keep `09 0D`
adjacent on same-dimension respawn. The [respawn camera regression](../COMPATIBILITY.md#respawn-camera)
records why unloading the ground can let the player fall through it.
