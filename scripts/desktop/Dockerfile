# Builds and tests the Linux desktop shell without installing GUI libraries on the machine.
# Used by scripts/desktop/run.mjs.
FROM rust:1.99-trixie AS rust

FROM node:24-trixie
LABEL vyron-test=1
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev \
      libayatana-appindicator3-dev librsvg2-dev patchelf rpm xdg-utils cmake \
      xvfb xauth dbus dbus-x11 imagemagick x11-utils xdotool \
      gnome-keyring libsecret-tools \
 && rm -rf /var/lib/apt/lists/*
COPY --from=rust /usr/local/cargo /usr/local/cargo
COPY --from=rust /usr/local/rustup /usr/local/rustup
ENV RUSTUP_HOME=/usr/local/rustup PATH=/usr/local/cargo/bin:$PATH
RUN rustup component add --toolchain 1.99.0 clippy rustfmt && npm install -g pnpm@11.22.0 && chmod -R a+rX /usr/local/rustup
