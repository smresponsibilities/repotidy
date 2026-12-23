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

## Superseding certified candidate artifacts — #480

All 21 jobs in [CI #480](https://github.com/smresponsibilities/repotidy/actions/runs/49270840547) passed for branch revision `4e0ffe9ce252b46570eba15c683dbeb11beab745`. The following are GitHub API-reported outer ZIP digests; do not confuse these with inner portable executable checksums. Unlike the #335 independent audit above, these artifacts have not been independently downloaded and rehashed in this batch. Use the same disposable-environment installation and checksum procedure above, matching the selected revision and target in build.json. Do not combine files from different runs or use live credentials.

| Artifact | ID | API ZIP SHA-256 |
|---|---:|---|
| Linux x86_64 | [16743292018](https://github.com/smresponsibilities/repotidy/actions/runs/49270840547/artifacts/16743292018) | `9f8d7763e2ae08773e6858901b4fa5cc25856f96e50c866ec734f1c19cbc1d93` |
| Windows x86_64 | [16742932807](https://github.com/smresponsibilities/repotidy/actions/runs/49270840547/artifacts/16742932807) | `adb70e8aeb8b88527518f346b85791af76770acbec04be8512ebd26965f210da` |
| macOS Intel | [16750342956](https://github.com/smresponsibilities/repotidy/actions/runs/49270840547/artifacts/16750342956) | `bab9f29e83673ed1b9eadcf10dc2e0f1a99ea696d1bc97a9f188e03cbdcca8bb` |
| macOS ARM | [16750521056](https://github.com/smresponsibilities/repotidy/actions/runs/49270840547/artifacts/16750521056) | `2ad724ee22f82df4d20b380ceca6f983914a4fd116b04d0f9347b68a763dc822` |
| Aggregate certification | [16756690400](https://github.com/smresponsibilities/repotidy/actions/runs/49270840547/artifacts/16756690400) | `a184fcf5039e95e396e17950517a3a18cd3ac9d1ca53505de87016240ffd37da` |
| Browser screenshots | [16743655623](https://github.com/smresponsibilities/repotidy/actions/runs/49270840547/artifacts/16743655623) | `eda2af98e1eec0ea0e330495b2f6e564ad4d35db8d725235b162a709a04a003e` |

Native jobs report rollback from fixture 0.1.1 to 0.1.0: native DEB downgrade or PKG/MSI removal/reinstallation. These are package/receipt fixture checks, not two-distinct-binary upgrade guarantees. Browser job passed and uploaded screenshots; no independent visual audit or screenshot-byte verification claimed. Native artifacts expire December 28, 2026; verify availability before using. No public installation instructions, signing, notarization or production release authorization is implied.

## Inventory classification and coverage contract

| Explicit acquisition or historical view | Scope and interpretation |
|---|---|
| REST scan | Credential-visible owner affiliation, not all collaborators or organizations; stable provider ID, not path, is identity. Fork/archived flags are provider classifications, not deletion eligibility. |
| Static personal GraphQL | Credential-visible owned personal repositories only. |
| Explicit organization GraphQL | Selected login and stable organization ID must agree with the provider; credential-visible owned repositories only. |
| Organization enumeration | Bounded credential-visible memberships plus separate repository connections; any discovery or nested failure makes aggregate partial. |
| Persisted conditional cache | Same host, actor, selection, origin, API version and credential binding; every reused page needs provider 304. Not an offline authorization or atomic snapshot. |
| Historical snapshots and groups | Stored observations only; missing or changed rows do not establish deletion or current availability. |

All report families label incomplete coverage; an accepted prefix survives later failure, and a known fork/archived flag is not a retention decision. Cold and warm fixture acquisition each use two HTTP requests (identity plus one page); a warm 304 saves payload retrieval, not proven request count. Switching selection loads zero other-scope pages, and a failed refresh neither emits old cached rows as fresh evidence nor replaces the previous valid cache. Credential slot with a different actor is rejected. Exact historical JSON, organization scope and cache failure assertions passed individually in [candidate job 151740930743](https://github.com/smresponsibilities/repotidy/actions/runs/49314566052/job/151740930743); that run failed unrelated ledger tests, so it is not aggregate certification. No live private-account enumeration is claimed.

## Current V1 candidate and owner gate

Use the [current README](../README.md) and [owner dogfood procedure](OWNER_DOGFOOD.md). Historical artifacts and counts above are retained for audit, not an indication of the current candidate. CI #627 completed 24/24; #628 candidate passed 388 ordinary tests. Verify the full run for the exact candidate before any further wave push or owner release decision. No signing, attestation or public package publication claimed.
