# Maintainer-only read-only candidate quickstart

Not public installation instructions or a release. Certified source tree at branch `f4b97ac231e9cc985c1b6bbc7a254d0d3a7bf434`, synthetic merge `9ce5f6bbab8949e3b01bfe7b5c44693df5df36c2`, identical Git tree `3d4f9a6bd248789054adb2e7c26b6227fd8761da`. [CI #333 artifacts](https://github.com/smresponsibilities/repotidy/actions/runs/48965660368) are unsigned disposable fixture builds; do not install on a production machine. Use a disposable VM or isolated local development environment with no real account credentials. Download the native artifact corresponding to the exact host, extract the nested portable ZIP, compare the executable SHA-256 against SHA256SUMS.txt and the build.json record, and verify commit and source tree. GitHub artifact ZIP digest is separate from executable digest. Artifacts expire; do not assume they remain downloadable.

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

Help/version exit 0. Doctor, demo, release demo, TUI render and demo report intentionally exit 2 (partial/no live authority). This is not a crash. Report refuses overwrite. Interactive TUI: `repotidy tui --demo`, press h to cycle terminal default / white-on-black / black-on-white, q or Ctrl+C to quit; no live refresh in demo. This certified revision does not include the later compact-layout changes. Never submit a real token to CI; do not use live commands for the first smoke test. Remove the disposable extracted directory only after recording evidence; do not remove real files or use native installer fixture on a daily machine. Maintainer source build: Rust 1.90.0, `cargo build --workspace --release --locked`; this is not a published package. Native DEB/MSI/PKG tests are disposable CI-only procedures described in ci/native.py, not public release steps.

## Native evidence

[Linux](https://github.com/smresponsibilities/repotidy/actions/runs/48965660368/job/150605973944); [Windows](https://github.com/smresponsibilities/repotidy/actions/runs/48965660368/job/150605973958); [macOS Intel](https://github.com/smresponsibilities/repotidy/actions/runs/48965660368/job/150605973990); [macOS ARM](https://github.com/smresponsibilities/repotidy/actions/runs/48965660368/job/150605973998). All native artifacts contain build.json, binary SHA-256 and fixture package checksums. The version 0.1.0/0.1.1 package fixtures contain the same candidate binary; they verify packaging lifecycle and receipt handling, not actual two-binary upgrade compatibility. No signing, notarization, public installation, production support or owner approval is represented.

## Exact artifact inventory (API metadata, not independently downloaded)

| Target | Artifact ID | GitHub ZIP SHA-256 |
|---|---:|---|
| Linux x86_64 | [16613149698](https://github.com/smresponsibilities/repotidy/actions/runs/48965660368/artifacts/16613149698) | `3906a4ab82d7259e6205399fc285fcb2d03a91a8631840b7b98a62ada17c6331` |
| Windows x86_64 | [16613886121](https://github.com/smresponsibilities/repotidy/actions/runs/48965660368/artifacts/16613886121) | `d3ff6a102a14bab209f6b3f10bcf7da678082367b49982a36c3c555f27461d7d` |
| macOS Intel | [16613597936](https://github.com/smresponsibilities/repotidy/actions/runs/48965660368/artifacts/16613597936) | `9368f08ce608d952f4570154b3649d78460e37307470622fcdd9c40705de04c2` |
| macOS ARM | [16613204955](https://github.com/smresponsibilities/repotidy/actions/runs/48965660368/artifacts/16613204955) | `c98b9c6e7bc8397f4f8978243c6c27cabfd68a1b22eed3ca3812e97534e8ab1b` |
| Aggregate certification | [16613588102](https://github.com/smresponsibilities/repotidy/actions/runs/48965660368/artifacts/16613588102) | `9de538336b840652c1c7ae583a1b5326efa35e9861e20785712b27fe5aa54d7c` |

All five reported unexpired at inspection. Compare downloaded ZIP bytes against this outer digest before opening, then compare the extracted binary separately against the internal manifest. Do not claim independent artifact verification until the actual bytes have been checked. Candidate lockfile SHA-256: `fdb4ed83f948331b01e9d9b09cb1dda5614f56d21dbbb99ecf5abf1a322e2fa2`. For report output use a fresh disposable directory; expected exit 2 is a deliberate partial result, not success authority.
