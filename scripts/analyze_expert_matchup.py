#!/usr/bin/env python3
"""Extract reproducible tactical regression candidates from validated matchup JSONL.

This is an offline, one-reply diagnostic for Free/Blocked/Exact only.
It does not rate every move, prove deeper losses, train the engine or edit
game data. A loss context without a one-reply witness is not a proven error.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import unittest

from uat_v14_37 import require, source_identity
from validate_expert_matchup import N, validate, wins

RULES = ("Free", "Blocked", "Exact")
MAX_BYTES = 4 * 1024 * 1024


def winning_moves(board, side, rule):
    """All empty cells that win immediately under the diagnostic rules."""
    require(rule in RULES and side in (1, 2), "Unsupported rule or side")
    probe = board.copy()
    result = []
    for p, value in enumerate(board):
        if value == 0:
            probe[p] = side
            if wins(probe, p, side, rule):
                result.append(p)
            probe[p] = 0
    return result


def inspect_position(board, side, rule, chosen):
    """Return a witnessed one-ply category, or None; never mutate board."""
    require(0 <= chosen < N * N and board[chosen] == 0, "Illegal chosen move")
    immediate = winning_moves(board, side, rule)
    if chosen in immediate:
        return None
    after = board.copy()
    after[chosen] = side
    replies = winning_moves(after, 3 - side, rule)
    if immediate:
        return {
            "category": "missed_immediate_win",
            "acceptable_moves": immediate,
            "opponent_winning_replies": replies,
        }
    if not replies:
        return None

    # Exhaustive legal empty-cell alternatives, not just the reply squares:
    # under Blocked a move on the far end can also neutralize a winning run.
    safe = []
    for p, value in enumerate(board):
        if value == 0:
            probe = board.copy()
            probe[p] = side
            if not winning_moves(probe, 3 - side, rule):
                safe.append(p)
    return {
        "category": "avoidable_immediate_loss" if safe else "no_one_ply_defense",
        "acceptable_moves": safe,
        "opponent_winning_replies": replies,
    }


def candidate(row, board, turn, finding):
    rule, side = row["rule"], turn["side"]
    key = hashlib.sha256(
        rule.encode("ascii") + bytes([side]) + bytes(board)
    ).hexdigest()
    return {
        "position_id": key,
        "fixture": row["fixture"],
        "expert_side": row["expert_side"],
        "outcome": row["outcome"],
        "rule": rule,
        "side_to_move": side,
        "ply": turn["ply"],
        "prefix": row["moves"][:turn["ply"] - 1],
        "board": board.copy(),
        "chosen_move": turn["move"],
        **finding,
    }


def collect(records):
    """Consume already validated records, preserve deterministic order."""
    candidates = []
    depths = Counter()
    for row in records[:-1]:
        board = [0] * (N * N)
        for i, p in enumerate(row["opening"]):
            board[p] = i % 2 + 1
        last_expert = None
        last_witness = False
        for turn in row["turns"]:
            if turn["engine"] == "expert":
                depths[turn["diagnostics"]["completed_depth"]] += 1
                last_expert = (board.copy(), turn)
                finding = inspect_position(board, turn["side"], row["rule"], turn["move"])
                last_witness = finding is not None
                if finding:
                    candidates.append(candidate(row, board, turn, finding))
            board[turn["move"]] = turn["side"]
        if row["outcome"] == "loss" and last_expert is not None and not last_witness:
            prior, turn = last_expert
            candidates.append(candidate(row, prior, turn, {
                "category": "loss_context_only",
                "acceptable_moves": [],
                "opponent_winning_replies": [],
            }))
    return {
        "expert_turns": sum(depths.values()),
        "depth_histogram": {str(k): depths[k] for k in sorted(depths)},
        "category_counts": dict(sorted(Counter(
            c["category"] for c in candidates
        ).items())),
        "candidates": candidates,
    }


def check_provenance(report, summary, transcript_hash, expected_source):
    require(re.fullmatch(r"[0-9a-f]{40}", expected_source), "Invalid expected SHA")
    require(report["status"] == "pass", "Validation report did not pass")
    require(report["source_commit"] == summary["source_commit"] == expected_source,
            "Transcript source mismatch")
    require(report["transcript_sha256"] == transcript_hash, "Transcript digest mismatch")
    require(report["summary"] == summary, "Validation summary mismatch")
    require(re.fullmatch(r"[0-9a-f]{64}", report["cargo_lock_sha256"]),
            "Invalid recorded lock digest")


def read_bounded(path):
    with path.open("rb") as stream:
        data = stream.read(MAX_BYTES + 1)
    require(len(data) <= MAX_BYTES, "Input exceeds size limit")
    return data


def analyze(args):
    raw = read_bounded(args.input)
    records = [json.loads(line) for line in raw.decode("utf-8").splitlines()]
    summary = validate(records)
    transcript_hash = hashlib.sha256(raw).hexdigest()
    validation_raw = read_bounded(args.validation)
    report = json.loads(validation_raw)
    check_provenance(report, summary, transcript_hash, args.source_commit)
    identity = source_identity()
    if args.require_current_source:
        require(identity["source_commit"] == args.source_commit, "Analyzer source mismatch")
        require(identity["cargo_lock_sha256"] == report["cargo_lock_sha256"],
                "Lock identity mismatch")
    result = {
        "schema_version": 1,
        "scope": "One-reply witnesses and loss contexts; not deep proof or strength acceptance",
        "source_commit": args.source_commit,
        "cargo_lock_sha256": report["cargo_lock_sha256"],
        "analyzer_identity": identity,
        "transcript_sha256": transcript_hash,
        "validation_sha256": hashlib.sha256(validation_raw).hexdigest(),
        "summary": summary,
        **collect(records),
    }
    require(args.out.resolve() not in (args.input.resolve(), args.validation.resolve()),
            "Output must not replace source evidence")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    # Never overwrite prior analysis; callers choose a fresh output path.
    with args.out.open("x", encoding="utf-8") as stream:
        stream.write(json.dumps(result, indent=2, sort_keys=True) + "\n")
    print(json.dumps({
        "expert_turns": result["expert_turns"],
        "category_counts": result["category_counts"],
        "depth_histogram": result["depth_histogram"],
    }, sort_keys=True))


class Tests(unittest.TestCase):
    def test_missed_win_and_board_unchanged(self):
        board = [0] * 225
        board[1:5] = [1] * 4
        before = board.copy()
        finding = inspect_position(board, 1, "Free", 50)
        self.assertEqual(finding["category"], "missed_immediate_win")
        self.assertEqual(finding["acceptable_moves"], [0, 5])
        self.assertEqual(board, before)
        self.assertIsNone(inspect_position(board, 1, "Free", 5))

    def test_single_defense(self):
        board = [0] * 225
        board[:4] = [2] * 4
        finding = inspect_position(board, 1, "Free", 50)
        self.assertEqual(finding["category"], "avoidable_immediate_loss")
        self.assertEqual(finding["acceptable_moves"], [4])
        self.assertEqual(finding["opponent_winning_replies"], [4])

    def test_no_defense_is_not_missed_defense(self):
        board = [0] * 225
        board[1:5] = [2] * 4
        finding = inspect_position(board, 1, "Free", 50)
        self.assertEqual(finding["category"], "no_one_ply_defense")
        self.assertEqual(finding["acceptable_moves"], [])

    def test_blocked_far_end_defense(self):
        board = [0] * 225
        board[0] = 1
        board[1:5] = [2] * 4
        finding = inspect_position(board, 1, "Blocked", 50)
        self.assertEqual(finding["acceptable_moves"], [5, 6])

    def test_exact_overline_not_immediate_win(self):
        board = [0] * 225
        for p in [0, 1, 2, 4, 5]:
            board[p] = 2
        self.assertNotIn(3, winning_moves(board, 2, "Exact"))

    def test_unsupported_rule_rejected(self):
        with self.assertRaises(ValueError):
            winning_moves([0] * 225, 1, "Renju")

    def test_collect_preserves_prefix_and_depth(self):
        moves = [0, 30, 1, 32, 2, 34, 3, 36, 4]
        row = {
            "fixture": 0, "rule": "Free", "expert_side": 2,
            "outcome": "loss", "opening": moves[:4], "moves": moves,
            "turns": [
                {"ply": i + 1, "side": i % 2 + 1,
                 "engine": "expert" if i % 2 else "legacy",
                 "move": moves[i], "diagnostics": {"completed_depth": 9}}
                for i in range(4, len(moves))
            ],
        }
        result = collect([row, {}])
        self.assertEqual(result["expert_turns"], 2)
        self.assertEqual(result["depth_histogram"], {"9": 2})
        self.assertEqual(result["category_counts"], {"avoidable_immediate_loss": 1})
        item = result["candidates"][0]
        self.assertEqual(item["prefix"], moves[:7])
        self.assertEqual(item["acceptable_moves"], [4])
        self.assertEqual(item["chosen_move"], 36)

    def test_provenance_rejects_digest_and_source_mismatch(self):
        sha = "a" * 40
        digest = "b" * 64
        summary = {"source_commit": sha}
        report = {"status": "pass", "source_commit": sha,
                  "transcript_sha256": digest, "summary": summary,
                  "cargo_lock_sha256": "c" * 64}
        check_provenance(report, summary, digest, sha)
        with self.assertRaises(ValueError):
            check_provenance(report, summary, "d" * 64, sha)
        with self.assertRaises(ValueError):
            check_provenance(report, summary, digest, "e" * 40)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("self-test")
    command = sub.add_parser("analyze")
    command.add_argument("--input", type=Path, required=True)
    command.add_argument("--validation", type=Path, required=True)
    command.add_argument("--source-commit", required=True)
    command.add_argument("--require-current-source", action="store_true")
    command.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if args.command == "self-test":
        result = unittest.TextTestRunner(verbosity=2).run(
            unittest.defaultTestLoader.loadTestsFromTestCase(Tests))
        return 0 if result.wasSuccessful() else 1
    analyze(args)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
