#!/usr/bin/bash
# safety purpose, stop any execute any command that encounter error
set -euo pipefail

# Extract the number and add 1 to get Raft node IDs 1, 2, 3...

# The StatefulSet hostname will be like "raft-0", "raft-1", etc.
ORDINAL=${HOSTNAME##*-}
NODE_ID=$((ORDINAL + 1))

# PORT=8000
PORT="${RAFT_PORT:-8000}"
INITIAL_CLUSTER_SIZE="${INITIAL_CLUSTER_SIZE:-3}"
CONTACT_NODE_ADDRESS="${CONTACT_NODE_ADDRESS:-raft-client:${PORT}}"
ADVERTISE_ADDR="${HOSTNAME}.raft-svc:${PORT}"

# The PEERS environment variable should be passed in via ConfigMap
# Example: 1=raft-0.raft-svc.raft.svc.cluster.local:8000,2=...
if [ -z "${PEERS:-}" ]; then
    echo "PEERS environment variable not set! Please mount it via ConfigMap."
    exit 1
fi

args=(
    /app/target/debug/server
    --id "$NODE_ID"
    --ip "0.0.0.0"
    --port "$PORT"
    --peers "$PEERS"
    --advertise-addr "$ADVERTISE_ADDR"
)

if [ "$NODE_ID" -gt "$INITIAL_CLUSTER_SIZE" ]; then
    echo "Node $NODE_ID joining existing cluster via $CONTACT_NODE_ADDRESS"
    args+=(--contact-node-address "$CONTACT_NODE_ADDRESS")
fi

exec "${args[@]}"
