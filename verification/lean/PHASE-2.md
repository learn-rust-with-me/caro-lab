# Phase 2 — Renju and Swap2

## Bootstrap evidence

Commit c9b6cb77d9b4dffd60ceb61eda538e500efbcea7 passed Lean build, axiom audit, all 1100 Rust/Lean checks and the false-guard control in push run 48223364893 (artifact 16246772773) and PR run 48223374671. This is the Lean gate only; not an assertion of workspace CI or branch protection.

## Renju model

The baseline's public legal_for API checks basic legality and valid color; white is unrestricted beyond basic legality. For black, exact five has priority over crossing overline, then overline rejection, distinct four-stone sets, and distinct real three-stone sets. A three is real only if a recursively legal extension can form a straight four with two exact-five ends without itself immediately winning. Windows have unique positions and cannot cross board boundaries. Stone sets are deduplicated independent of ordering. The model has structural fuel 225; the empty-square decrease is an argument for the bound, not yet a checked adequacy proof. It specifies the repository policy, not certified RIF conformance.

Theorems cover white and invalid-zero behavior, exact-five priority, overline rejection and double-four rejection under explicit facts. Fixed guards include true double three, same-direction double four, fake three with blocked extensions, fake four with overline extensions and board edge/basic legality. Differential coverage adds all eight symmetries, recursive candidate cases, invalid colors and positions. Finite checks do not prove the Rust implementation equivalent.

## Swap2 model

Numeric checkpoint helpers valid_phase, actor, after_placement and choose_color are modeled independently. Theorems cover valid opening and added-pair transitions, actor range, color choice and continued play. Differential fixtures exercise all board ply counts plus two out-of-board counts and representative u8 phases/colors including invalid tags. The helper API accepts some invalid state combinations; no UI sequence, persistence, or complete protocol safety claim is made.

## Local gate

From root run cargo run --locked --quiet -p caro-core --example lean_phase2_fixtures and redirect stdout to a file, then run lake env lean against that file from verification/lean after lake update and lake build. CI runs both fixture sets, axiom audit and negative control. Phase 2 is pending exact-commit CI; do not merge until evidence reviewed.

Next: prove fuel adequacy and stronger legality invariants, add independent tournament-rule fixtures and model the full Swap2 protocol including actor, side and checkpoint invariants. Search proofs and Aeneas remain later phases.

## Acceptance update
Phase 2 Lean gate passed at commit 198038610070355c61098dd84430708db1180104, PR run 48224216615, artifact 16247605690. 5068 guards and the complete proof/audit/negative-control sequence passed. Workspace CI and branch protection are separate.
