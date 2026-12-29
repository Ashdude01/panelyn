#!/bin/bash
# Installs the panel in a throwaway container and drives it through its API.
# /dist holds panel, agent, web/; /src is this repository.
set -u
FAILS=0
ok() { if [ "$2" = "$3" ]; then echo "PASS $1"; else echo "FAIL $1: expected '$3', got '$2'"; FAILS=$((FAILS + 1)); fi; }
has() { case "$2" in *"$3"*) echo "PASS $1" ;; *) echo "FAIL $1: '$3' not in: $(echo "$2" | head -c 300)"; FAILS=$((FAILS + 1)) ;; esac; }

. /etc/os-release
if [ "$ID" = ubuntu ]; then
    apt-get update -q >/dev/null && DEBIAN_FRONTEND=noninteractive apt-get install -y -q curl util-linux systemd >/dev/null
else
    dnf install -y -q util-linux procps-ng systemd >/dev/null
    command -v curl >/dev/null || dnf install -y -q curl-minimal >/dev/null
fi
install -m 0755 /src/tests/e2e/systemctl /usr/bin/systemctl
sh /src/installer/install.sh --from /dist >/var/log/e2e-install.log 2>&1
ok "installer finishes" $? 0 || tail -20 /var/log/e2e-install.log
install -m 0755 /src/tests/e2e/systemctl /usr/bin/systemctl
sleep 2

