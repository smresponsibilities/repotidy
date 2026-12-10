#!/usr/bin/env bash
# Run only in a private ephemeral D-Bus session on a hosted CI runner.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true ]]
# Start a fresh test Secret Service, not the user's normal keyring.
printf '%s' 'repotidy-disposable-keyring-password' | gnome-keyring-daemon --unlock --components=secrets
bin="${RT_CREDENTIAL_BIN:-target/debug/repotidy-credential-spike}"
trap '"$bin" delete >/dev/null 2>&1 || true' EXIT
"$bin" absent
"$bin" write
"$bin" read
"$bin" delete
"$bin" absent
echo 'RT_NATIVE_CREDENTIAL_ROUNDTRIP_OK'
