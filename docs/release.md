# Release Checklist

Codeberg is the primary source repository and release host. Releases should be created locally with `tea` and locally built assets. GitHub is kept as a mirror and backup binary release host.

Before public release:

```bash
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
cargo build --locked --release
test -z "$(cargo tree --locked --target all -i chrono 2>/dev/null)"
cargo audit --deny warnings --ignore RUSTSEC-2026-0543
bash bench/test.sh
bash scripts/test-package-linux.sh
bash scripts/check-release-docs.sh
```

If `cargo audit` is unavailable, install the pinned release tool with `cargo install cargo-audit --locked --version 0.22.2`.

`RUSTSEC-2026-0543` marks `chrono` as unmaintained. It is an inactive optional dependency recorded through `serde_with`; the preceding all-target dependency check must remain empty before using this exception. Do not ignore vulnerability, unsoundness, or yanked-package advisories.

Check for accidental files:

```bash
git status --short
find . -maxdepth 2 -type f | sort
```

Do not commit generated or local files:

- `target/`
- `.env` files
- API keys
- OAuth credentials
- Vault credentials
- local session files

## Versioning

`release-version.txt` is the single source of truth for published install examples. Set the Cargo package version, update `Cargo.lock`, then synchronize every install surface:

```bash
scripts/sync-release-version.sh v0.7.15
scripts/check-release-docs.sh
```

The tag, `Cargo.toml`, generated binary, and `release-version.txt` must match exactly. The local packaging script rejects non-stable-semver tags and mismatches before building assets.

## Prepare release tag

Create the annotated tag locally. Do not push it until the complete package set and clean-image tests pass:

```bash
version=v0.7.15
notes=/tmp/ferrum-${version}-notes.md

git tag -a "$version" -F "$notes"
```

In the primary local clone, `origin` should point to Codeberg and `github` should point to the GitHub mirror.

## Release assets

Build both supported Linux architectures from the same committed, tagged source. Packaging is intentionally native: run the x86_64 command on an x86_64 host and the AArch64 command on an AArch64 host such as the OrangePi cluster.

```bash
# Native x86_64 host
FERRUM_REPRODUCIBILITY_CHECK=1 \
FERRUM_PACKAGE_DIST_DIR=dist-x86_64 \
scripts/package-linux.sh v0.7.15

# Native AArch64 host
FERRUM_REPRODUCIBILITY_CHECK=1 \
FERRUM_PACKAGE_DIST_DIR=dist-aarch64 \
scripts/package-linux.sh v0.7.15
```

Copy both architecture directories to the release machine, then assemble the upload directory:

```bash
rm -rf dist
mkdir dist
cp dist-x86_64/* dist-aarch64/* dist/
test "$(find dist -maxdepth 1 -type f | wc -l)" -eq 12
```

Podman or Docker is required. The wrapper rejects dirty source, verifies tag/Cargo/binary version equality, rebuilds with `cargo build --locked --release`, derives architecture and runtime requirements, and publishes each architecture directory only after all six assets succeed. It never accepts `target/release/ferrum` from the host and never modifies `Cargo.toml`. Cargo is not required on the packaging host; when absent, the wrapper reads the package version directly from `Cargo.toml` before building inside the container.

The multi-architecture builder is pinned to Rust 1.90.0 on Debian 12. GNU tarballs therefore have a Debian 12 compatibility baseline (glibc 2.36 and OpenSSL 3); exact maximum GLIBC symbol, needed shared libraries, compiler versions, source commit, binary hash, target, and builder identity are embedded as `BUILD-PROVENANCE.txt`. Debian dependencies come from `dpkg-shlibdeps`; RPM requirements use `cargo-generate-rpm` builtin ELF analysis.

`FERRUM_REPRODUCIBILITY_CHECK=1` performs two clean builds with `SOURCE_DATE_EPOCH`, path remapping, disabled incremental compilation/build IDs, normalized tar ownership/timestamps/order, and deterministic gzip, then compares every asset hash before publishing.

The combined `dist/` directory contains 12 files:

```text
ferrum-v0.7.15-x86_64-unknown-linux-gnu.tar.gz
ferrum-v0.7.15-x86_64-unknown-linux-gnu.tar.gz.sha256
ferrum_0.7.15_amd64.deb
ferrum_0.7.15_amd64.deb.sha256
ferrum-0.7.15-1.x86_64.rpm
ferrum-0.7.15-1.x86_64.rpm.sha256
ferrum-v0.7.15-aarch64-unknown-linux-gnu.tar.gz
ferrum-v0.7.15-aarch64-unknown-linux-gnu.tar.gz.sha256
ferrum_0.7.15_arm64.deb
ferrum_0.7.15_arm64.deb.sha256
ferrum-0.7.15-1.aarch64.rpm
ferrum-0.7.15-1.aarch64.rpm.sha256
```

