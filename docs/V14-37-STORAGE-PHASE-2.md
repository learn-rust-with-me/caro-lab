# V14.37 — Worker checkpoint and mid-match recovery

- Each match has a bounded append-only checkpoint: data/checkpoints/workers/<run-id>/<index>.jsonl.
- Header pins engine version, seed, match index, rules and no-center setting.
- Store position and elapsed time after each computed ply, before the coordinator writes its journal.
- Validate legal prefixes, reject moves after a win, reject metadata mismatch and diverging committed prefix.
- Reuse a computed prefix when resuming with one or two workers; when an older durable batch journal is ahead, seed missing checkpoint entries from that journal.
- Only the coordinator records official results in order. Remove a per-match checkpoint after successful journal projection.
- Torn final line is repaired with a retained .torn.bak copy. Invalid complete lines stop recovery; never silently discard them.
- Added five targeted unit tests, including a terminal prefix returned without new search and cancellation.

No new dependencies; version remains 0.14.36 while draft V14.37 is in review.
Checkpoint fsync adds disk I/O per computed move; measure throughput before acceptance.
Cancellation between compute and checkpoint may require recomputing a single move.
A partial corrupt first header stops recovery and requires manual investigation.
This is not yet a full multi-process crash/disk-full test or a hard resource limit.
Dataset cross-validation and backup/restore GUI remain follow-up work.
