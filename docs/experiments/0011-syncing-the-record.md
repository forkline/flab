# 11. What does it cost to sync the record?

23 December 2026 · Linux 6.18, ZFS on a Samsung 980 PRO NVMe drive, Git 2.56.1 · Led to [0012](../decisions/0012-record-before-acting.md#what-is-synced-to-the-device)

## Question

A run's events were written, but not synced to the device, so a power cut could lose the last ones. What does syncing cost, for the events that matter and for all of them?

## Setup

- **One sync:** a small program appends to a file and syncs it, 150 times for each case.
- **A whole run:** `build` with two checks, `review`, a question, its answer and a branch, with the scripted engine. Release builds of three runners took turns: no syncs, syncs for the events in [0012](../decisions/0012-record-before-acting.md#what-is-synced-to-the-device), and a sync for every event.
- Other builds used the same computer meanwhile, with a load of about 10 on average.

## Result

One sync:

| | Median | 95% below |
| --- | --- | --- |
| Write 200 bytes without a sync | 0.005 ms | 0.009 ms |
| The same with `fdatasync` | 1.8 ms | 1.9 ms |
| The same with `fsync` | 1.8 ms | 1.9 ms |
| `fdatasync` after 100 kB of new events | 4.2 ms | 4.5 ms |
| A new folder and the folder it's in | 1.9 ms | 3.0 ms |

A whole run, median time:

| | No syncs | Events that matter | Every event |
| --- | --- | --- | --- |
| 76 events, 15 runs each | 81 ms | 151 ms | 487 ms |
| 1,056 events, 5 runs each | 120 ms | 191 ms | 4,734 ms |

- The chosen syncs add about 70 ms to a whole run, however much the engine talks. A real run takes minutes.
- A trace of the system calls showed 18 syncs in such a run, in the intended order: `run.json`, the run folder, the folder it's in, and then the record. The record was synced before a command started and before Git created the branch.
- Syncing every event would make the runner wait for the drive for each word of the engine.

## What follows

- The runner syncs only the events that must last.
- `fdatasync` is enough for the record. It was as fast as `fsync` here, and other file systems may gain from it.

**Not tested:**

- **A real power cut.** The trace shows that Lab asks for the sync at the right moments. It doesn't show that the data survives. That also depends on the file system and the drive.
- Hard disks, network drives, ext4, Btrfs and macOS. A hard disk will be slower.
- The evidence, the working copy and Git's objects. Lab doesn't sync them. In the trace, Git synced only the pack files it made for the new branch.

## Repeat it

The programs were one-off scripts. To see the syncs, run `strace -f -y -T -e trace=fsync,fdatasync,rename` with `lab-runner run start`, and use a folder on a real drive: `/tmp` is often in memory, where a sync costs nothing.

Build each variant in a target folder of its own, and compare the checksums of the programs. Our first comparison was worthless, because Cargo had reused one build for all three.
