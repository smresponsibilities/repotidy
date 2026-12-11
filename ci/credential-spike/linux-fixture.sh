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
if [[ -n "${RT_CREDENTIAL_INTERRUPT_BIN:-}" ]]; then
  [[ -x "$RT_CREDENTIAL_INTERRUPT_BIN" ]]
  result=$(REPOTIDY_NATIVE_KEY_FIXTURE=1 "$RT_CREDENTIAL_INTERRUPT_BIN" --exact backup_transaction::tests::native_key_interruption_preserves_prior_capture_and_refuses_retry --ignored --nocapture)
  printf '%s\n' "$result"
  grep -F '1 passed; 0 failed' <<< "$result"
fi
