#!/bin/sh
# Finds out whether this machine can use CMU's Course Web Service (s3svc.andrew.cmu.edu), which answers only to
# allow-listed hosts and approved service accounts.
#
#   probe_course_web_service.sh reach   no credentials: does the host answer, and what does it ask for?
#   probe_course_web_service.sh auth    signs in as scottylabs-svc with CMU_LDAP_PASSWORD from the environment
#
# The log of a run is public. It prints status codes, a few response headers and the start of each body, never the
# password, a request header or a cookie.
set -u

HOST=s3svc.andrew.cmu.edu
ACCOUNT=scottylabs-svc
# Where a service like this usually keeps its index or its description.
PATHS="/ /robots.txt /api /rest /services /ws /course /courses /swagger-ui.html /openapi.json /v1"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# One request: prints the status, where it went, and the response headers that say what the service is.
# $1 label, $2 url, the rest are extra curl options.
request() {
  label=$1
  url=$2
  shift 2
  : >"$work/headers"
  : >"$work/body"
  status=$(curl -sS -m 15 -o "$work/body" -D "$work/headers" \
    -A "scottylabs-courses (Course Web Service probe)" \
    -w '%{http_code} ip=%{remote_ip} time=%{time_total}s size=%{size_download}' "$@" "$url" 2>"$work/error") || true
  echo "$label $url -> ${status:-no response}"
  if [ -s "$work/error" ]; then
    sed 's/^/    curl: /' "$work/error" | head -3
  fi
  grep -iE '^(server|content-type|www-authenticate|location|allow|x-powered-by):' "$work/headers" | tr -d '\r' | sed 's/^/    /'
  if [ -s "$work/body" ]; then
    head -c "${SNIPPET:-300}" "$work/body" | tr -c '[:print:]\n' '?' | tr '\n' ' ' | sed 's/^/    body: /'
    echo
  fi
  code=${status%% *}
}

reach() {
  echo "== Without credentials (ip= is the address the name resolved to)"
  request "GET" "http://$HOST/"
  for path in $PATHS; do
    request "GET" "https://$HOST$path"
    sleep 1
  done
}

auth() {
  if [ -z "${CMU_LDAP_PASSWORD:-}" ]; then
    echo "CMU_LDAP_PASSWORD is not set: the CI profile did not provide the $ACCOUNT password."
    exit 1
  fi
  echo "The $ACCOUNT password is present."
  # A netrc file keeps the password off the command line. --anyauth sends it only in answer to the server's own
  # challenge, and only over HTTPS.
  umask 077
  printf 'machine %s login %s password %s\n' "$HOST" "$ACCOUNT" "$CMU_LDAP_PASSWORD" >"$work/netrc"

  echo "== Signed in as $ACCOUNT"
  tried=0
  for path in $PATHS; do
    request "GET (no credentials)" "https://$HOST$path"
    case $code in
    401)
      # At most four signed-in requests, and none after a refusal, so a wrong password cannot lock the account.
      [ "$tried" -lt 4 ] || continue
      tried=$((tried + 1))
      SNIPPET=600 request "GET (as $ACCOUNT)" "https://$HOST$path" --anyauth --netrc-file "$work/netrc"
      if [ "$code" = 401 ] || [ "$code" = 403 ]; then
        echo "The service refused $ACCOUNT ($code). Stopping here."
        exit 1
      fi
      ;;
    000)
      echo "The host does not answer from this machine; nothing to sign in to."
      exit 1
      ;;
    esac
    sleep 1
  done
  if [ "$tried" = 0 ]; then
    echo "Nothing asked for credentials at these paths; the answers above say what the service expects instead."
  fi
}

case ${1:-} in
reach) reach ;;
auth) auth ;;
*)
  echo "usage: $0 reach|auth" >&2
  exit 2
  ;;
esac
