# Plan

Implement a typed immutable scheduler policy and atomic hash-linked claim/result events with advisory lock. Integrate Store.reconcile, verify stable artifact, Session.prepare, and Ledger.reserve/finish; fixed local HTTP provider only. Enforce no plan while rollback trial pending, resource/budget deferral, and per-call STOP check. Add CLI tick timeout, offline mock integration and recovery tests. Document explicit installation of a timer and pending runtime acceptance.
