#!/bin/bash
# Builds the Linux tarball (run on the oldest Ubuntu you want to support: glibc):
#   tools/package-linux.sh            -> dist-out/dictate-<version>-linux-x86_64.tar.gz
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
./download-models.sh
cargo build --release

out=dist-out
name="dictate-$version-linux-x86_64"
stage="$out/$name"
rm -rf "$stage"
mkdir -p "$stage/models/tinyasr"
cp target/release/dictate "$stage/"
chmod +x "$stage/dictate"
cp models/tinyasr/* "$stage/models/tinyasr/"
cp dist/README-linux.txt "$stage/README.txt"
cp dist/THIRD-PARTY-NOTICES.txt LICENSE "$stage/"
cp vendor/tinyasr/LICENSE "$stage/LICENSE-APACHE-2.0.txt"
cp assets/dictate-256.png "$stage/dictate.png"
tar -C "$out" -czf "$out/$name.tar.gz" "$name"
(cd "$out" && sha256sum "$name.tar.gz" >"$name.tar.gz.sha256")
cp target/release/dictate-bench "$out/dictate-bench-linux-x86_64"
echo "$out/$name.tar.gz"
