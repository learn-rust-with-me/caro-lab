# CARO LAB Constitution

## I. Rule fidelity
All moves must pass caro-core legality and win detection. Preserve Free, Blocked, Exact, Renju and Swap2 opening semantics.

## II. Bounded offline execution
No network or AI API is required at runtime. Run training/search off the Iced UI thread with cancellation, time, memory and node limits.

## III. Data integrity
Training must not mutate historical games, checkpoints or source code. Persist recoverable, versioned local model parameters under the project data lock.

## IV. Evidence-first quality
Keep the incumbent unless independent paired evaluation supports promotion. Require locked tests, Linux/Windows CI and actual-engine acceptance before merge. Never claim strength or test results without evidence.

## V. Design coherence
Reuse Iced design tokens, provide clear training status and stop control, and leave beginner/advanced difficulty unchanged.

Version: 1.0.0 | Feature: 002-adaptive-bot-learning
