# Workbench, clothing and fire charges

Run `python3 tests/reference_gameplay.py "$JAR" FLAG` with a locally supplied
original 1.2.5 server and one of the following flags. These are paired TCP
clients in temporary worlds. No graphical client was used.

* `--bench` accepts four plain sandstone blocks or four chiseled blocks in a
  square for four smooth blocks. Two sandstone slabs in a column give one
  chiseled block. The workbench also returns three fire charges for the
  coal trial in [the replay table](bench.txt). The second client sees each
  result equipped. Mixed sandstone inputs and charcoal remain unverified.
* `--sandstone` places both finishes and mines them with a diamond pick.
  Both Java clients saw damage 1 and 2 on the loose items. Kousaka had
  returned plain sandstone. Its paired test additionally restarts between
  placement and mining across a chunk boundary and compares drop IDs.
* `--fire-spread charge` spends a charge for every click on the top of a
  netherrack block, the same burning space, the solid block, a side and
  the top of TNT. The last action leaves the block in place with fire
  above it at the moment of placement. Kousaka also checks the final
  charge disappears and the saved hotbar remains empty after restart.
  Ignition through portal frames and Creative behavior need separate checks.
* `--outfit-shift` transfers a pumpkin, diamond outfit and iron helmet
  from the hotbar to backpack slots 9 through 14. The client picks each
  one up by its predicted slot and the second player sees the diamond
  pieces only when placed by hand. Each shift-click on worn gear uses
  the first free backpack slot, including slot 9 when freed repeatedly.
  Kousaka already used this ordering.
