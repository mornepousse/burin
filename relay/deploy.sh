#!/usr/bin/env bash
# Puts the report relay (relay/worker.js) on Cloudflare: the Worker, its mail binding, the author's
# address as a secret, and the route https://$ZONE/api/report. From anywhere:
#   CLOUDFLARE_API_TOKEN=... CLOUDFLARE_ACCOUNT_ID=... relay/deploy.sh
# Run without them, it asks for the key and the account id (any shell, fish too).
# With DRY_RUN=1 it only reads: checks the key, finds the zone and says what it would do.
# The relay's counts (reports per network, per hour and per day, for everybody) are kept in a Workers KV
# namespace, binding LIMITS, so that every copy of the relay shares them: this script finds the
# namespace "$NAME-limits" or makes it (the key needs Workers KV Storage: Edit). RELAY_NO_KV=1 leaves it
# out, and the relay then counts per running copy only, which stops little.
# These counts are approximate: KV is read, then written (two reports at once can both pass) and it is
# eventually consistent (another data centre may see an old count for a short while). So a limit can be
# overshot a little. And a few networks can fill the total for everybody: the effect is only that
# reports are delayed until the next hour or day, never lost mail or a flood.
# A Rate Limiting binding BURST (3 reports a minute per network) is added too, with the fixed
# namespace id 4210 (a plain number, nothing to create). RELAY_BURST_ID=<whole number> chooses another
# id; RELAY_NO_BURST=1 leaves the binding out.
# The address comes from a file kept off the repository (.backup/report-email); it must be a
# verified destination of the zone's Email Routing, and Email Routing must be on.
set -uo pipefail
cd "$(dirname "$0")/.."
if [ -z "${CLOUDFLARE_API_TOKEN:-}" ]; then
    [ -t 0 ] || { echo "STOPPED: CLOUDFLARE_API_TOKEN isn't set" >&2; exit 1; }
    read -rsp "Cloudflare key (API token, hidden as you type or paste): " CLOUDFLARE_API_TOKEN
    echo
fi
if [ -z "${CLOUDFLARE_ACCOUNT_ID:-}" ]; then
    [ -t 0 ] || { echo "STOPPED: CLOUDFLARE_ACCOUNT_ID isn't set" >&2; exit 1; }
    read -rp "Cloudflare account id: " CLOUDFLARE_ACCOUNT_ID
fi
CLOUDFLARE_API_TOKEN=$(tr -d ' \r\n' <<< "$CLOUDFLARE_API_TOKEN")
CLOUDFLARE_ACCOUNT_ID=$(tr -d ' \r\n' <<< "$CLOUDFLARE_ACCOUNT_ID")
[ -n "$CLOUDFLARE_API_TOKEN" ] && [ -n "$CLOUDFLARE_ACCOUNT_ID" ] || { echo "STOPPED: the key and the account id are both needed" >&2; exit 1; }
ZONE=${RELAY_ZONE:-burin.cc}
NAME=${RELAY_NAME:-burin-relay}
FROM=${RELAY_FROM:-reports@$ZONE}
REPORT_FILE=${BURIN_REPORT_EMAIL_FILE:-.backup/report-email}
API=https://api.cloudflare.com/client/v4
# The key goes to curl through a file only this user can read (curl -H @file), never on its command
# line, where every other user of the computer can see it in the list of programs running.
AUTH_FILE=$(umask 077; mktemp)
meta=
trap 'rm -f "$AUTH_FILE" "$meta"' EXIT
printf 'Authorization: Bearer %s\n' "$CLOUDFLARE_API_TOKEN" > "$AUTH_FILE"

fail() { echo "STOPPED: $*" >&2; exit 1; }
# Reads a Cloudflare answer on stdin: prints the errors and fails, or prints the field asked for.
answer() {
    python3 -c '
import json, sys
want = sys.argv[1]
try:
    d = json.load(sys.stdin)
except Exception:
    print("not an answer from Cloudflare", file=sys.stderr); sys.exit(1)
if not d.get("success"):
    for e in d.get("errors") or []:
        print("Cloudflare: %s (%s)" % (e.get("message"), e.get("code")), file=sys.stderr)
    sys.exit(1)
r = d.get("result")
if want == "zone":
    print(r[0]["id"] if r else "")
elif want.startswith("kv:"):
    # The id of the store with that title; "-" when this page is empty (no more pages); "" otherwise.
    print(next((x["id"] for x in r or [] if x.get("title") == want[3:]), "" if r else "-"))
elif want == "id":
    print(r["id"])
elif want == "routes":
    print("\n".join(x.get("pattern", "") for x in r or []))
' "$1"
}

[ -f "$REPORT_FILE" ] || fail "no address file at $REPORT_FILE"
TO=$(tr -d ' \n' < "$REPORT_FILE")
[ -n "$TO" ] || fail "the address file is empty"

echo "1. Checking the key..."
# An account's key (cfat_...) or a user's key.
curl -sS "$API/accounts/$CLOUDFLARE_ACCOUNT_ID/tokens/verify" -H "@$AUTH_FILE" | answer ok >/dev/null 2>&1 \
    || curl -sS "$API/user/tokens/verify" -H "@$AUTH_FILE" | answer ok >/dev/null \
    || fail "the key isn't accepted"
