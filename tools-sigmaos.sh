#!/usr/bin/env bash
# SigmaOS interconnect hook for SigmaOS-update-alternatives.
set -euo pipefail
cmd="${1:-status}"
case "$cmd" in
  status) echo "update-alternatives: $(command -v update-alternatives || echo 'sigmaos build pending')" ;;
  *) echo "usage: tools-sigmaos.sh {status}" >&2; exit 2 ;;
esac
