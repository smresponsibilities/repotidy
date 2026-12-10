"""Export only explicitly allowlisted public source and lockfiles from CI."""
import base64
from pathlib import Path
import hashlib
import subprocess
import sys

paths = [] if "--source-only" in sys.argv else ["Cargo.lock", "ci/spike/Cargo.lock"]
if "--root-lock" in sys.argv:
    paths.append("Cargo.lock")
paths += [p for p in subprocess.check_output(["git", "diff", "--name-only"], text=True).splitlines()
          if p.startswith("crates/") and p.endswith(".rs")]
for name in sorted(set(paths)):
    data = Path(name).read_bytes()
    print("RTFILE-BEGIN", name, hashlib.sha256(data).hexdigest())
    encoded = base64.b64encode(data).decode("ascii")
    for start in range(0, len(encoded), 4096):
        print("RTFILE-DATA", encoded[start:start+4096])
    print("RTFILE-END", name)
