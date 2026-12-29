#!/bin/sh
# Builds release/panelyn-VERSION-x86_64.tar.gz inside the dev container.
# Needs web/dist built first with `npm run build` (not the demo build).
set -eu
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
name=panelyn-$version-x86_64
cargo build --quiet --release --workspace
stage=/tmp/stage/panelyn
rm -rf /tmp/stage && mkdir -p "$stage" release
cp "$CARGO_TARGET_DIR/release/panel" "$CARGO_TARGET_DIR/release/agent" installer/install.sh "$stage/"
cp -r web/dist "$stage/web"
chmod 0755 "$stage/panel" "$stage/agent" "$stage/install.sh"
tar -C /tmp/stage -czf "release/$name.tar.gz" panelyn
(cd release && sha256sum "$name.tar.gz" >"$name.tar.gz.sha256")
echo "release/$name.tar.gz"
