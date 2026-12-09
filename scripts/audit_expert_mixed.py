#!/usr/bin/env python3
"""Offline Free mixed VCF/VCT: forcing prefix, at most one quiet attack.

Positive certificates only; unrefuted/budget_unknown do not establish safety.
The historical game is not modified. The production engine is not called.
"""
import argparse
from collections import Counter
from functools import lru_cache
import json
from pathlib import Path
import unittest

from audit_expert_vcf import (
    Audit, FIXTURE, FULL, N, bits, cells, check_certificate,
    geometric_win, geometric_wins, load_fixture, require,
)
from audit_expert_vct import quiet_candidates, verify_quiet


class BudgetExhausted(Exception):
    pass


class Budget:
    def __init__(self, limit):
        self.limit = limit
        self.used = 0

    def take(self):
        if self.used >= self.limit:
            raise BudgetExhausted
        self.used += 1


class BudgetedVCF(Audit):
    def __init__(self, budget):
        self.budget = budget
        super().__init__(budget.limit)

    def _proof(self, own, other, remaining):
        self.budget.take()
        return super()._proof(own, other, remaining)


def verify_mixed(own, other, remaining, cert):
    """Independent geometry, exact forced replies and one complete AND node.

    The quiet-node checker accepts only VCF descendants; thus a certificate
    may spend the quiet allowance at most once along a line.
    """
    if remaining < 1:
        return False
    kind = cert[0]
    if kind == "quiet":
        return verify_quiet(own, other, remaining, cert)
    if kind in ("win", "double"):
        return check_certificate(own, other, remaining, cert)
    if kind != "force" or len(cert) != 4 or remaining < 3:
        return False
    _, p, reply, child = cert
    if not 0 <= p < N * N or (own | other) & (1 << p):
        return False
    new = own | (1 << p)
    if geometric_win(new, p) or geometric_wins(other, new):
        return False
    if geometric_wins(new, other) != [reply]:
        return False
    return verify_mixed(new, other | (1 << reply), remaining - 2, child)


class Mixed:
    def __init__(self, limit):
        self.budget = Budget(limit)
        self.vcf = BudgetedVCF(self.budget)
        self.proof = lru_cache(maxsize=20_000)(self._proof)

    def _proof(self, own, other, remaining):
        self.budget.take()
        if remaining < 1:
            return None
        immediate = self.vcf.wins(own, other)
        if immediate:
            return ("win", cells(immediate)[0])
        if remaining < 3:
            return None
        # Preserve the quiet allowance through every forcing prefix.
        for bit in bits(self.vcf.forcing(own, other)):
            self.budget.take()
            new = own | bit
            if self.vcf.wins(other, new):
                continue
            replies = self.vcf.wins(new, other)
            p = bit.bit_length() - 1
            if replies.bit_count() >= 2:
                return ("double", p, tuple(cells(replies)))
            if replies:
                child = self.proof(new, other | replies, remaining - 2)
                if child is not None:
                    return ("force", p, replies.bit_length() - 1, child)
        if remaining < 5:
            return None
        for bit in bits(quiet_candidates(own, other)):
            self.budget.take()
            new = own | bit
            p = bit.bit_length() - 1
            if self.vcf.wins(new, other) or self.vcf.wins(other, new):
                continue
            # Selective null-defense prefilter; no completeness claim.
            if self.vcf.proof(new, other, remaining - 2) is None:
                continue
            legal = cells(FULL & ~(new | other))
            if not legal:
                continue
            forcing = self.vcf.forcing(new, other)
            legal.sort(key=lambda q: (not bool(forcing & (1 << q)), q))
            replies = []
            for q in legal:
                self.budget.take()
                defense = other | (1 << q)
                if geometric_win(defense, q):
                    break
                # Quiet allowance consumed. All descendants are VCF only.
                child = self.vcf.proof(new, defense, remaining - 2)
                if child is None:
                    break
                replies.append((q, child))
            else:
                return ("quiet", p, sorted(replies))
        return None

    def clear(self):
        self.proof.cache_clear()
        self.vcf.proof.cache_clear()
        self.vcf.wins.cache_clear()
        self.vcf.forcing.cache_clear()


def search(own, other, remaining, limit):
    solver = Mixed(limit)
    try:
        cert = solver.proof(own, other, remaining)
        if cert is None:
            status = "unrefuted"
        else:
            require(verify_mixed(own, other, remaining, cert),
                    "Independent mixed certificate check failed")
            status = "mixed_refuted"
        return status, cert, solver.budget.used
    except BudgetExhausted:
        return "budget_unknown", None, solver.budget.used
    finally:
        solver.clear()


