# RepoTidy

Local-first repository and contribution lifecycle management for GitHub. Rust; Windows, macOS, Linux. **Development foundation: a read-only synthetic CLI exists in draft PR #1; no public release is shipped.**

A fork is a replaceable workspace, not the source of truth for contribution knowledge. RepoTidy should answer what requires attention, what must be retained, and how to reconstruct a contribution without retaining every fork.

Start with [product specification](docs/PRODUCT_SPEC.md), [architecture](docs/ARCHITECTURE.md), [safety policy](docs/RETENTION_POLICY.md), [roadmap](ROADMAP.md), and [handoff](docs/HANDOFF.md). No installation instructions until a runnable release exists. No mandatory cloud or AI. Initial release is read-only against GitHub.

Engineering evidence: [status and CI runs](docs/ENGINEERING_STATUS.md). The current CLI is a synthetic foundation only, not a live account inventory. All validation runs through GitHub Actions; no account credentials or remote mutation capability are included.
