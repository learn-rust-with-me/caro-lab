#!/usr/bin/env python3
"""Offline Free-rule VCF root audit. Unrefuted never means safe.

All legal root moves are considered; recursive attacks must create immediate
winning threats. A positive certificate is checked by a separate geometric
oracle. No live-game writes, engine calls, or automatic tuning.
"""
import argparse
import hashlib
import json
from functools import lru_cache
from pathlib import Path
import re
import unittest

N = 15
FULL = (1 << (N * N)) - 1
DIRS = ((1, 0), (0, 1), (1, 1), (1, -1))
ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / "crates/caro-engine/src/expert/fixtures/free_loss_36ec72d.json"
WINDOWS = tuple(
    sum(1 << ((y + i * dy) * N + x + i * dx) for i in range(5))
    for y in range(N) for x in range(N) for dx, dy in DIRS
    if 0 <= x + 4 * dx < N and 0 <= y + 4 * dy < N
)


def require(ok, message):
    if not ok:
        raise ValueError(message)


def bits(value):
    while value:
        bit = value & -value
        yield bit
        value ^= bit


def cells(value):
    return [bit.bit_length() - 1 for bit in bits(value)]


def geometric_win(own, p):
    """Independent directional oracle, with p already occupied by own."""
    x, y = p % N, p // N
    for dx, dy in DIRS:
        count = 1
        for sign in (-1, 1):
            xx, yy = x + dx * sign, y + dy * sign
            while 0 <= xx < N and 0 <= yy < N and own & (1 << (yy * N + xx)):
                count += 1
                xx, yy = xx + dx * sign, yy + dy * sign
        if count >= 5:
            return True
    return False


def geometric_wins(own, other):
    return [p for p in cells(FULL & ~(own | other))
            if geometric_win(own | (1 << p), p)]


class Audit:
    def __init__(self, node_limit=100_000):
        self.nodes = 0
        self.node_limit = node_limit
        self.wins = lru_cache(maxsize=100_000)(self._wins)
        self.forcing = lru_cache(maxsize=100_000)(self._forcing)
        self.proof = lru_cache(maxsize=100_000)(self._proof)

    @staticmethod
    def _wins(own, other):
        out = 0
        for window in WINDOWS:
            if not window & other and (window & own).bit_count() == 4:
                out |= window & ~own
        return out

    @staticmethod
    def _forcing(own, other):
        out = 0
        for window in WINDOWS:
            if not window & other and (window & own).bit_count() == 3:
                out |= window & ~own
        return out

    def _proof(self, own, other, remaining):
        self.nodes += 1
        require(self.nodes <= self.node_limit, "Node limit exhausted; audit incomplete")
        immediate = self.wins(own, other)
        if immediate:
            return ("win", cells(immediate)[0])
        if remaining < 3:
            return None
        for bit in bits(self.forcing(own, other)):
            p = bit.bit_length() - 1
            new = own | bit
            if self.wins(other, new):
                continue  # A counterwin defeats the proposed forcing attack.
            replies = self.wins(new, other)
            if replies.bit_count() >= 2:
                return ("double", p, tuple(cells(replies)))
            if replies:
                tail = self.proof(new, other | replies, remaining - 2)
                if tail is not None:
                    return ("force", p, replies.bit_length() - 1, tail)
        return None

    def root(self, attacker, defender, remaining):
        refuted, unknown, wins = {}, [], []
        for p in cells(FULL & ~(attacker | defender)):
            new = defender | (1 << p)
            if geometric_win(new, p):
                wins.append(p)
                continue
            proof = self.proof(attacker, new, remaining)
            if proof is None:
                unknown.append(p)
            else:
                require(check_certificate(attacker, new, remaining, proof),
                        "Independent certificate check failed")
                refuted[str(p)] = proof
        return {"legal": len(refuted) + len(unknown) + len(wins),
                "refuted": len(refuted), "unrefuted": unknown,
                "immediate_wins": wins, "certificates": refuted}


def check_certificate(own, other, remaining, proof):
    """Check witnesses without using the five-window search implementation."""
    if remaining < 1:
        return False
    kind, p = proof[:2]
    if not 0 <= p < N * N or (own | other) & (1 << p):
        return False
    new = own | (1 << p)
    if kind == "win":
        return len(proof) == 2 and geometric_win(new, p)
    if remaining < 3 or geometric_win(new, p) or geometric_wins(other, new):
        return False
    replies = geometric_wins(new, other)
    # In Free, a non-winning defensive stone can remove a winning square
    # only by occupying it. Two distinct squares cannot both be occupied.
    if kind == "double":
        return len(proof) == 3 and len(replies) >= 2 and list(proof[2]) == replies
    if kind == "force":
        return (len(proof) == 4 and replies == [proof[2]]
                and check_certificate(new, other | (1 << proof[2]),
                                      remaining - 2, proof[3]))
    return False


