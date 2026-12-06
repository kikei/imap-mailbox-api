#!/usr/bin/env bash
# End-to-end test: runs e2e.py against a throwaway Dovecot container.
# Needs Docker (or Podman with CONTAINER_ENGINE=podman), openssl, cargo
# and python3. Touches no real mailbox.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
image=docker.io/dovecot/dovecot:2.4.5
name=imap-mailbox-api-e2e
engine=${CONTAINER_ENGINE:-docker}
port=31993
work=$(mktemp -d)

cleanup() {
  "$engine" rm -f "$name" >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT

# Throwaway CA and a server certificate for localhost.
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes \
  -days 1 -subj /CN=e2e-ca -keyout "$work/ca.key" -out "$work/ca.crt" \
  -addext basicConstraints=critical,CA:TRUE \
  -addext keyUsage=critical,keyCertSign 2>/dev/null
openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes \
  -subj /CN=localhost -keyout "$work/tls.key" -out "$work/tls.csr" \
  2>/dev/null
printf '%s\n' subjectAltName=DNS:localhost basicConstraints=CA:FALSE \
  extendedKeyUsage=serverAuth subjectKeyIdentifier=hash \
  authorityKeyIdentifier=keyid,issuer >"$work/ext.cnf"
openssl x509 -req -in "$work/tls.csr" -CA "$work/ca.crt" \
  -CAkey "$work/ca.key" -CAcreateserial -days 1 -out "$work/tls.crt" \
  -extfile "$work/ext.cnf" 2>/dev/null
chmod 644 "$work/tls.key" # read by the container's vmail user

"$engine" run -d --rm --name "$name" -p "127.0.0.1:$port:31993" \
  -e USER_PASSWORD=test-password \
  -v "$work/tls.crt:/etc/dovecot/ssl/tls.crt:ro,Z" \
  -v "$work/tls.key:/etc/dovecot/ssl/tls.key:ro,Z" \
  "$image" >/dev/null

(cd "$root" && cargo build --quiet)
python3 -I "$here/e2e.py" "$root/target/debug/imap-mailbox-api" \
  "$work/ca.crt" "$port"