echo "   ok"

echo "2. Finding $ZONE..."
zone_id=$(curl -sS "$API/zones?name=$ZONE" -H "@$AUTH_FILE" | answer zone) || fail "can't read the zone"
[ -n "$zone_id" ] || fail "$ZONE isn't on this account"
echo "   ok"

# Mail can only leave from a domain whose Email Routing is on: then its MX records point to
# Cloudflare's mail servers (checked over DNS, which the key can't read).
mx=$(curl -sS -H 'accept: application/dns-json' "https://cloudflare-dns.com/dns-query?name=$ZONE&type=MX")
if ! grep -q 'mx.cloudflare.net' <<< "$mx"; then
    echo "   WARNING: Email Routing isn't on for $ZONE (no Cloudflare MX record): the relay can't send mail."
    echo "   In the Cloudflare dashboard: $ZONE > Email > Email Routing > Enable, accept the DNS records,"
    echo "   then add and confirm your address under Destination addresses."
fi

pattern="$ZONE/api/report"
routes=$(curl -sS "$API/zones/$zone_id/workers/routes" -H "@$AUTH_FILE" | answer routes) || fail "can't read the routes"

kv_id=
if [ "${RELAY_NO_KV:-}" != 1 ]; then
    echo "   Looking for the counts' store $NAME-limits..."
    # The list comes in pages of 100: read them until the store is found or the pages end.
    for page in $(seq 1 50); do
        found=$(curl -sS "$API/accounts/$CLOUDFLARE_ACCOUNT_ID/storage/kv/namespaces?per_page=100&page=$page" -H "@$AUTH_FILE" \
            | answer "kv:$NAME-limits") \
            || fail "can't read the KV stores (the key needs Workers KV Storage: Edit; or RELAY_NO_KV=1 to go without)"
        case "$found" in
            "") ;;
            "-") break ;;
            *) kv_id=$found; break ;;
        esac
    done
    if [ -z "$kv_id" ] && [ "${DRY_RUN:-}" != 1 ]; then
        kv_id=$(curl -sS -X POST "$API/accounts/$CLOUDFLARE_ACCOUNT_ID/storage/kv/namespaces" -H "@$AUTH_FILE" -H "Content-Type: application/json" \
            --data "{\"title\":\"$NAME-limits\"}" | answer id) || fail "the KV store wasn't made"
    fi
else
    echo "   WARNING: no KV store: the relay will count reports per running copy only, which stops little."
fi
case "$kv_id" in *[!0-9a-f]*) fail "odd KV store id" ;; esac
limit_bindings=
[ -n "$kv_id" ] && limit_bindings=",
             {\"type\":\"kv_namespace\",\"name\":\"LIMITS\",\"namespace_id\":\"$kv_id\"}"
burst_id=${RELAY_BURST_ID:-4210}
case "$burst_id" in *[!0-9]* | "") fail "RELAY_BURST_ID must be a whole number" ;; esac
if [ "${RELAY_NO_BURST:-}" != 1 ]; then
    limit_bindings="$limit_bindings,
             {\"type\":\"ratelimit\",\"name\":\"BURST\",\"namespace_id\":\"$burst_id\",\"simple\":{\"limit\":3,\"period\":60}}"
fi

if [ "${DRY_RUN:-}" = 1 ]; then
    echo "Would upload the Worker $NAME (mail from $FROM to the address in $REPORT_FILE)."
    if grep -qxF "$pattern" <<< "$routes"; then echo "The route $pattern is already there."; else echo "Would add the route $pattern."; fi
    exit 0
fi

echo "3. Uploading the Worker $NAME..."
meta=$(umask 077; mktemp)
cat > "$meta" <<EOF
{"main_module":"worker.js","compatibility_date":"2026-11-01","observability":{"enabled":true},
 "bindings":[{"type":"send_email","name":"MAIL"},
             {"type":"plain_text","name":"REPORT_FROM","text":"$FROM"},
             {"type":"secret_text","name":"REPORT_TO","text":"$TO"}$limit_bindings]}
EOF
curl -sS -X PUT "$API/accounts/$CLOUDFLARE_ACCOUNT_ID/workers/scripts/$NAME" -H "@$AUTH_FILE" \
    -F "metadata=@$meta;type=application/json" \
    -F "worker.js=@relay/worker.js;type=application/javascript+module" | answer ok >/dev/null \
    || fail "the Worker wasn't uploaded (is Email Routing on for $ZONE?)"
echo "   ok"

echo "4. Route $pattern..."
if grep -qxF "$pattern" <<< "$routes"; then
    echo "   already there"
else
    curl -sS -X POST "$API/zones/$zone_id/workers/routes" -H "@$AUTH_FILE" -H "Content-Type: application/json" \
        --data "{\"pattern\":\"$pattern\",\"script\":\"$NAME\"}" | answer ok >/dev/null \
        || fail "the route wasn't added"
    echo "   ok"
fi

echo "Done. Try it:"
echo "  curl -X POST https://$pattern -H 'Content-Type: application/json' -d '{\"title\":\"Essai\",\"text\":\"Premier message\"}'"
