#!/usr/bin/env python3
"""Selective Free VCT: one quiet attack, then a VCF for every defense."""
import argparse
from collections import Counter
import json
from pathlib import Path
import unittest

from audit_expert_vcf import (
    Audit, FIXTURE, FULL, N, WINDOWS, bits, cells, check_certificate,
    geometric_win, geometric_wins, load_fixture, require,
)


def quiet_candidates(own, other):
    # Select only moves through an unobstructed five-window with two stones.
    result = 0
    for window in WINDOWS:
        if not window & other and (window & own).bit_count() == 2:
            result |= window & ~own
    return result


def verify_quiet(own, other, remaining, cert):
    """Check an explicit AND node independently of the search ordering."""
    if remaining < 5 or cert[0] != "quiet" or len(cert) != 3:
        return False
    p, replies = cert[1:]
    if not 0 <= p < N * N or (own | other) & (1 << p):
        return False
    new = own | (1 << p)
    if geometric_win(new, p) or geometric_wins(new, other):
        return False
    legal = cells(FULL & ~(new | other))
    if not legal or sorted(q for q, _ in replies) != legal:
        return False
    for q, child in replies:
        defense = other | (1 << q)
        if geometric_win(defense, q):
            return False
        if not check_certificate(new, defense, remaining - 2, child):
            return False
    return True


def search_quiet(own, other, remaining, node_limit):
    """Positive proof only. A budget hit is explicitly unknown."""
    audit = Audit(node_limit)
    tried = 0
    try:
        for bit in bits(quiet_candidates(own, other)):
            new = own | bit
            p = bit.bit_length() - 1
            if (geometric_win(new, p) or audit.wins(new, other)
                    or audit.wins(other, new)):
                continue
            # A cheap necessary-search heuristic, not a safety certificate.
            if audit.proof(new, other, remaining - 2) is None:
                continue
            tried += 1
            legal = cells(FULL & ~(new | other))
            if not legal:
                continue
            # Try direct threat-blocking replies first, but check EVERY cell.
            forcing = audit.forcing(new, other)
            legal.sort(key=lambda q: (not bool(forcing & (1 << q)), q))
            replies = []
            for q in legal:
                defense = other | (1 << q)
                if geometric_win(defense, q):
                    break
                child = audit.proof(new, defense, remaining - 2)
                if child is None:
                    break
                replies.append((q, child))
            else:
                cert = ("quiet", p, sorted(replies))
                require(verify_quiet(own, other, remaining, cert),
                        "Independent VCT certificate check failed")
                return "vct_refuted", cert, audit.nodes, tried
    except ValueError:
        if audit.nodes <= audit.node_limit:
            raise
        return "budget_unknown", None, audit.node_limit, tried
    return "unrefuted", None, audit.nodes, tried


def analyze(record, remaining, start, end, node_limit):
    # Exhaustive VCF at the SAME horizon; only remaining roots go to VCT.
    audit = Audit()
    board = [0, 0]
    rows = []
    expert = record["expert_side"]
    for i, p in enumerate(record["moves"]):
        ply = i + 1
        if i % 2 + 1 == expert and start <= ply <= end:
            own, other = board[2 - expert], board[expert - 1]
            baseline = audit.root(own, other, remaining)
            roots = []
            for q in baseline["unrefuted"]:
                status, cert, nodes, tried = search_quiet(
                    own, other | (1 << q), remaining, node_limit)
                roots.append({"move": q, "status": status, "certificate": cert,
                              "search_nodes": nodes, "quiet_attempts": tried})
            counts = Counter(r["status"] for r in roots)
            chosen = ("vcf_refuted" if str(p) in baseline["certificates"] else
                      "immediate_win" if p in baseline["immediate_wins"] else
                      next(r["status"] for r in roots if r["move"] == p))
            rows.append({"ply": ply, "chosen": p, "chosen_status": chosen,
                         "legal": baseline["legal"], "vcf_refuted": baseline["refuted"],
                         "immediate_wins": baseline["immediate_wins"],
                         "vcf_certificates": baseline["certificates"],
                         "vct_counts": dict(counts), "vct_roots": roots})
        board[i % 2] |= 1 << p
    require(rows, "No Expert turn in range")
    return rows, audit.nodes


class Tests(unittest.TestCase):
    def test_crossing_threes_prove_all_replies(self):
        own = sum(1 << p for p in (111, 113, 97, 127))
        self.assertIsNone(Audit().proof(own, 0, 5))
        status, cert, _, _ = search_quiet(own, 0, 5, 20_000)
        self.assertEqual(status, "vct_refuted")
        self.assertTrue(verify_quiet(own, 0, 5, cert))
        self.assertFalse(verify_quiet(own, 0, 3, cert))
        kind, p, replies = cert
        self.assertFalse(verify_quiet(own, 0, 5, (kind, p, replies[:-1])))
        self.assertFalse(verify_quiet(own, 0, 5, (kind, p, replies + replies[:1])))

    def test_counterwin_invalidates_quiet_proof(self):
        own = sum(1 << p for p in (111, 113, 97, 127))
        other = sum(1 << p for p in (0, 1, 2, 3))
        status, cert, _, _ = search_quiet(own, other, 5, 5_000)
        self.assertEqual(status, "unrefuted")
        self.assertIsNone(cert)

    def test_budget_unknown_not_refuted(self):
        own = sum(1 << p for p in (111, 113, 97, 127))
        status, cert, _, _ = search_quiet(own, 0, 5, 0)
        self.assertEqual(status, "budget_unknown")
        self.assertIsNone(cert)

    def test_archived_terminal_root_has_no_vct_candidates(self):
        record, _ = load_fixture(FIXTURE)
        rows, _ = analyze(record, 5, 48, 48, 100)
        row = rows[0]
        self.assertEqual((row["legal"], row["vcf_refuted"], row["vct_roots"]),
                         (178, 178, []))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=("self-test", "analyze"))
    parser.add_argument("--fixture", type=Path, default=FIXTURE)
    parser.add_argument("--plies", type=int, choices=(5, 7, 9), default=7)
    parser.add_argument("--start", type=int, default=38)
    parser.add_argument("--end", type=int, default=46)
    parser.add_argument("--node-limit", type=int, default=4000)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    if args.operation == "self-test":
        return 0 if unittest.TextTestRunner(verbosity=2).run(
            unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful() else 1
    require(args.out is not None and 1 <= args.start <= args.end <= 225,
            "Invalid output or range")
    require(args.end - args.start <= 12 and 1 <= args.node_limit <= 20_000,
            "Bound the selected interval and per-root node cap")
    record, digest = load_fixture(args.fixture)
    rows, nodes = analyze(record, args.plies, args.start, args.end, args.node_limit)
    report = {"schema_version": 1, "scope": "Free; selective one quiet move then VCF; not safety",
              "historical_source": record["source_commit"], "fixture_sha256": digest,
              "opponent_ply_cap": args.plies, "per_root_node_cap": args.node_limit,
              "vcf_search_nodes": nodes, "positions": rows}
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("x", encoding="utf-8") as stream:
        json.dump(report, stream, indent=2, sort_keys=True)
        stream.write("\n")
    print(json.dumps({**report, "positions": [
        {**{k: v for k, v in row.items() if k not in ("vcf_certificates", "vct_roots")},
         "vct_roots": [{k: v for k, v in r.items() if k != "certificate"}
                       for r in row["vct_roots"]]} for row in rows]}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