The tarball includes:

```text
ferrum
README.md
LICENSE
BUILD-PROVENANCE.txt
docs/ferrum.1
```

The Debian and RPM packages install:

```text
/usr/bin/ferrum
/usr/share/doc/ferrum/README.md
/usr/share/doc/ferrum/LICENSE
/usr/share/doc/ferrum/BUILD-PROVENANCE.txt
/usr/share/man/man1/ferrum.1.gz  # Debian
/usr/share/man/man1/ferrum.1     # RPM
```

No host RPM tooling is required; the pinned builder image contains the exact packaging tools.

Verify all local packages:

```bash
cd dist
sha256sum -c ferrum-v0.7.15-x86_64-unknown-linux-gnu.tar.gz.sha256
sha256sum -c ferrum_0.7.15_amd64.deb.sha256
sha256sum -c ferrum-0.7.15-1.x86_64.rpm.sha256
sha256sum -c ferrum-v0.7.15-aarch64-unknown-linux-gnu.tar.gz.sha256
sha256sum -c ferrum_0.7.15_arm64.deb.sha256
sha256sum -c ferrum-0.7.15-1.aarch64.rpm.sha256
```

Before publishing, install each architecture's packages on a matching native host using the pinned multi-architecture clean images. Set `asset_dir` to `dist-x86_64` on x86_64 and `dist-aarch64` on AArch64:

```bash
asset_dir=dist-x86_64

podman run --rm \
  -v "$PWD/$asset_dir:/dist:ro" \
  docker.io/library/debian@sha256:60eac759739651111db372c07be67863818726f754804b8707c90979bda511df \
  sh -euxc 'apt-get update; apt-get install -y /dist/*.deb; ferrum --version'

podman run --rm \
  -v "$PWD/$asset_dir:/dist:ro" \
  registry.fedoraproject.org/fedora@sha256:6c11e30de5df4d8bea61f9c522bb4ae7c350f7b2ba9a2978da838fefd2041f02 \
  sh -euxc 'dnf install -y /dist/*.rpm; ferrum --version'
```

Use `docker` instead of `podman` when Docker is the selected container runtime.

## Publish Codeberg tag

Only after local validation, reproducible packaging, checksum verification, and clean-image installation succeed, push Codeberg first:

```bash
git push origin main "$version"
```

## Codeberg release

Create the Codeberg release with `tea` after pushing the tag:

```bash
version=v0.7.15
tea releases create \
  --tag "$version" \
  --target main \
  --title "Ferrum $version" \
  --note-file "/tmp/ferrum-${version}-notes.md" \
  --repo ominiverdi/ferrum \
  --login codeberg.org
```

Upload release assets:

```bash
version=v0.7.15
tea releases assets create "$version" \
  dist/* \
  --repo ominiverdi/ferrum \
  --login codeberg.org
```

If the release already exists, upload only missing assets.

Verify Codeberg assets:

```bash
version=v0.7.15
plain_version=${version#v}
rm -rf /tmp/ferrum-codeberg-release-check
mkdir -p /tmp/ferrum-codeberg-release-check
cd /tmp/ferrum-codeberg-release-check
while read -r target deb_arch rpm_arch; do
  package="ferrum-${version}-${target}"
  for file in \
    "${package}.tar.gz" \
    "${package}.tar.gz.sha256" \
    "ferrum_${plain_version}_${deb_arch}.deb" \
    "ferrum_${plain_version}_${deb_arch}.deb.sha256" \
    "ferrum-${plain_version}-1.${rpm_arch}.rpm" \
    "ferrum-${plain_version}-1.${rpm_arch}.rpm.sha256"; do
    curl -fsSLO "https://codeberg.org/ominiverdi/ferrum/releases/download/${version}/${file}"
  done
  sha256sum -c "${package}.tar.gz.sha256"
  sha256sum -c "ferrum_${plain_version}_${deb_arch}.deb.sha256"
  sha256sum -c "ferrum-${plain_version}-1.${rpm_arch}.rpm.sha256"
done <<'ARCHITECTURES'
x86_64-unknown-linux-gnu amd64 x86_64
aarch64-unknown-linux-gnu arm64 aarch64
ARCHITECTURES
```

