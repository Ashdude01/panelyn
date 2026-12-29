# Builds the install package: powershell -File scripts/release.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
npm --prefix "$root/web" run build
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
docker build -q -t hosting-panel-dev "$root/scripts"
docker run --rm -v "${root}:/work" -v hosting-panel-cargo:/usr/local/cargo/registry -v hosting-panel-target:/tmp/target -e CARGO_TARGET_DIR=/tmp/target hosting-panel-dev sh scripts/release.sh
exit $LASTEXITCODE
