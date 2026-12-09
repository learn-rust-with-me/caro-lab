# Managed rollback store

Create a Linux private content-addressed test artifact store with an append-only journal, exclusive lock and atomic event publication. Stage an externally signed, explicitly confirmed candidate while preserving stable bytes. Commit only a separately signed, time- and identity-bound healthy result. Roll back a failed, expired or corrupted trial on reconciliation. Retain attempted-version high-water and disallow replay. Fail closed on invalid stable bytes or malformed journal. No application execution, production installer, post-commit rollback, signing or deployment.
