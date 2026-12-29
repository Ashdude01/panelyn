#!/bin/bash
# A throwaway panel for trying the UI by hand: http://127.0.0.1:18080
# The admin below exists only inside this disposable container.
set -eu
apt-get update -q >/dev/null && DEBIAN_FRONTEND=noninteractive apt-get install -y -q curl util-linux systemd >/dev/null 2>&1
install -m 0755 /src/tests/e2e/systemctl /usr/bin/systemctl
sh /src/installer/install.sh --from /dist >/var/log/e2e-install.log 2>&1
install -m 0755 /src/tests/e2e/systemctl /usr/bin/systemctl
echo 'local-test-password-1' | setpriv --reuid=panelyn --regid="$(id -g panelyn)" --clear-groups panel create-admin admin
printf 'server { listen 8080; location / { proxy_pass http://127.0.0.1:8088; proxy_read_timeout 310s; } }\n' >/etc/nginx/conf.d/zz-demo.conf
nginx -s reload
echo READY
sleep infinity
