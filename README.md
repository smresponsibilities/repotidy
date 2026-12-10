# RepoTidy

Local-first repository and contribution lifecycle management for GitHub. Rust; Windows, macOS, Linux. **Development branch: a read-only Rust CLI and SQLite ledger core are under validation in draft PR #1; no public release is shipped.**

A fork is a replaceable workspace, not the source of truth for contribution knowledge. RepoTidy should answer what requires attention, what must be retained, and how to reconstruct a contribution without retaining every fork.

Start with [product specification](docs/PRODUCT_SPEC.md), [architecture](docs/ARCHITECTURE.md), [safety policy](docs/RETENTION_POLICY.md), [roadmap](ROADMAP.md), and [handoff](docs/HANDOFF.md). No installation instructions until a runnable release exists. No mandatory cloud or AI. Initial release is read-only against GitHub.

Engineering evidence: [status and CI runs](docs/ENGINEERING_STATUS.md). The previous locked workspace passed four native targets. A session-only GitHub.com owned-repository scan command and attention/obligation policies are under validation; the ledger is library-only, and package/PR discovery is not yet connected. No global inventory coverage, automatic deletion, remote mutation or released installer is claimed. CI runs only sanitized synthetic fixtures; live CLI account scans are blocked in CI.