def analyze(record, remaining, start, end, limit):
    baseline = Audit()
    board = [0, 0]
    rows = []
    expert = record["expert_side"]
    for i, chosen in enumerate(record["moves"]):
        ply = i + 1
        if i % 2 + 1 == expert and start <= ply <= end:
            own, other = board[2 - expert], board[expert - 1]
            base = baseline.root(own, other, remaining)
            roots = []
            for q in base["unrefuted"]:
                status, cert, work = search(own, other | (1 << q), remaining, limit)
                roots.append({"move": q, "status": status, "certificate": cert,
                              "work_units": work})
            counts = Counter(r["status"] for r in roots)
            chosen_status = (
                "vcf_refuted" if str(chosen) in base["certificates"] else
                "immediate_win" if chosen in base["immediate_wins"] else
                next(r["status"] for r in roots if r["move"] == chosen))
            require(base["legal"] == base["refuted"] + len(base["immediate_wins"]) + len(roots),
                    "Incomplete root accounting")
            rows.append({"ply": ply, "chosen": chosen, "chosen_status": chosen_status,
                         "legal": base["legal"], "vcf_refuted": base["refuted"],
                         "immediate_wins": base["immediate_wins"],
                         "vcf_certificates": base["certificates"],
                         "mixed_counts": dict(counts), "mixed_roots": roots})
        board[i % 2] |= 1 << chosen
    require(rows, "No Expert turn in range")
    return rows, baseline.nodes


class Tests(unittest.TestCase):
    def test_quiet_after_forcing_prefix(self):
        own = sum(1 << p for p in (0, 1, 2, 111, 113, 97, 127))
        self.assertIsNone(Audit().proof(own, 0, 7))
        status, cert, work = search(own, 0, 7, 20_000)
        self.assertEqual(status, "mixed_refuted")
        self.assertEqual(cert[0], "force")
        self.assertEqual(cert[3][0], "quiet")
        self.assertTrue(verify_mixed(own, 0, 7, cert))
        self.assertFalse(verify_mixed(own, 0, 5, cert))
        self.assertLessEqual(work, 20_000)
        kind, p, q, tail = cert
        self.assertFalse(verify_mixed(own, 0, 7, (kind, p, q + 1, tail)))
        quiet_kind, quiet_p, replies = tail
        self.assertFalse(verify_mixed(own, 0, 7,
                                     (kind, p, q, (quiet_kind, quiet_p, replies[:-1]))))

    def test_crossing_threes_and_missing_defense(self):
        own = sum(1 << p for p in (111, 113, 97, 127))
        status, cert, _ = search(own, 0, 5, 20_000)
        self.assertEqual(status, "mixed_refuted")
        self.assertEqual(cert[0], "quiet")
        kind, p, replies = cert
        self.assertFalse(verify_mixed(own, 0, 5, (kind, p, replies + replies[:1])))

    def test_counterwin_and_budget(self):
        own = sum(1 << p for p in (111, 113, 97, 127))
        other = sum(1 << p for p in (0, 1, 2, 3))
        self.assertEqual(search(own, other, 5, 20_000)[:2], ("unrefuted", None))
        self.assertEqual(search(own, 0, 5, 0), ("budget_unknown", None, 0))
        self.assertEqual(search(own, 0, 5, 1), ("budget_unknown", None, 1))

    def test_archived_all_refuted_root(self):
        record, _ = load_fixture(FIXTURE)
        rows, _ = analyze(record, 5, 48, 48, 1)
        self.assertEqual((rows[0]["legal"], rows[0]["vcf_refuted"],
                          rows[0]["mixed_roots"]), (178, 178, []))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=("self-test", "analyze"))
    parser.add_argument("--fixture", type=Path, default=FIXTURE)
    parser.add_argument("--plies", type=int, choices=(5, 7, 9), default=9)
    parser.add_argument("--start", type=int, default=38)
    parser.add_argument("--end", type=int, default=46)
    parser.add_argument("--work-limit", type=int, default=12_000)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    if args.operation == "self-test":
        return 0 if unittest.TextTestRunner(verbosity=2).run(
            unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful() else 1
    require(args.out is not None and 1 <= args.start <= args.end <= 225,
            "Invalid output or interval")
    require(args.end - args.start <= 12 and 1 <= args.work_limit <= 20_000,
            "Bound selected interval and work limit")
    record, digest = load_fixture(args.fixture)
    rows, nodes = analyze(record, args.plies, args.start, args.end, args.work_limit)
    report = {"schema_version": 1, "scope": "Free only; forcing prefix, at most one quiet; not safety",
              "historical_source": record["source_commit"], "fixture_sha256": digest,
              "opponent_ply_cap": args.plies, "per_root_work_cap": args.work_limit,
              "vcf_search_nodes": nodes, "positions": rows}
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("x", encoding="utf-8") as stream:
        json.dump(report, stream, indent=2, sort_keys=True)
        stream.write("\n")
    print(json.dumps({**report, "positions": [
        {**{k: v for k, v in row.items() if k not in ("vcf_certificates", "mixed_roots")},
         "mixed_roots": [{k: v for k, v in r.items() if k != "certificate"}
                         for r in row["mixed_roots"]]} for row in rows]}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
