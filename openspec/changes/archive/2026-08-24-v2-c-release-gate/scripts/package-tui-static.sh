#!/usr/bin/env bash
# Build helm-tui as a statically linked x86_64-unknown-linux-musl release
# binary inside a rust:alpine Docker container (host needs Docker only, no
# musl toolchain), write it + a SHA-256 checksum to dist/, and verify the
# artifact is really static.
set -euo pipefail

# Locate the workspace root without depending on this script's depth in the
# tree — `openspec archive` moves the change directory one level deeper, and
# a fixed ../../../.. would then point at openspec/ instead of the repo.
SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
ROOT="$(git -C "$SCRIPT_DIR" rev-parse --show-toplevel 2>/dev/null || true)"
if [[ -z "$ROOT" ]]; then
  ROOT="$SCRIPT_DIR"
  while [[ "$ROOT" != / && ! -f "$ROOT/Cargo.toml" ]]; do
    ROOT="$(dirname -- "$ROOT")"
  done
fi
if [[ ! -f "$ROOT/Cargo.toml" ]]; then
  echo "package-tui-static: cannot locate the workspace root (no Cargo.toml at or above $SCRIPT_DIR)" >&2
  exit 1
fi
DIST_DIR="$ROOT/dist"
TARGET_SUBDIR="target/alpine-musl"
CACHE_VOLUME="helm-tui-static-cargo-cache"
BUILDER_IMAGE="helm-tui-static-builder:alpine"
BIN_NAME="helm-tui"
TARGET_TRIPLE="x86_64-unknown-linux-musl"

fail() {
  echo "package-tui-static: $*" >&2
  exit 1
}

usage() {
  cat <<'EOF'
Usage: package-tui-static.sh [--check-static <path>]

With no arguments, builds helm-tui as a static x86_64-unknown-linux-musl
release binary inside a rust:alpine Docker container, writes it (with a
SHA-256 checksum) to dist/, and fails if the result is not statically
linked.

  --check-static <path>   Run only the static-linkage check against <path>
                           and exit 0 (static) or non-zero (dynamic / check
                           failed), printing which probe decided the result.
  --self-test              Prove the static check works, using binaries
                           already on the host: expect a dynamic sample to
                           fail it and a static sample to pass it.
EOF
}

# check_static <path>: exit 0 if <path> is a static executable, exit 1
# (with a message on stderr naming the failed probe) otherwise. Probes, in
# order: `ldd` reporting "not a dynamic executable" (classic glibc ldd
# message for static binaries) or "statically linked" (observed for
# static-pie binaries — e.g. this is what `ldd` prints, with exit 0, for a
# real musl static-pie helm-tui build checked from a glibc host; do not
# assume a non-zero exit means dynamic, and do not assume a zero exit means
# dynamic either — the message text is what we trust, not the exit code),
# then `file` reporting "statically linked" or "static-pie" as a fallback
# for hosts where `ldd` behaves differently still.
check_static() {
  local bin="$1"

  # Arch gate first: glibc's ldd says "not a dynamic executable" for
  # anything that is not a dynamic ELF — including shell scripts and
  # foreign-architecture binaries — so the static-message probes below
  # would wrongly pass them. Require a 64-bit x86-64 ELF before trusting
  # any linkage message.
  local file_desc
  file_desc="$(file -b "$bin" 2>&1)" || true
  if [[ "$file_desc" != *"ELF 64-bit"* || "$file_desc" != *"x86-64"* ]]; then
    echo "package-tui-static: static check failed: $bin is not an x86-64 64-bit ELF binary (file: $file_desc)" >&2
    return 1
  fi

  local ldd_out ldd_status=0
  ldd_out="$(ldd "$bin" 2>&1)" || ldd_status=$?

  if [[ "$ldd_out" == *"not a dynamic executable"* || "$ldd_out" == *"statically linked"* ]]; then
    return 0
  fi
  if [[ $ldd_status -eq 0 ]]; then
    echo "package-tui-static: static check failed: ldd reports dynamic linkage for $bin" >&2
    printf '%s\n' "$ldd_out" >&2
    return 1
  fi

  if [[ "$file_desc" == *"statically linked"* || "$file_desc" == *"static-pie"* ]]; then
    return 0
  fi

  echo "package-tui-static: static check failed: neither ldd nor file confirmed static linkage for $bin" >&2
  echo "ldd: $ldd_out" >&2
  echo "file: $file_desc" >&2
  return 1
}

