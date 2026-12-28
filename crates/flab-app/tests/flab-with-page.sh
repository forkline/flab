#!/bin/sh
# For `window.rs`: `flab` with the page of the tests in place of its own.
if [ "$1" = serve ]; then set -- "$@" --ui="$FLAB_TEST_UI"; fi
exec "$FLAB_TEST_REAL" "$@"
