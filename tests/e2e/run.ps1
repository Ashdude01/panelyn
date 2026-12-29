# Build and test on both supported systems: powershell -File tests/e2e/run.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
npm --prefix "$root/web" run build
docker build -q -t hosting-panel-dev "$root/scripts"
docker run --rm -v "${root}:/work" -v hosting-panel-cargo:/usr/local/cargo/registry -v hosting-panel-target:/tmp/target -v hosting-panel-dist:/dist -e CARGO_TARGET_DIR=/tmp/target hosting-panel-dev sh -c "cargo build -q --release --workspace && cp /tmp/target/release/panel /tmp/target/release/agent /dist/ && rm -rf /dist/web && cp -r web/dist /dist/web"
$failed = 0
foreach ($image in "ubuntu:24.04", "almalinux:10") {
    "== $image"
    # Podman inside the test container needs these three flags. Test machines only.
    docker run --rm --privileged --cgroupns=host -v /var/lib/containers -v hosting-panel-dist:/dist:ro -v "${root}:/src:ro" $image bash /src/tests/e2e/run.sh
    if ($LASTEXITCODE -ne 0) { $failed = 1 }
}
exit $failed
