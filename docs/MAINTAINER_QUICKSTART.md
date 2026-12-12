# Maintainer-only read-only candidate quickstart

Not public installation instructions or a release. Certified source tree at branch `ad25ac8c75b6672a709a8e222aad6debb16239b6`, synthetic merge `c1599a8cc91cbd45214537e838c1847449fde146`, identical Git tree `538984882e2c83df57906c035876d90ba0e61d2b`. [CI #335 artifacts](https://github.com/smresponsibilities/repotidy/actions/runs/48970756008) are unsigned disposable fixture builds; do not install on a production machine. Use a disposable VM or isolated local development environment with no real account credentials. Download the native artifact corresponding to the exact host, extract the nested portable ZIP, compare the executable SHA-256 against SHA256SUMS.txt and the build.json record, and verify commit and source tree. GitHub artifact ZIP digest is separate from executable digest. Artifacts expire; do not assume they remain downloadable.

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

Help/version exit 0. Doctor, demo, release demo, TUI render and demo report intentionally exit 2 (partial/no live authority). This is not a crash. Report refuses overwrite. Interactive TUI: `repotidy tui --demo`, press h to cycle terminal default / white-on-black / black-on-white, q or Ctrl+C to quit; no live refresh in demo. This certified revision includes compact warning layout and native theme journeys; the subsequent intermittent ARM resize fix is not yet certified. Never submit a real token to CI; do not use live commands for the first smoke test. Remove the disposable extracted directory only after recording evidence; do not remove real files or use native installer fixture on a daily machine. Maintainer source build: Rust 1.90.0, `cargo build --workspace --release --locked`; this is not a published package. Native DEB/MSI/PKG tests are disposable CI-only procedures described in ci/native.py, not public release steps.

## Native evidence

[Linux](https://github.com/smresponsibilities/repotidy/actions/runs/48970756008/job/150621921335); [Windows](https://github.com/smresponsibilities/repotidy/actions/runs/48970756008/job/150621921303); [macOS Intel](https://github.com/smresponsibilities/repotidy/actions/runs/48970756008/job/150621921268); [macOS ARM](https://github.com/smresponsibilities/repotidy/actions/runs/48970756008/job/150621921269). All native artifacts contain build.json, binary SHA-256 and fixture package checksums. The version 0.1.0/0.1.1 package fixtures contain the same candidate binary; they verify packaging lifecycle and receipt handling, not actual two-binary upgrade compatibility. No signing, notarization, public installation, production support or owner approval is represented.

## Exact artifact inventory (independently downloaded and hashed)

| Target | Artifact ID | GitHub ZIP SHA-256 |
|---|---:|---|
| Linux x86_64 | [16615481533](https://github.com/smresponsibilities/repotidy/actions/runs/48970756008/artifacts/16615481533) | `dd2033282ae349e992ee1e4722bc645b1477987326b9100d125cb9f785ff87c5` |
| Windows x86_64 | [16615656962](https://github.com/smresponsibilities/repotidy/actions/runs/48970756008/artifacts/16615656962) | `13d03f6b1a2736d5f472dc9dd4b5a154ac9c59c65d49a0738ffd09e078d9e126` |
| macOS Intel | [16615309665](https://github.com/smresponsibilities/repotidy/actions/runs/48970756008/artifacts/16615309665) | `8279f7fd2b7b42ed8b7e7d6f85a0d3e0e0d82e4d2261b0e363e443856cb21e6f` |
| macOS ARM | [16614994417](https://github.com/smresponsibilities/repotidy/actions/runs/48970756008/artifacts/16614994417) | `90b129aae89a3e86052af1dc163f2b77d4e3f732c1836e7a0e3e8d5bfaecaf1f` |
| Aggregate certification | [16615249891](https://github.com/smresponsibilities/repotidy/actions/runs/48970756008/artifacts/16615249891) | `59fdd435db42d7d38facce531165b91a38c15f06657d1d91cdf39de38e266a7b` |

Independent downloaded #335 artifact audit: all five outer ZIP SHA-256 digests matched GitHub API values. All 16 entries in four SHA256SUMS manifests matched actual nested portable executables, portable ZIPs and native fixture packages; each build.json points to exact merge c1599a8cc91cbd45214537e838c1847449fde146, identical branch/merge tree 538984882e2c83df57906c035876d90ba0e61d2b, common lock SHA256 fdb4ed83f948331b01e9d9b09cb1dda5614f56d21dbbb99ecf5abf1a322e2fa2. Actual installed portable case records 167 Linux, 167 Intel macOS, 167 ARM macOS, 166 Windows, all expected exits (667 total); native lifecycle records cover quit and interrupt on all targets. Independently executed exact documented Linux quickstart from downloaded executable with isolated temporary HOME and XDG directories, no credentials, 8/8 including existing report refusal exit 5 and unchanged report hash; no extra files beyond executable and report. Windows/macOS execution is hosted-native evidence, not independently rerun in this Linux runtime. No signing/public distribution, live account, or current HEAD certification implied.
