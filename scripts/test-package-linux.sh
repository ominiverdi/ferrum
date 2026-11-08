#!/usr/bin/env bash
set -euo pipefail
umask 077

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
temp="$(mktemp -d)"
trap 'rm -rf "$temp"' EXIT

if "$root/scripts/package-linux.sh" not-a-version > "$temp/invalid.out" 2> "$temp/invalid.err"; then
  echo "package-linux.sh accepted an invalid version" >&2
  exit 1
fi
grep -Fq 'usage:' "$temp/invalid.err"

if FERRUM_PACKAGE_ALLOW_DIRTY=1 "$root/scripts/package-linux.sh" v9.9.9 \
  > "$temp/mismatch.out" 2> "$temp/mismatch.err"; then
  echo "package-linux.sh accepted a Cargo/version mismatch" >&2
  exit 1
fi
grep -Fq 'release version mismatch' "$temp/mismatch.err"

if SOURCE_DATE_EPOCH=1 FERRUM_SOURCE_COMMIT=0000000000000000000000000000000000000000 \
  FERRUM_BUILDER_IMAGE=test FERRUM_PACKAGE_OUTPUT_DIR="$temp" \
  "$root/scripts/package-linux-inner.sh" v9.9.9 \
  > "$temp/inner.out" 2> "$temp/inner.err"; then
  echo "package-linux-inner.sh accepted a Cargo/version mismatch" >&2
  exit 1
fi
grep -Fq 'release version mismatch' "$temp/inner.err"

partial_repo="$temp/partial-repo"
mkdir -p "$partial_repo/scripts" "$partial_repo/packaging/linux" "$partial_repo/src" "$partial_repo/dist"
cp "$root/scripts/package-linux.sh" "$partial_repo/scripts/"
printf '#!/usr/bin/env bash\n' > "$partial_repo/scripts/package-linux-inner.sh"
printf 'FROM scratch\n' > "$partial_repo/packaging/linux/Dockerfile"
printf '[package]\nname = "ferrum"\nversion = "0.1.0"\nedition = "2024"\n' > "$partial_repo/Cargo.toml"
printf 'fn main() {}\n' > "$partial_repo/src/main.rs"
(
  cd "$partial_repo"
  cargo generate-lockfile --quiet
  git init -q
  git config user.name test
  git config user.email test@invalid
  git add .
  git commit -qm baseline
)
printf 'plausible stale asset\n' > "$partial_repo/dist/ferrum-v0.1.0.tar.gz"
cat > "$temp/failing-runtime" <<'FAIL'
#!/usr/bin/env bash
exit 1
FAIL
chmod 0755 "$temp/failing-runtime"
if FERRUM_PACKAGE_ALLOW_DIRTY=1 PACKAGE_CONTAINER_RUNTIME="$temp/failing-runtime" \
  "$partial_repo/scripts/package-linux.sh" v0.1.0 \
  > "$temp/partial.out" 2> "$temp/partial.err"; then
  echo "package-linux.sh succeeded with a failing builder" >&2
  exit 1
fi
[[ ! -e "$partial_repo/dist" ]] || {
  echo "failed packaging left a plausible dist directory" >&2
  exit 1
}

outside_output="$temp/outside-output"
mkdir -p "$outside_output"
printf 'keep\n' > "$outside_output/sentinel"
if FERRUM_PACKAGE_ALLOW_DIRTY=1 FERRUM_PACKAGE_DIST_DIR="$outside_output" \
  PACKAGE_CONTAINER_RUNTIME="$temp/failing-runtime" \
  "$partial_repo/scripts/package-linux.sh" v0.1.0 \
  > "$temp/outside.out" 2> "$temp/outside.err"; then
  echo "package-linux.sh accepted an output directory outside the repository" >&2
  exit 1
fi
grep -Fq 'package output directory must be inside' "$temp/outside.err"
grep -Fq 'keep' "$outside_output/sentinel"

