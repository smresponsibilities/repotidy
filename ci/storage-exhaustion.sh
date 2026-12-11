#!/usr/bin/env bash
# Never exhaust the runner's actual root disk. Mount only our new 64 MiB image.
set -euo pipefail
test "${GITHUB_ACTIONS:-}" = true
test "$(uname -s)" = Linux
root="$(mktemp -d)"
mounted=0
cleanup() {
    if [ "$mounted" = 1 ]; then
        sudo umount "$root/mount"
    fi
    rm -rf -- "$root"
}
trap cleanup EXIT
mkdir -m 700 "$root/mount" "$root/scratch"
truncate -s 64M "$root/fixture.ext4"
mkfs.ext4 -q -F -m 0 "$root/fixture.ext4"
sudo mount -o loop,nodev,nosuid,noexec "$root/fixture.ext4" "$root/mount"
mounted=1
sudo chown "$(id -u):$(id -g)" "$root/mount"
sudo chmod 700 "$root/mount"
findmnt --target "$root/mount" -o SOURCE,FSTYPE,OPTIONS > evidence/storage-filesystem.txt
df -B1 "$root/mount" >> evidence/storage-filesystem.txt
# A real ENOSPC probe, not an injected error. Remove only our probe.
python - "$root/mount" <<'PY'
import errno
from pathlib import Path
import sys
path = Path(sys.argv[1]) / "enospc-probe"
try:
    with path.open("xb") as f:
        for _ in range(96):
            f.write(bytes(1024 * 1024))
        f.flush()
    raise AssertionError("bounded filesystem did not exhaust")
except OSError as e:
    assert e.errno == errno.ENOSPC, e
    print("ENOSPC confirmed", e.errno)
finally:
    path.unlink(missing_ok=True)
PY
cargo run -p repotidy-core --locked --example ci_storage_exhaustion -- "$root/mount" "$root/scratch" | tee evidence/storage-exhaustion.json
python -m json.tool evidence/storage-exhaustion.json >/dev/null
