# V14.3 - Rules and Architecture

## Implemented in source
- `caro-core`: board type, win detection, legal moves, experimental Renju, Swap2 phase helpers. No external dependencies.
- `caro-engine`: existing iterative-deepening search, evaluation, transposition table and self-play diversity. Depends on core and serde_json only.
- Compatibility facades preserve existing desktop imports. Desktop and session restore share Swap2 phase helpers.
- Renju exact-five priority follows RIF rule 9.2 (https://gomoku.renju.net/rifrules/). Four threats are counted by unique stone sets rather than direction or endpoint count. Three extensions exclude immediate five, overline and double-four and require contiguous open four.
- Swap2 bot chooses a color by comparing maximum immediate attack heuristic for both colors; does not choose the optional extra pair. Human extra-pair path retained.
- Review cache and self-play engine metadata use Cargo package version.
- Eight new core tests: exact-five priority, cross double four, same-direction double four, cross double three, single open four, direct color choice, extra pair, invalid phase/color.

## Limitations
Renju remains experimental: recursive double-three exceptions, official openings and tournament adjudication are not implemented. Forbidden moves are rejected by the UI, not adjudicated as losses. Historical Renju records may fail the updated validator; originals are preserved. Swap2 opening clock attribution before color choice remains unresolved. Bot color choice is heuristic, not a deep opening search. No data format change. Existing GUI, session storage, review and self-play architecture otherwise retained.

## Verification
Cargo and rustc unavailable in packaging environment. Manifest parsing and ZIP integrity only; no claims of successful compilation or test execution. Run `cargo test -p caro-core`, `cargo test -p caro-engine`, `cargo check --workspace --all-targets`, `cargo test --workspace` on a Rust-enabled machine.

## Next V14.4
Self-play checkpoint/resume, transaction recovery, modal and toast components, data table. Complete V14 quality gate before V15 search upgrades.