echo 'e2e admin password 123' | setpriv --reuid=panelyn --regid="$(id -g panelyn)" --clear-groups panel create-admin admin >/dev/null
B=http://127.0.0.1:8088/api/v1
JAR=/tmp/jar
api() { # method path [json]
    if [ $# -ge 3 ]; then
        curl -s -b $JAR -c $JAR -X "$1" -H 'x-panel-request: 1' -H 'content-type: application/json' --data "$3" -w ' %{http_code}' "$B$2"
    else
        curl -s -b $JAR -c $JAR -X "$1" -H 'x-panel-request: 1' -w ' %{http_code}' "$B$2"
    fi
}
totp() { # base32 secret
    local key counter hash offset
    key=$(printf '%s' "$1" | base32 -d | od -An -tx1 | tr -d ' \n')
    counter=$(printf '%016x' $(($(date +%s) / 30)))
    hash=$(printf "$(echo "$counter" | sed 's/../\\x&/g')" | openssl dgst -sha1 -mac HMAC -macopt "hexkey:$key" | awk '{print $NF}')
    offset=$((16#${hash:39:1}))
    printf '%06d' $(((16#${hash:$((offset * 2)):8} & 0x7fffffff) % 1000000))
}

reply=$(api POST /login '{"username":"admin","password":"e2e admin password 123"}')
has "password step asks for 2FA setup" "$reply" '"stage":"enroll"'
has "password alone is not enough" "$(api GET /sites)" ' 401'
secret=$(echo "$reply" | sed 's/.*"secret":"\([A-Z2-7]*\)".*/\1/')
has "code step signs in" "$(api POST /login/code "{\"code\":\"$(totp "$secret")\"}")" ' 200'

has "create first site" "$(api POST /sites '{"domain":"a.example.test"}')" ' 200'
has "create second site" "$(api POST /sites '{"domain":"b.example.test"}')" ' 200'
has "duplicate site is refused" "$(api POST /sites '{"domain":"a.example.test"}')" ' 409'
has "hostile domain is refused" "$(api POST /sites '{"domain":"a.test;id"}')" ' 422'
page() { curl -s -m 10 -w ' %{http_code}' -H "Host: $1" "http://127.0.0.1/$2"; }
has "PHP runs for site A" "$(page a.example.test '')" 'PHP 8.3'

A=/srv/panelyn/sites/a.example.test; BS=/srv/panelyn/sites/b.example.test
UA=$(stat -c %U $A/public); UB=$(stat -c %U $BS/public)
[ "$UA" != "$UB" ]; ok "sites have different Linux users" $? 0
setpriv --reuid="$UA" --regid="$(id -g "$UA")" --clear-groups cat $BS/public/index.php >/dev/null 2>&1
ok "site A's user cannot read site B" $? 1

api PUT '/sites/a.example.test/file?path=probe.php' "{\"content\":\"<?php echo @file_get_contents('$BS/public/index.php') === false ? 'BLOCKED' : 'LEAK'; echo ' ', get_current_user(), ' ', posix_getuid();\"}" >/dev/null
has "PHP of site A cannot read site B" "$(page a.example.test probe.php)" 'BLOCKED'
setpriv --reuid="$UA" --regid="$(id -g "$UA")" --clear-groups ln -s $BS/public/index.php $A/public/steal.txt
leak=$(page a.example.test steal.txt); case "$leak" in *"<title>b.example.test"* | *"header('Content-Type"*) leak=LEAK ;; *) leak=safe ;; esac
ok "web server does not serve a link into site B" "$leak" safe
has "file manager will not follow it either" "$(api GET '/sites/a.example.test/file?path=steal.txt')" ' 403'
has "path traversal is refused" "$(api GET '/sites/a.example.test/file?path=../../b.example.test/public/index.php')" ' 422'

has "write a file" "$(api PUT '/sites/a.example.test/file?path=hello.txt' '{"content":"namaste"}')" ' 200'
has "read it back" "$(api GET '/sites/a.example.test/file?path=hello.txt')" 'namaste'
has "web server serves it" "$(page a.example.test hello.txt)" 'namaste 200'
ok "new file belongs to the site user" "$(stat -c %U $A/public/hello.txt)" "$UA"
has "make a folder" "$(api POST '/sites/a.example.test/folder?path=img')" ' 200'
has "list files" "$(api GET '/sites/a.example.test/files')" '"name":"img"'
has "delete a file" "$(api DELETE '/sites/a.example.test/file?path=hello.txt')" ' 200'

has "add an alias" "$(api PUT /sites/a.example.test/aliases '{"aliases":["www.a.example.test"]}')" ' 200'
has "alias serves the site" "$(page www.a.example.test '')" 'PHP 8.3'
has "alias of another site is refused" "$(api PUT /sites/b.example.test/aliases '{"aliases":["www.a.example.test"]}')" ' 409'
has "issue a self-signed certificate" "$(api POST /sites/a.example.test/certificate '{"kind":"self_signed"}')" '"tls":true'
has "HTTPS serves PHP" "$(curl -sk -m 10 --resolve a.example.test:443:127.0.0.1 https://a.example.test/)" 'PHP 8.3'
has "suspend" "$(api PUT /sites/a.example.test/enabled '{"enabled":false}')" ' 200'
has "suspended site answers 503" "$(page a.example.test '')" ' 503'
api PUT /sites/a.example.test/enabled '{"enabled":true}' >/dev/null
has "resumed site works" "$(page a.example.test '')" ' 200'

mkdir -p /srv/panelyn/acme/.well-known/acme-challenge && echo challenge-ok >/srv/panelyn/acme/.well-known/acme-challenge/probe
has "certificate challenges come from the root-owned folder" "$(page a.example.test .well-known/acme-challenge/probe)" 'challenge-ok'
command -v certbot >/dev/null; ok "certbot is installed" $? 0

has "set a cron job" "$(api PUT /sites/a.example.test/cron '{"jobs":[{"schedule":"*/5 * * * *","command":"php -v"}]}')" ' 200'
has "read cron jobs" "$(api GET /sites/a.example.test/cron)" '"command":"php -v"'
has "cron line injection is refused" "$(api PUT /sites/a.example.test/cron '{"jobs":[{"schedule":"* * * * *","command":"a\nb"}]}')" ' 4'
has "access log" "$(api GET '/sites/a.example.test/logs?kind=access')" 'probe.php'

reply=$(api POST /databases '{"name":"shop"}')
has "create a database" "$reply" '"database":"pl_shop"'
pass=$(echo "$reply" | sed 's/.*"password":"\([A-Za-z0-9]*\)".*/\1/')
MYSQL_PWD="$pass" mariadb -u pl_shop -e 'create table pl_shop.t (i int)' 2>/dev/null
ok "new database user can use its database" $? 0
MYSQL_PWD="$pass" mariadb -u pl_shop -e 'select * from mysql.user' >/dev/null 2>&1
ok "and nothing else" $? 1
has "drop the database" "$(api DELETE /databases/shop)" ' 200'

has "git deploy" "$(api POST /sites/b.example.test/deploy '{"url":"https://github.com/octocat/Hello-World","branch":"master"}')" '"git_commit":"7fd1a60'
has "deployed file is served" "$(page b.example.test README)" 'Hello World'
has "non-https repository is refused" "$(api POST /sites/b.example.test/deploy '{"url":"file:///etc","branch":"master"}')" ' 422'

has "server overview" "$(api GET /overview)" '"name":"nginx"'
has "panel UI is served" "$(curl -sk https://127.0.0.1:8443/)" '<div id="root">'
has "no request without the CSRF header" "$(curl -s -b $JAR -X DELETE -w ' %{http_code}' $B/sites/a.example.test)" ' 403'

# --- backups ---
api PUT '/sites/a.example.test/file?path=note.txt' '{"content":"first version"}' >/dev/null
setpriv --reuid="$UA" --regid="$(id -g "$UA")" --clear-groups ln -sf /etc/hostname $A/public/outside
reply=$(api POST /backups/sites/a.example.test)
has "back up a site" "$reply" '"items"'
id=$(echo "$reply" | sed 's/.*"id":\([0-9]*\).*/\1/')
tar -tvzf /var/backups/panelyn/sites/a.example.test/$id.tar.gz | grep -q -- 'outside -> /etc/hostname'
ok "a planted link is stored as a link, not followed" $? 0
ok "backups are readable by root only" "$(stat -c %a /var/backups/panelyn)" 700
api PUT '/sites/a.example.test/file?path=note.txt' '{"content":"broken"}' >/dev/null
has "restore the backup" "$(api POST /backups/sites/a.example.test/$id)" ' 200'
has "old content is back" "$(page a.example.test note.txt)" 'first version'
has "PHP still works after restore" "$(page a.example.test '')" 'PHP 8.3'
ok "restored files belong to the site user" "$(stat -c %U $A/public/note.txt)" "$UA"
has "restoring a missing backup fails" "$(api POST /backups/sites/a.example.test/1)" ' 404'
has "delete a backup" "$(api DELETE /backups/sites/a.example.test/$id)" ' 200'
has "turn on daily backups" "$(api PUT /backups/sites/a.example.test '{"daily":true}')" ' 200'
has "daily setting is kept" "$(api GET /backups/sites/a.example.test)" '"daily":true'

api POST /databases '{"name":"keep"}' >/dev/null
mariadb -e 'create table pl_keep.t (v int); insert into pl_keep.t values (7)'
reply=$(api POST /backups/databases/keep)
has "back up a database" "$reply" '"items"'
id=$(echo "$reply" | sed 's/.*"id":\([0-9]*\).*/\1/')
mariadb -e 'delete from pl_keep.t'
has "restore the database" "$(api POST /backups/databases/keep/$id)" ' 200'
ok "database rows are back" "$(mariadb -N -e 'select v from pl_keep.t')" 7

# --- container apps ---
reply=$(api POST /sites/a.example.test/app '{"image":"nginx:alpine","port":80,"env":[{"name":"GREETING","value":"hello"}]}')
has "deploy a container" "$reply" '"app_image":"nginx:alpine"'
sleep 3
has "the site now serves the container" "$(page a.example.test '')" 'Welcome to nginx'
has "container is reported running" "$(api GET /sites/a.example.test/app)" '"running":true'
has "container logs" "$(api GET /sites/a.example.test/app/logs)" 'GET /'
name=$UA
ok "root inside the container is not root outside" "$(ps -o user= -p "$(podman inspect --format '{{.State.Pid}}' $name)" | tr -d ' ' | grep -c '^root$')" 0
podman port $name | grep -q '127.0.0.1'; ok "container port is only on loopback" $? 0
has "a bad image name is refused" "$(api POST /sites/a.example.test/app '{"image":"-v/:/host","port":80}')" ' 422'
has "a missing image keeps the old one running" "$(api POST /sites/a.example.test/app '{"image":"docker.io/library/nginx:no-such-tag","port":80}')" ' 502'
has "still serving" "$(page a.example.test '')" 'Welcome to nginx'
has "remove the container" "$(api DELETE /sites/a.example.test/app)" ' 200'
has "PHP serves the site again" "$(page a.example.test '')" 'PHP 8.3'

# --- deploy on push ---
reply=$(api POST /sites/b.example.test/hook)
has "turn on deploy on push" "$reply" '"secret"'
secret=$(echo "$reply" | sed 's/.*"secret":"\([A-Za-z0-9]*\)".*/\1/')
push() { # signature body
    curl -s -w ' %{http_code}' -X POST -H "x-hub-signature-256: sha256=$1" --data "$2" "$B/hooks/git/b.example.test"
}
body='{"ref":"refs/heads/master"}'
sig=$(printf '%s' "$body" | openssl dgst -sha256 -hmac "$secret" | awk '{print $NF}')
has "a push with a wrong signature is refused" "$(push 0000 "$body")" ' 404'
rm_target=$BS/public/README
setpriv --reuid="$UB" --regid="$(id -g "$UB")" --clear-groups rm -f "$rm_target"
has "a signed push is accepted" "$(push "$sig" "$body")" ' 202'
for _ in $(seq 40); do [ -f "$rm_target" ] && break; sleep 1; done
[ -f "$rm_target" ]; ok "and the site is deployed again" $? 0

# --- backup download ---
reply=$(api POST /backups/sites/b.example.test)
id=$(echo "$reply" | sed 's/.*"id":\([0-9]*\).*/\1/')
curl -s -b $JAR -o /tmp/dl.tar.gz "$B/backups/sites/b.example.test/$id"
cmp -s /tmp/dl.tar.gz /var/backups/panelyn/sites/b.example.test/$id.tar.gz
ok "a downloaded backup is identical" $? 0
has "download needs a session" "$(curl -s -o /dev/null -w '%{http_code}' "$B/backups/sites/b.example.test/$id")" '401'
# Larger than one piece of the agent protocol.
setpriv --reuid="$UB" --regid="$(id -g "$UB")" --clear-groups head -c 3000000 /dev/urandom >$BS/public/big.bin 2>/dev/null || { head -c 3000000 /dev/urandom >$BS/public/big.bin; chown "$UB" $BS/public/big.bin; }
reply=$(api POST /backups/sites/b.example.test)
id=$(echo "$reply" | sed 's/[^0-9]*"items":\[{"id":\([0-9]*\).*/\1/; s/.*"items":\[{"id":\([0-9]*\).*/\1/')
curl -s -b $JAR -o /tmp/big.tar.gz "$B/backups/sites/b.example.test/$id"
cmp -s /tmp/big.tar.gz /var/backups/panelyn/sites/b.example.test/$id.tar.gz
ok "a large backup downloads intact" $? 0

# --- app storage ---
reply=$(api POST /sites/a.example.test/app '{"image":"nginx:alpine","port":80,"data":"/usr/share/nginx/html"}')
has "deploy with a data folder" "$reply" '"app_data":"/usr/share/nginx/html"'
sleep 2
ctr=$UA
podman exec "$ctr" sh -c 'echo persisted > /usr/share/nginx/html/keep.txt'
api POST /sites/a.example.test/app '{"image":"nginx:alpine","port":80,"data":"/usr/share/nginx/html"}' >/dev/null
sleep 2
has "data survives a redeploy" "$(page a.example.test keep.txt)" 'persisted'
has "a data path with options is refused" "$(api POST /sites/a.example.test/app '{"image":"nginx:alpine","port":80,"data":"/x:ro"}')" ' 422'
api DELETE /sites/a.example.test/app >/dev/null

# --- WordPress ---
has "create a site for WordPress" "$(api POST /sites '{"domain":"wp.example.test"}')" ' 200'
has "install WordPress" "$(api POST /sites/wp.example.test/wordpress)" '"database":"pl_wp_'
has "WordPress setup page opens" "$(page wp.example.test wp-admin/install.php)" 'WordPress'
ok "wp-config is private" "$(stat -c %a /srv/panelyn/sites/wp.example.test/public/wp-config.php)" 600
has "a second install is refused" "$(api POST /sites/wp.example.test/wordpress)" ' 409'
has "and an existing site is never overwritten" "$(api POST /sites/b.example.test/wordpress)" ' 409'

has "delete site" "$(api DELETE /sites/b.example.test)" ' 200'
[ ! -e $BS ]; ok "its files are gone" $? 0
id "$UB" >/dev/null 2>&1; ok "its user is gone" $? 1
has "site A still works" "$(page a.example.test '')" ' 200'

kill "$(cat /run/e2e-panelyn.pid)"; sleep 1
has "sites keep working while the panel is stopped" "$(page a.example.test '')" ' 200'
echo "FAILURES $FAILS"
[ $FAILS -gt 0 ] && tail -n 8 /var/log/e2e-panelyn*.log /var/log/panelyn-audit.log
exit $FAILS