# self_test: prove check_static really discriminates, using binaries already
# on the host (a dynamically linked one and a statically linked one), rather
# than trusting the function's own success. Not part of the normal build
# flow — an opt-in diagnostic mode.
self_test() {
  local dynamic_sample="" static_sample="" c

  for c in /bin/ls /usr/bin/ls /bin/cat /usr/bin/cat; do
    [[ -f "$c" ]] && { dynamic_sample="$c"; break; }
  done
  [[ -n "$dynamic_sample" ]] || fail "self-test: no dynamically linked sample binary found on this host"

  for c in /usr/bin/busybox /bin/busybox /sbin/busybox; do
    [[ -f "$c" ]] && { static_sample="$c"; break; }
  done
  [[ -n "$static_sample" ]] || fail "self-test: no statically linked sample binary found on this host (tried busybox)"

  if check_static "$dynamic_sample" >/dev/null 2>&1; then
    fail "self-test: expected dynamic sample $dynamic_sample to fail check_static, but it passed"
  fi
  echo "self-test: dynamic sample $dynamic_sample correctly failed the static check"

  if ! check_static "$static_sample" >/dev/null 2>&1; then
    fail "self-test: expected static sample $static_sample to pass check_static, but it failed"
  fi
  echo "self-test: static sample $static_sample correctly passed the static check"

  echo "self-test: PASS (check_static distinguishes dynamic vs static binaries)"
}

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
  usage
  exit 0
fi

if [[ "${1:-}" == "--check-static" ]]; then
  [[ $# -eq 2 ]] || { usage >&2; fail "--check-static requires exactly one path argument"; }
  target="$2"
  [[ -f "$target" ]] || fail "no such file: $target"
  if check_static "$target"; then
    echo "static-check: PASS ($target is statically linked)"
    exit 0
  fi
  exit 1
fi

if [[ "${1:-}" == "--self-test" ]]; then
  [[ $# -eq 1 ]] || { usage >&2; fail "--self-test takes no arguments"; }
  self_test
  exit 0
fi

[[ $# -eq 0 ]] || { usage >&2; fail "unknown arguments: $*"; }

command -v docker >/dev/null 2>&1 || fail "docker is required"

VERSION="$(cargo pkgid -p helm-tui | sed -E 's/.*[#@]//')"
[[ -n "$VERSION" ]] || fail "could not determine helm-tui version via cargo pkgid"

mkdir -p "$DIST_DIR"

# Build a throwaway image with the packages russh/aws-lc-sys needs to
# compile (cmake + go + a C toolchain), on top of rust:alpine, whose
# rustc/cargo already target x86_64-unknown-linux-musl natively.
docker build --platform linux/amd64 -t "$BUILDER_IMAGE" - <<'DOCKERFILE'
FROM rust:alpine
RUN apk add --no-cache build-base cmake perl go musl-dev
DOCKERFILE

docker volume create "$CACHE_VOLUME" >/dev/null

# Named volumes are created root:root; the build container below runs as
# the host uid/gid (so it cannot leave root-owned files under $ROOT), which
# means it cannot write into a root-owned volume either. Fix ownership once
# with a throwaway root container before the real build runs unprivileged.
docker run --rm --platform linux/amd64 -v "$CACHE_VOLUME":/cache "$BUILDER_IMAGE" \
  chown -R "$(id -u):$(id -g)" /cache

docker run --rm \
  --platform linux/amd64 \
  --user "$(id -u):$(id -g)" \
  -v "$ROOT":/work \
  -v "$CACHE_VOLUME":/cache \
  -w /work \
  -e CARGO_HOME=/cache/cargo-home \
  -e HOME=/cache/cargo-home \
  -e "CARGO_TARGET_DIR=/work/$TARGET_SUBDIR" \
  "$BUILDER_IMAGE" \
  sh -euc 'mkdir -p "$CARGO_HOME" && cargo build --release -p helm-tui'

BUILT_BIN="$ROOT/$TARGET_SUBDIR/release/$BIN_NAME"
[[ -f "$BUILT_BIN" ]] || fail "expected build output missing: $BUILT_BIN (looked for $TARGET_TRIPLE release build)"

OUT_BIN="$DIST_DIR/helm-tui-$VERSION-x86_64-linux-musl"
cp "$BUILT_BIN" "$OUT_BIN"
chmod +x "$OUT_BIN"

if ! check_static "$OUT_BIN"; then
  rm -f "$OUT_BIN"
  fail "static-linkage check failed: $OUT_BIN is not statically linked"
fi

(cd "$DIST_DIR" && sha256sum "$(basename "$OUT_BIN")" > "$(basename "$OUT_BIN").sha256")

echo "package-tui-static: wrote $OUT_BIN"
echo "package-tui-static: static-check: PASS ($OUT_BIN is statically linked)"
echo "package-tui-static: wrote $OUT_BIN.sha256"