output_target="$partial_repo/output-target"
output_link="$partial_repo/output-link"
mkdir -p "$output_target"
ln -s "$output_target" "$output_link"
if FERRUM_PACKAGE_ALLOW_DIRTY=1 FERRUM_PACKAGE_DIST_DIR=output-link \
  PACKAGE_CONTAINER_RUNTIME="$temp/failing-runtime" \
  "$partial_repo/scripts/package-linux.sh" v0.1.0 \
  > "$temp/symlink.out" 2> "$temp/symlink.err"; then
  echo "package-linux.sh accepted a symlink output directory" >&2
  exit 1
fi
grep -Fq 'unsafe package output directory' "$temp/symlink.err"
test -L "$output_link"

fake_bin="$temp/fake-bin"
mkdir -p "$fake_bin"
for command in awk cut dirname git head mkdir realpath rm sed sha256sum; do
  ln -s "$(command -v "$command")" "$fake_bin/$command"
done
mkdir -p "$partial_repo/dist-aarch64"
printf 'plausible stale asset\n' > "$partial_repo/dist-aarch64/ferrum-v0.1.0.tar.gz"
if PATH="$fake_bin" FERRUM_PACKAGE_ALLOW_DIRTY=1 \
  FERRUM_PACKAGE_DIST_DIR=dist-aarch64 \
  PACKAGE_CONTAINER_RUNTIME="$temp/failing-runtime" \
  /bin/bash "$partial_repo/scripts/package-linux.sh" v0.1.0 \
  > "$temp/no-cargo.out" 2> "$temp/no-cargo.err"; then
  echo "package-linux.sh succeeded with no Cargo and a failing builder" >&2
  exit 1
fi
[[ ! -e "$partial_repo/dist-aarch64" ]] || {
  echo "failed custom-output packaging left a plausible asset directory" >&2
  exit 1
}
if grep -Fq 'cargo: command not found' "$temp/no-cargo.err"; then
  echo "package-linux.sh still requires Cargo on the packaging host" >&2
  exit 1
fi

before="$(sha256sum "$root/Cargo.toml" | cut -d' ' -f1)"
bash -n "$root/scripts/package-linux.sh" "$root/scripts/package-linux-inner.sh"
after="$(sha256sum "$root/Cargo.toml" | cut -d' ' -f1)"
[[ "$before" == "$after" ]] || { echo "package tests modified Cargo.toml" >&2; exit 1; }

grep -Fq 'cargo build --locked --release' "$root/scripts/package-linux-inner.sh"
grep -Fq 'dpkg-shlibdeps' "$root/scripts/package-linux-inner.sh"
grep -Fq -- '--auto-req builtin' "$root/scripts/package-linux-inner.sh"
grep -Fq 'mv -T -- "$stage" "$dist_dir"' "$root/scripts/package-linux.sh"
grep -Fq 'FERRUM_PACKAGE_DIST_DIR' "$root/scripts/package-linux.sh"
grep -Fq 'aarch64-unknown-linux-gnu' "$root/scripts/package-linux-inner.sh"
grep -Fq 'deb_arch="arm64"' "$root/scripts/package-linux-inner.sh"
grep -Fq 'rpm_arch="aarch64"' "$root/scripts/package-linux-inner.sh"
grep -Eq '^FROM .+@sha256:[0-9a-f]{64}$' "$root/packaging/linux/Dockerfile"
grep -Fq 'snapshot.debian.org' "$root/packaging/linux/Dockerfile"

if [[ -d "$root/.github/workflows" ]] \
  && find "$root/.github/workflows" -maxdepth 1 -type f \
    \( -name '*.yml' -o -name '*.yaml' \) -print -quit | grep -q .; then
  echo "hosted workflow found; validation and release publishing must remain local" >&2
  exit 1
fi
grep -Fq 'GitHub Actions are disabled' "$root/docs/release.md"
