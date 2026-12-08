# V14.37 portable release candidate packaging

## Status
Run 48028152631 tested 2fc8f350736fb50af4827c9403c84ec5a99bf850.
Ubuntu quality artifact 16154360800: 122 baseline tests passed, zero failed,
2 ignored tests passed in extended, strict format/Clippy passed and optimized
desktop build passed in 3m30s. Runner reported binary SHA-256:
f5663bff9d306b1e3938e4a8772b8c9c9b882173d2659b6a912e95094f9be956.
The executable itself was not uploaded by that workflow. Windows was still
running when this packaging change was prepared; do not infer its result.
This change requires new exact-commit CI. Version remains 0.14.37-rc.1.

## Why change runtime data paths
A distributed executable must not write into a path embedded from the Cargo
build machine. All GUI history, settings, session and batch paths now share
a single process-stable root. Conventional workspace target/debug and
target/release layouts (including examples) retain the workspace data folder
when the workspace markers are present. Otherwise data is next to the
executable. An absolute CARO_DATA_DIR overrides either default. A relative or
empty override fails. Custom Cargo target layouts should set the override.
No automatic copy, merge, or migration of old data is attempted. Close the
app and make a verified backup before selecting a restored copy.

    caro-lab --version
    caro-lab --print-data-dir

These flags return before locking, migration or GUI initialization. The
maintenance example and single-argument backup utility use the same resolver.

## CI artifacts
After extended, strict and optimized release build pass, each native job
copies its binary to a fresh package, checks PE32+/ELF64 x86_64 headers,
checks against the build-reported SHA-256, and launches only CLI smoke on
the locally built executable (version, relocated default directory, absolute
override, rejection of relative override). No data is created by smoke.

Artifact names:
- release-windows-x86_64-<commit>-a<attempt>
- release-linux-x86_64-<commit>-a<attempt>
- release-verification-<commit>-a<attempt>

Each platform archive contains only the executable, BUILD-INFO.json,
README.txt and SHA256SUMS.txt. The manifest covers all three payload files.
Build identity records source commit, package version, run and attempt,
target, binary size/digest, Cargo.lock SHA-256 and native CLI smoke.
No user data, secrets, installers or third-party runtime libraries are bundled.

A separate read-only Ubuntu job downloads both platform artifacts and quality
reports, validates the expected file sets, architecture, identity, committed
lockfile and every SHA-256, including the binary digest against the original
build report. It never executes downloaded binaries. It produces per-platform
JSON verification evidence. Python standard-library verification tests cover
both header types, tampering, wrong identity/checksum, and extra files.
Use a full workflow rerun if retrying: attempt-specific package names and
identity checks intentionally reject mixed attempts.

## Manual verification and smoke
Extract the matching artifact into a writable directory, not Program Files.
On Windows compare Get-FileHash .\caro-lab.exe -Algorithm SHA256 with the
caro-lab.exe entry in SHA256SUMS.txt. On Linux use sha256sum -c SHA256SUMS.txt,
then chmod +x caro-lab (artifact ZIP transport does not preserve Unix execute
permission). Check --version and --print-data-dir before launching the GUI.
Linux build targets Ubuntu 24.04 x86_64 GNU/Linux; older distributions and
runtime driver/library compatibility are not yet certified. Windows build
targets x86_64 MSVC; runtime dependencies may require installation.

These are unsigned candidate artifacts. Hashes are integrity checks, not
signatures or proof of provenance beyond CI evidence. Actual GUI launch,
8 GiB real-engine stress, migration rehearsal and release authorization
remain separate. No stable tag, merge, signing or public release is made.
