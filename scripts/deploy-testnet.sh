#!/usr/bin/env bash
# Builds both contracts and deploys them to testnet in the order given in
# SPEC.md ("Deployment order"), then writes every id to
# deployments/<network>.json.
#
# Needs the Stellar CLI (stellar 28+) and network access. Identities are kept
# in the Stellar CLI's own key store, never in this repo; missing ones are
# generated and funded by Friendbot.
#
# Testnet only. The token is a test USDC issued by the admin identity and
# wrapped in its Stellar Asset Contract (see docs/DECISIONS.md).
#
# Environment (all optional):
#   STELLAR_NETWORK   network name from the CLI config      (default: testnet)
#   ADMIN             identity that deploys and administers (default: solaroll-admin)
#   GATEWAY           identity the meter gateway signs with (default: solaroll-gateway)
set -euo pipefail

cd "$(dirname "$0")/.."

NETWORK="${STELLAR_NETWORK:-testnet}"
ADMIN="${ADMIN:-solaroll-admin}"
GATEWAY="${GATEWAY:-solaroll-gateway}"
WASM_DIR="target/wasm32v1-none/release"
OUT="deployments/${NETWORK}.json"

if [ "$NETWORK" = "mainnet" ] || [ "$NETWORK" = "pubnet" ]; then
  echo "error: this script is for test networks only" >&2
  exit 1
fi

log() { printf '\n==> %s\n' "$*" >&2; }

# Prints the address of identity $1, generating and funding it if missing.
identity() {
  if ! stellar keys address "$1" >/dev/null 2>&1; then
    log "generating and funding identity $1"
    stellar keys generate "$1" --network "$NETWORK" --fund >/dev/null
  fi
  stellar keys address "$1"
}

deploy() {
  local name="$1"
  shift
  log "deploying $name"
  stellar contract deploy \
    --wasm "$WASM_DIR/solaroll_${name}.wasm" \
    --source-account "$ADMIN" \
    --network "$NETWORK" \
    -- "$@"
}

log "building contracts"
stellar contract build

ADMIN_ADDRESS="$(identity "$ADMIN")"
GATEWAY_ADDRESS="$(identity "$GATEWAY")"

USDC_ASSET="USDC:${ADMIN_ADDRESS}"
log "deploying the Stellar Asset Contract for $USDC_ASSET"
if ! USDC_ID="$(stellar contract asset deploy --asset "$USDC_ASSET" \
  --source-account "$ADMIN" --network "$NETWORK" 2>/dev/null)"; then
  # Already deployed by an earlier run: the id is derived from the asset.
  USDC_ID="$(stellar contract id asset --asset "$USDC_ASSET" --network "$NETWORK")"
fi

REVENUE_ID="$(deploy revenue --admin "$ADMIN_ADDRESS" --token "$USDC_ID")"
METER_ID="$(deploy meter --admin "$ADMIN_ADDRESS" --token "$USDC_ID" \
  --revenue "$REVENUE_ID" --gateway "$GATEWAY_ADDRESS")"

log "linking the revenue contract to the meter contract"
stellar contract invoke --id "$REVENUE_ID" --source-account "$ADMIN" --network "$NETWORK" \
  -- set_meter_contract --meter_contract "$METER_ID" >/dev/null

mkdir -p deployments
cat > "$OUT" <<JSON
{
  "network": "$NETWORK",
  "deployed_at": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
  "admin": "$ADMIN_ADDRESS",
  "gateway": "$GATEWAY_ADDRESS",
  "usdc": { "asset": "$USDC_ASSET", "contract": "$USDC_ID" },
  "revenue": "$REVENUE_ID",
  "meter": "$METER_ID"
}
JSON
log "wrote $OUT"
cat "$OUT"
