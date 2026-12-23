#!/bin/sh
# Holds a gateway against docs/ai-protocol.md, see tests/gateway/check.mjs. Needs Node 22 or newer, and nothing else.
#   tests/gateway.sh                            the fake one, tests/gateway/fake.mjs: no network, no account, no model
#   BONEKIT_TOKEN=... tests/gateway.sh <address>   another one, with the token of an account that nobody uses meanwhile.
#                                               It calls a model there, so it spends some credits of that account
# For another one: BONEKIT_GATEWAY_LOG=<file> also looks for the words of the test in what it has logged, and
# BONEKIT_WAIT=1 also waits for the end of a run that nobody finishes, which can take half an hour.
cd "$(dirname "$0")/.." || exit 1
BONEKIT_GATEWAY="$1" node tests/gateway/check.mjs || exit 1
echo "GATEWAY OK"
