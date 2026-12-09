# Validation image for the zero-dependency synthetic fixture only.
# The builder resolves and records an immutable base digest before use.
ARG BASE_IMAGE
FROM ${BASE_IMAGE} AS tools
ARG ADVISORY_SHA
ENV CARGO_BUILD_JOBS=2
ENV PATH=/opt/seaf/bin:/usr/local/cargo/bin:/usr/local/bin:/usr/bin:/bin
RUN set -eu; \
    mkdir -p /opt/seaf/bin /opt/seaf/cargo-home /opt/seaf/deny-db; \
    cargo --version | grep -E '^cargo 1\.100\.1 '; \
    rustc --version | grep -E '^rustc 1\.100\.1 '; \
    cargo install --locked --version '=0.23.0' --root /opt/seaf cargo-audit; \
    cargo install --locked --version '=0.19.9' --root /opt/seaf cargo-deny; \
    curl --fail --silent --show-error --location --retry 3 --connect-timeout 15 --max-time 180 \
      -o /tmp/gitleaks.tar.gz https://github.com/gitleaks/gitleaks/releases/download/v8.30.1/gitleaks_8.30.1_linux_x64.tar.gz; \
    printf '%s  %s\n' 551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb /tmp/gitleaks.tar.gz | sha256sum -c -; \
    tar -xzf /tmp/gitleaks.tar.gz -C /opt/seaf/bin gitleaks; \
    rm /tmp/gitleaks.tar.gz
COPY deny.toml gitleaks.toml gitleaksignore /opt/seaf/
COPY fixture/ /opt/seaf-smoke/
# No dependency cache is required for this exact zero-dependency fixture.
# Both advisory DB locations must match the captured RustSec revision.
RUN set -eu; \
    test "$(printf '%s' "$ADVISORY_SHA" | grep -E '^[a-f0-9]{40}$')" = "$ADVISORY_SHA"; \
    git clone --no-tags https://github.com/rustsec/advisory-db /opt/seaf/advisory-db; \
    git -C /opt/seaf/advisory-db checkout --detach "$ADVISORY_SHA"; \
    cd /opt/seaf-smoke; \
    cargo deny --locked check --config /opt/seaf/deny.toml; \
    set -- /opt/seaf/deny-db/*; \
    test "$#" = 1; \
    test -d "$1/.git"; \
    test "$(git -C "$1" rev-parse HEAD)" = "$ADVISORY_SHA"; \
    git -C "$1" checkout --detach "$ADVISORY_SHA"; \
    test "$(git -C /opt/seaf/advisory-db rev-parse HEAD)" = "$ADVISORY_SHA"; \
    printf '%s\n' "$ADVISORY_SHA" > /opt/seaf/advisory-revision.txt; \
    chmod -R a+rX /opt/seaf

FROM ${BASE_IMAGE}
ARG BASE_IMAGE
ARG ADVISORY_SHA
LABEL org.opencontainers.image.title="SEAF synthetic fixture candidate" \
      org.opencontainers.image.revision="17448762ed07d0f99552062cb90d3a7a89cf682b" \
      io.seaf.base-image="$BASE_IMAGE" \
      io.seaf.advisory-revision="$ADVISORY_SHA" \
      io.seaf.scope="synthetic-zero-dependency-fixture" \
      io.seaf.independently-approved="false"
COPY --from=tools /opt/seaf /opt/seaf
COPY --from=tools /opt/seaf-smoke /opt/seaf-smoke
ENV PATH=/opt/seaf/bin:/usr/local/bin:/usr/bin:/bin \
    RUSTUP_HOME=/opt/seaf/rustup \
    RUSTUP_TOOLCHAIN=1.100.1 \
    CARGO_HOME=/opt/seaf/cargo-home \
    CARGO_NET_OFFLINE=true
# Rust official image toolchain is already installed. No credentials, source
# checkout, compiler caches from the builder or mutable network services copied.
RUN set -eu; \
    test -d /usr/local/rustup; \
    ln -s /usr/local/rustup /opt/seaf/rustup; \
    for tool in cargo rustc rustup; do ln -s "/usr/local/cargo/bin/$tool" "/opt/seaf/bin/$tool"; done; \
    mkdir -p /work /input; \
    git config --system --add safe.directory /opt/seaf/advisory-db; \
    set -- /opt/seaf/deny-db/*; \
    test "$#" = 1; \
    git config --system --add safe.directory "$1"; \
    chmod -R a+rX /opt/seaf /usr/local/rustup
# Build-time offline smoke only. This does not claim rootless runtime isolation.
RUN --network=none set -eu; \
    export HOME=/tmp/seaf-smoke-home CARGO_HOME=/tmp/seaf-smoke-cargo CARGO_TARGET_DIR=/tmp/seaf-smoke-target; \
    mkdir -p "$HOME" "$CARGO_HOME"; \
    cd /opt/seaf-smoke; \
    cargo --version | grep -E '^cargo 1\.100\.1 '; \
    rustc --version | grep -E '^rustc 1\.100\.1 '; \
    cargo audit --version | grep -F '0.23.0'; \
    cargo deny --version | grep -F '0.19.9'; \
    gitleaks version | grep -F '8.30.1'; \
    cargo audit --no-fetch --no-yanked --db /opt/seaf/advisory-db --file Cargo.lock; \
    cargo deny --locked --offline check --config /opt/seaf/deny.toml; \
    gitleaks dir /opt/seaf-smoke --config /opt/seaf/gitleaks.toml --gitleaks-ignore-path /opt/seaf/gitleaksignore --ignore-gitleaks-allow --redact=100 --no-banner; \
    cargo build --locked --offline --all-targets -j 2; \
    cargo test --locked --offline --all-targets -j 2; \
    rm -rf "$HOME" "$CARGO_HOME" "$CARGO_TARGET_DIR" /opt/seaf-smoke
WORKDIR /work
ENTRYPOINT ["/bin/sh"]
