# Maintainer-only read-only candidate quickstart

Not public installation instructions or a release. Certified source tree at branch `8257c0b109c61c5f48e44cc253e15a88a308002a`, synthetic merge `bce72ce89c15a81307562d9111775cf9fa0fe74b`. [CI #321 artifacts](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070) are unsigned disposable fixture builds; do not install on a production machine. Use a disposable VM or isolated local development environment with no real account credentials. Download the native artifact corresponding to the exact host, extract the nested portable ZIP, compare the executable SHA-256 against SHA256SUMS.txt and the build.json record, and verify commit and source tree. GitHub artifact ZIP digest is separate from executable digest. Artifacts expire; do not assume they remain downloadable.

Linux/macOS, from the extracted portable directory:

```sh
sha256sum repotidy # Linux; macOS use shasum -a 256 repotidy
chmod u+x repotidy
./repotidy --version
./repotidy --help
./repotidy doctor --json
./repotidy demo --json
./repotidy release demo --json
./repotidy tui --demo --render 100 18
./repotidy report --demo --output ./fixture-report.html
```

Windows PowerShell, from the extracted portable directory:

```powershell
Get-FileHash .\repotidy.exe -Algorithm SHA256
.\repotidy.exe --version
.\repotidy.exe --help
.\repotidy.exe doctor --json
.\repotidy.exe demo --json
.\repotidy.exe release demo --json
.\repotidy.exe tui --demo --render 100 18
.\repotidy.exe report --demo --output .\fixture-report.html
```

Help/version exit 0. Doctor, demo, release demo, TUI render and demo report intentionally exit 2 (partial/no live authority). This is not a crash. Report refuses overwrite. Interactive TUI: `repotidy tui --demo`, press q or Ctrl+C to quit; no live refresh in demo. Never submit a real token to CI; do not use live commands for the first smoke test. Remove the disposable extracted directory only after recording evidence; do not remove real files or use native installer fixture on a daily machine. Maintainer source build: Rust 1.90.0, `cargo build --workspace --release --locked`; this is not a published package. Native DEB/MSI/PKG tests are disposable CI-only procedures described in ci/native.py, not public release steps.

## Native evidence

[Linux](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150533501114); [Windows](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150533501164); [macOS Intel](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150533501135); [macOS ARM](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150533501101). All native artifacts contain build.json, binary SHA-256 and fixture package checksums. The version 0.1.0/0.1.1 package fixtures contain the same candidate binary; they verify packaging lifecycle and receipt handling, not actual two-binary upgrade compatibility. No signing, notarization, public installation, production support or owner approval is represented.