## GitHub mirror release

After the Codeberg release and downloaded assets are verified, push the same commit and tag to the passive GitHub mirror, then create its release locally with `gh` and the same 12 assets:

```bash
git push github main "$version"

gh release create "$version" \
  --repo ominiverdi/ferrum \
  --title "Ferrum $version" \
  --notes-file "/tmp/ferrum-${version}-notes.md" \
  dist/*
```

If the release already exists, upload only missing assets with `gh release upload`.

Verify the GitHub release by downloading it again:

```bash
gh release view "$version" --repo ominiverdi/ferrum --json tagName,isDraft,assets,url
rm -rf /tmp/ferrum-github-release-check
mkdir -p /tmp/ferrum-github-release-check
cd /tmp/ferrum-github-release-check
gh release download "$version" --repo ominiverdi/ferrum --pattern '*.tar.gz' --pattern '*.deb' --pattern '*.rpm' --pattern '*.sha256'
sha256sum -c ferrum-${version}-x86_64-unknown-linux-gnu.tar.gz.sha256
sha256sum -c ferrum_${version#v}_amd64.deb.sha256
sha256sum -c ferrum-${version#v}-1.x86_64.rpm.sha256
sha256sum -c ferrum-${version}-aarch64-unknown-linux-gnu.tar.gz.sha256
sha256sum -c ferrum_${version#v}_arm64.deb.sha256
sha256sum -c ferrum-${version#v}-1.aarch64.rpm.sha256
```
## Install docs

Release notes should include Codeberg primary install commands.

Tarball:

```bash
case "$(uname -m)" in
  x86_64) target=x86_64-unknown-linux-gnu ;;
  aarch64|arm64) target=aarch64-unknown-linux-gnu ;;
  *) echo "unsupported architecture: $(uname -m)" >&2; exit 1 ;;
esac
archive="ferrum-v0.7.15-${target}.tar.gz"
curl -LO "https://codeberg.org/ominiverdi/ferrum/releases/download/v0.7.15/${archive}"
curl -LO "https://codeberg.org/ominiverdi/ferrum/releases/download/v0.7.15/${archive}.sha256"
sha256sum -c "${archive}.sha256"
tar xzf "$archive"
sudo install -Dm755 "${archive%.tar.gz}/ferrum" /usr/local/bin/ferrum
sudo install -Dm644 "${archive%.tar.gz}/docs/ferrum.1" /usr/local/share/man/man1/ferrum.1
sudo mandb 2>/dev/null || true
ferrum --help
man ferrum
```

Debian/Ubuntu:

```bash
case "$(dpkg --print-architecture)" in
  amd64|arm64) deb_arch="$(dpkg --print-architecture)" ;;
  *) echo "unsupported architecture" >&2; exit 1 ;;
esac
package="ferrum_0.7.15_${deb_arch}.deb"
curl -LO "https://codeberg.org/ominiverdi/ferrum/releases/download/v0.7.15/${package}"
sudo apt install "./${package}"
ferrum --help
```

Fedora/RHEL/openSUSE:

```bash
case "$(uname -m)" in
  x86_64|aarch64) rpm_arch="$(uname -m)" ;;
  *) echo "unsupported architecture" >&2; exit 1 ;;
esac
package="ferrum-0.7.15-1.${rpm_arch}.rpm"
curl -LO "https://codeberg.org/ominiverdi/ferrum/releases/download/v0.7.15/${package}"
sudo dnf install "./${package}"
ferrum --help
```

Use `sudo zypper install "./${package}"` on openSUSE.

From source, use Cargo:

```bash
git clone https://codeberg.org/ominiverdi/ferrum.git
cd ferrum
cargo install --locked --path .
ferrum --help
```

The tarball installation above downloads and verifies its matching checksum before extraction.

## Hosted automation

Ferrum does not use Codeberg Forgejo Actions or GitHub Actions. GitHub is a passive mirror, and GitHub Actions are disabled to avoid unreliable hosted runs and notifications. Local locked validation, dependency auditing, reproducible packaging, and clean-image installation are required before publishing.

Codeberg remains the primary release host. Create both releases locally, publishing and verifying Codeberg first, then upload the same 12 x86_64 and AArch64 assets to GitHub as a backup binary release.

## License

Ferrum is MIT licensed. See `LICENSE`.
