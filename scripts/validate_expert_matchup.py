#!/usr/bin/env python3
"""Independently replay the small Expert/legacy matchup transcript."""
import argparse
from collections import Counter
import json
from pathlib import Path
import unittest

from uat_v14_37 import digest, host_info, require, source_identity

N = 15
FIXTURES = [
    ("Free", [112, 113, 127, 97]),
    ("Blocked", [112, 128, 111, 98]),
    ("Exact", [112, 114, 142, 126]),
]
CAP = 60


def at(board, x, y):
    return board[y * N + x] if 0 <= x < N and 0 <= y < N else None


def wins(board, p, side, rule):
    x, y = p % N, p // N
    for dx, dy in ((1, 0), (0, 1), (1, 1), (1, -1)):
        lo = hi = 0
        while at(board, x + (lo - 1) * dx, y + (lo - 1) * dy) == side:
            lo -= 1
        while at(board, x + (hi + 1) * dx, y + (hi + 1) * dy) == side:
            hi += 1
        count = hi - lo + 1
        blocked = (
            at(board, x + (lo - 1) * dx, y + (lo - 1) * dy) == 3 - side
            and at(board, x + (hi + 1) * dx, y + (hi + 1) * dy) == 3 - side
        )
        if rule == "Free" and count >= 5:
            return True
        if rule == "Exact" and count == 5:
            return True
        if rule == "Blocked" and count == 5 and not blocked:
            return True
    return False


def replay(moves, rule):
    board = [0] * (N * N)
    winner = None
    for i, p in enumerate(moves):
        require(winner is None, "Move after a win")
        require(type(p) is int and 0 <= p < N * N, "Invalid move")
        require(board[p] == 0, "Occupied move")
        side = i % 2 + 1
        board[p] = side
        if wins(board, p, side, rule):
            winner = side
    return winner


def validate(records):
    require(len(records) == len(FIXTURES) * 2 + 1, "Wrong record count")
    seen = set()
    counts = Counter()
    summary = records[-1]
    for row in records[:-1]:
        require(row["kind"] == "game", "Expected game record")
        fixture = row["fixture"]
        side = row["expert_side"]
        require(type(fixture) is int and 0 <= fixture < len(FIXTURES), "Unknown fixture")
        require(type(side) is int and side in (1, 2), "Invalid expert side")
        key = (fixture, side)
        require(key not in seen, "Duplicate color pair")
        seen.add(key)
        rule, opening = FIXTURES[fixture]
        require(row["rule"] == rule and row["opening"] == opening, "Fixture mismatch")
        moves = row["moves"]
        turns = row["turns"]
        require(moves[:len(opening)] == opening, "Opening not preserved")
        require(len(moves) == len(opening) + len(turns), "Transcript length mismatch")
        require(0 < len(turns) <= CAP, "Invalid played ply count")
        require(replay(opening, rule) is None, "Terminal opening")
        winner = replay(moves, rule)
        require(winner == row["winner"], "Winner mismatch")
        if winner is not None:
            expected = "win" if winner == side else "loss"
            stop = "win"
        elif len(moves) == N * N:
            expected, stop = "draw", "full_board"
        else:
            require(len(turns) == CAP, "Premature unfinished game")
            expected, stop = "unfinished", "ply_cap"
        require(row["outcome"] == expected and row["stop"] == stop, "Outcome mismatch")
        counts[expected] += 1
        for i, turn in enumerate(turns, start=len(opening)):
            actor = i % 2 + 1
            require(turn["ply"] == i + 1 and turn["move"] == moves[i], "Turn mismatch")
            require(turn["side"] == actor, "Wrong side")
            require(turn["engine"] == ("expert" if actor == side else "legacy"), "Wrong engine")
            require(type(turn["elapsed_ms"]) is int and turn["elapsed_ms"] >= 0, "Invalid timing")
            d = turn["diagnostics"]
            if actor == side:
                for field, maximum in (
                    ("completed_depth", 13), ("nodes", 200000),
                    ("proof_nodes", 200000), ("tactical_nodes", 200000),
                    ("table_bytes", 8 * 1024 * 1024), ("table_entries", 32768),
                ):
                    require(type(d[field]) is int and 0 <= d[field] <= maximum, "Bad " + field)
                require(d["proof_nodes"] + d["tactical_nodes"] <= d["nodes"], "Node subset mismatch")
            else:
                require(d is None, "Unexpected legacy diagnostics")
    require(seen == {(i, s) for i in range(len(FIXTURES)) for s in (1, 2)}, "Missing color pair")
    require(summary["kind"] == "summary" and summary["games"] == len(seen), "Bad summary")
    require(summary["max_extra_plies"] == CAP and summary["soft_move_budget_secs"] == 12,
            "Unexpected limits")
    require(summary["expert_main_depth_cap"] == 13 and summary["expert_node_cap"] == 200000,
            "Unexpected expert limits")
    require(summary["legacy_level"] == 3 and summary["legacy_node_cap"] == 30000,
            "Unexpected legacy limits")
    for key, expected in (("expert_wins", "win"), ("expert_losses", "loss"),
                          ("draws", "draw"), ("unfinished", "unfinished")):
        require(summary[key] == counts[expected], "Summary count mismatch")
    return summary


class Tests(unittest.TestCase):
    def test_free_win_and_post_win_rejection(self):
        moves = [0, 30, 1, 32, 2, 34, 3, 36, 4]
        self.assertEqual(replay(moves, "Free"), 1)
        with self.assertRaises(ValueError):
            replay(moves + [42], "Free")

    def test_occupied_move(self):
        with self.assertRaises(ValueError):
            replay([112, 112], "Free")

    def test_blocked_and_edge_semantics(self):
        board = [0] * 225
        board[1:6] = [1] * 5
        board[0] = board[6] = 2
        self.assertTrue(wins(board, 3, 1, "Free"))
        self.assertFalse(wins(board, 3, 1, "Blocked"))
        board = [0] * 225
        board[:5] = [1] * 5
        board[5] = 2
        self.assertTrue(wins(board, 2, 1, "Blocked"))

    def test_exact_overline_is_not_win(self):
        board = [0] * 225
        board[:6] = [1] * 6
        self.assertTrue(wins(board, 2, 1, "Free"))
        self.assertFalse(wins(board, 2, 1, "Exact"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("self-test")
    command = sub.add_parser("validate")
    command.add_argument("--input", type=Path, required=True)
    command.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if args.command == "self-test":
        result = unittest.TextTestRunner(verbosity=2).run(
            unittest.defaultTestLoader.loadTestsFromTestCase(Tests))
        return 0 if result.wasSuccessful() else 1
    records = [json.loads(line) for line in args.input.read_text(encoding="utf-8").splitlines()]
    summary = validate(records)
    identity = source_identity()
    require(summary["source_commit"] == identity["source_commit"], "Source mismatch")
    report = {
        **identity,
        "host": host_info(),
        "status": "pass",
        "scope": "Transcript validation, not a strength threshold or target-device UAT",
        "transcript_sha256": digest(args.input),
        "summary": summary,
        "games": [{k: row[k] for k in ("fixture", "rule", "expert_side", "winner",
                                       "outcome", "stop", "elapsed_ms")}
                  for row in records[:-1]],
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    content = json.dumps(report, indent=2, sort_keys=True) + "\n"
    args.out.write_text(content, encoding="utf-8")
    print(content)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