def load_fixture(path):
    with path.open("rb") as stream:
        raw = stream.read(65_537)
    require(len(raw) <= 65_536, "Fixture too large")
    record = json.loads(raw)
    require(record["schema_version"] == 1 and record["rule"] == "Free", "Free fixture required")
    require(re.fullmatch(r"[0-9a-f]{40}", record["source_commit"]), "Bad source SHA")
    require(record["expert_side"] in (1, 2) and record["winner"] == 3 - record["expert_side"],
            "Expected an Expert loss")
    moves = record["moves"]
    require(isinstance(moves, list) and 1 <= len(moves) <= N * N, "Invalid transcript length")
    board = [0, 0]
    for i, p in enumerate(moves):
        require(type(p) is int and 0 <= p < N * N, "Invalid move")
        require(not (board[0] | board[1]) & (1 << p), "Duplicate move")
        board[i % 2] |= 1 << p
        won = geometric_win(board[i % 2], p)
        require(won == (i + 1 == len(moves)), "Invalid terminal move")
    require((len(moves) - 1) % 2 + 1 == record["winner"], "Wrong winner")
    return record, hashlib.sha256(raw).hexdigest()


def analyze(record, remaining, start, end):
    audit = Audit()
    board = [0, 0]
    rows = []
    expert = record["expert_side"]
    for i, p in enumerate(record["moves"]):
        ply = i + 1
        side = i % 2 + 1
        if side == expert and start <= ply <= end:
            result = audit.root(board[2 - expert], board[expert - 1], remaining)
            status = ("refuted" if str(p) in result["certificates"] else
                      "immediate_win" if p in result["immediate_wins"] else "unrefuted")
            rows.append({"ply": ply, "chosen": p, "chosen_status": status, **result})
        board[i % 2] |= 1 << p
    require(rows, "No Expert turn in requested interval")
    return rows, audit.nodes


class Tests(unittest.TestCase):
    def test_free_overline_and_two_ends(self):
        audit = Audit()
        own = sum(1 << p for p in (1, 2, 3, 4))
        self.assertEqual(cells(audit.wins(own, 0)), [0, 5])
        self.assertEqual(geometric_wins(own, 0), [0, 5])
        own |= 1 << 6
        self.assertTrue(geometric_win(own | (1 << 5), 5))

    def test_counterwin_rejects_double(self):
        own = sum(1 << p for p in (1, 2, 3))
        other = sum(1 << p for p in (30, 31, 32, 33))
        self.assertIsNone(Audit().proof(own, other, 3))
        self.assertFalse(check_certificate(own, other, 3, ("double", 4, (0, 5))))

    def test_positive_and_horizon(self):
        own = sum(1 << p for p in (1, 2, 3))
        audit = Audit()
        self.assertIsNone(audit.proof(own, 0, 1))
        proof = audit.proof(own, 0, 3)
        self.assertIsNotNone(proof)
        self.assertTrue(check_certificate(own, 0, 3, proof))
        self.assertFalse(check_certificate(own, 0, 1, proof))

    def test_node_limit_is_not_unrefuted(self):
        with self.assertRaises(ValueError):
            Audit(0).proof(0, 0, 3)

    def test_archive_all_root_moves_and_prior_alternatives(self):
        record, _ = load_fixture(FIXTURE)
        rows, _ = analyze(record, 5, 46, 48)
        self.assertEqual([(r["ply"], r["legal"], r["refuted"], r["unrefuted"])
                          for r in rows], [(46, 180, 178, [188, 204]), (48, 178, 178, [])])
        self.assertEqual(rows[0]["chosen_status"], "unrefuted")
        self.assertEqual(rows[1]["chosen_status"], "refuted")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=("self-test", "analyze"))
    parser.add_argument("--fixture", type=Path, default=FIXTURE)
    parser.add_argument("--plies", type=int, choices=(1, 3, 5, 7, 9), default=7)
    parser.add_argument("--start", type=int, default=6)
    parser.add_argument("--end", type=int, default=48)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    if args.operation == "self-test":
        return 0 if unittest.TextTestRunner(verbosity=2).run(
            unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful() else 1
    require(args.out is not None and 1 <= args.start <= args.end <= 225, "Invalid output or range")
    record, digest = load_fixture(args.fixture)
    rows, nodes = analyze(record, args.plies, args.start, args.end)
    report = {"schema_version": 1, "scope": "Free only; VCF positive proofs; unrefuted is not safe",
              "historical_source": record["source_commit"], "fixture_sha256": digest,
              "opponent_ply_cap": args.plies, "search_nodes": nodes, "positions": rows}
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("x", encoding="utf-8") as stream:
        json.dump(report, stream, indent=2, sort_keys=True)
        stream.write("\n")
    print(json.dumps({**report, "positions": [{**{k: v for k, v in r.items()
                       if k not in ("certificates", "unrefuted")},
                       "unrefuted_count": len(r["unrefuted"])} for r in rows]}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
