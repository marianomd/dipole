#!/bin/sh
# An unofficial build, with its own name and artwork when available (TRADEMARKS.md).
set -eu
: "${FERRITE_PRODUCT_NAME:?Set FERRITE_PRODUCT_NAME to the custom firmware name}"
export FERRITE_PRODUCT_NAME
unset FERRITE_OFFICIAL
if [ "$#" -eq 0 ]; then set -- tx; fi
exec sh tools/mkbtf.sh "$@"
