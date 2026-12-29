#!/bin/sh
# Installs the panel on Ubuntu 24.04 or AlmaLinux 10.
# Usage: sudo sh install.sh --from DIR     (DIR holds panel, agent and web/)
# Only run this on a fresh server or VM. It is not yet a signed release.
set -eu

FROM=""
while [ $# -gt 0 ]; do
    case "$1" in
        --from) FROM="$2"; shift 2 ;;
        *) echo "installer.error.usage" >&2; exit 2 ;;
    esac
done
[ "$(id -u)" = 0 ] || { echo "Run as root. / root से चलाएँ।" >&2; exit 1; }
[ -x "$FROM/panel" ] && [ -x "$FROM/agent" ] && [ -f "$FROM/web/index.html" ] \
    || { echo "--from must hold panel, agent and web/. / --from में panel, agent और web/ होने चाहिए।" >&2; exit 1; }

. /etc/os-release
case "$ID:$VERSION_ID" in
    ubuntu:24.04) FAMILY=deb ;;
    almalinux:10*) FAMILY=rpm ;;
    *) echo "This Linux version is not supported. / यह Linux वर्ज़न सपोर्ट नहीं है।" >&2; exit 1 ;;
esac

if [ "$FAMILY" = deb ]; then
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -q
    apt-get install -y -q nginx php8.3-fpm php8.3-mysql php8.3-xml php8.3-mbstring php8.3-curl php8.3-gd php8.3-zip curl mariadb-server openssl git cron procps certbot podman uidmap slirp4netns
    PHP_UNIT=php8.3-fpm; CRON_UNIT=cron
else
    dnf install -y -q nginx php-fpm php-mysqlnd php-xml php-mbstring php-gd mariadb-server openssl git cronie procps-ng util-linux tar gzip podman
    # certbot comes from EPEL, the Fedora project's repository for this family.
    dnf install -y -q epel-release && dnf install -y -q certbot
    PHP_UNIT=php-fpm; CRON_UNIT=crond
fi

# A range of unprivileged IDs for containers' user namespaces.
for file in /etc/subuid /etc/subgid; do
    grep -q '^containers:' "$file" 2>/dev/null || echo 'containers:2147483647:2147483648' >>"$file"
done

id panelyn >/dev/null 2>&1 || useradd --system --user-group --no-create-home --home-dir /var/lib/panelyn --shell /usr/sbin/nologin panelyn
PANEL_UID=$(id -u panelyn); PANEL_GID=$(id -g panelyn)

install -m 0755 "$FROM/panel" /usr/local/bin/panel
install -m 0755 "$FROM/agent" /usr/local/bin/panel-agent
mkdir -p /usr/share/panelyn/web
cp -R "$FROM/web/." /usr/share/panelyn/web/
chmod -R a+rX /usr/share/panelyn
install -d -m 0700 -o panelyn -g panelyn /var/lib/panelyn
install -d -m 0755 /srv/panelyn /srv/panelyn/sites /srv/panelyn/acme
install -d -m 0700 /var/backups/panelyn /var/lib/panelyn-agent
echo 'd /run/panelyn-php 0755 root root -' > /etc/tmpfiles.d/panelyn.conf
install -d -m 0755 /run/panelyn-php

cat > /etc/systemd/system/panelyn-agent.service <<UNIT
[Unit]
Description=Panel root agent
After=network.target

[Service]
ExecStart=/usr/local/bin/panel-agent --panel-uid $PANEL_UID --panel-gid $PANEL_GID
Restart=always
RestartSec=2
UMask=0027

[Install]
WantedBy=multi-user.target
UNIT

cat > /etc/systemd/system/panelyn.service <<UNIT
[Unit]
Description=Panel web service
After=panelyn-agent.service
Wants=panelyn-agent.service

[Service]
User=panelyn
ExecStart=/usr/local/bin/panel serve --web /usr/share/panelyn/web
Restart=always
RestartSec=2
UMask=0077
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true
ReadWritePaths=/var/lib/panelyn

[Install]
WantedBy=multi-user.target
UNIT

# HTTPS for the panel itself, on 8443. Replace this certificate with a real one.
install -d -m 0700 /etc/panelyn
[ -f /etc/panelyn/key.pem ] || openssl req -x509 -newkey rsa:2048 -nodes -days 825 -subj "/CN=$(cat /etc/hostname 2>/dev/null || echo panel)" \
    -keyout /etc/panelyn/key.pem -out /etc/panelyn/cert.pem 2>/dev/null
cat > /etc/nginx/conf.d/00-panelyn-ui.conf <<'NGINX'
server {
    listen 8443 ssl;
    listen [::]:8443 ssl;
    server_name _;
    ssl_certificate /etc/panelyn/cert.pem;
    ssl_certificate_key /etc/panelyn/key.pem;
    ssl_protocols TLSv1.2 TLSv1.3;
    server_tokens off;
    client_max_body_size 1m;
    add_header Strict-Transport-Security "max-age=31536000" always;
    location / {
        proxy_pass http://127.0.0.1:8088;
        proxy_set_header Host $host;
        proxy_read_timeout 310s;
    }
}
NGINX

# SELinux stays on; tell it what the panel needs. Not yet verified on a real server.
if command -v selinuxenabled >/dev/null 2>&1 && selinuxenabled; then
    dnf install -y -q policycoreutils-python-utils
    semanage fcontext -a -t httpd_sys_rw_content_t '/srv/panelyn/sites/[^/]+/(public|private)(/.*)?' 2>/dev/null || true
    semanage fcontext -a -t httpd_sys_content_t '/srv/panelyn/acme(/.*)?' 2>/dev/null || true
    semanage fcontext -a -t httpd_log_t '/srv/panelyn/sites/[^/]+/logs(/.*)?' 2>/dev/null || true
    semanage port -a -t http_port_t -p tcp 8443 2>/dev/null || true
    setsebool -P httpd_can_network_connect 1
    restorecon -R /srv/panelyn
fi
if command -v firewall-cmd >/dev/null 2>&1 && firewall-cmd --state >/dev/null 2>&1; then
    firewall-cmd -q --permanent --add-service=http --add-service=https --add-port=8443/tcp
    firewall-cmd -q --reload
fi
if command -v ufw >/dev/null 2>&1 && ufw status | grep -q '^Status: active'; then
    ufw allow 80/tcp; ufw allow 443/tcp; ufw allow 8443/tcp
fi

systemctl daemon-reload
# Brings containers back after a reboot.
systemctl enable podman-restart.service >/dev/null 2>&1 || true
for unit in mariadb "$PHP_UNIT" nginx "$CRON_UNIT" panelyn-agent panelyn; do
    systemctl enable "$unit" >/dev/null 2>&1 || true
    systemctl reload-or-restart "$unit"
done

cat <<DONE

Installed. Create the first admin (the password is read from the keyboard):
इंस्टॉल हो गया। पहला admin बनाएँ:

  read -rs P; printf '%s\n' "\$P" | sudo -u panelyn /usr/local/bin/panel create-admin admin; unset P

Then open https://SERVER-ADDRESS:8443
DONE
