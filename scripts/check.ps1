# Run all checks in Docker: powershell -File scripts/check.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
docker build -t hosting-panel-dev "$root/scripts"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
docker run --rm -v "${root}:/work" -v hosting-panel-cargo:/usr/local/cargo/registry -e CARGO_TARGET_DIR=/tmp/target hosting-panel-dev sh scripts/check.sh
exit $LASTEXITCODE
