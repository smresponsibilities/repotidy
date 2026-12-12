"""Locked Cargo workspace source SBOM; no claim about shipped binary contents."""
import hashlib
import json
from pathlib import Path
import re
import sys
import tomllib
import unittest


def require(condition, message):
    if not condition:
        raise ValueError(message)


def key(package):
    return (package["name"], package["version"], package.get("source") or "")


def build(metadata, lock_bytes, commit):
    require(re.fullmatch(r"[0-9a-f]{40}", commit), "invalid source commit")
    require(metadata["version"] == 1, "unsupported cargo metadata version")
    locked = {}
    for package in tomllib.loads(lock_bytes.decode("utf-8"))["package"]:
        identity = key(package)
        require(identity not in locked, "duplicate lock identity")
        locked[identity] = package
    refs, identities, components = {}, set(), []
    for package in metadata["packages"]:
        identity = key(package)
        require(identity in locked and identity not in identities, "package/lock mismatch")
        identities.add(identity)
        package_id = package["id"]
        require(package_id not in refs, "duplicate metadata ID")
        ref = "cargo:" + hashlib.sha256(json.dumps(identity).encode()).hexdigest()
        refs[package_id] = ref
        component = {"type": "library", "bom-ref": ref, "name": identity[0], "version": identity[1]}
        properties = [{"name": "repotidy:cargo:source", "value": identity[2] or "workspace-local"}]
        checksum = locked[identity].get("checksum")
        if identity[2].startswith("registry+"):
            require(isinstance(checksum, str) and re.fullmatch(r"[0-9a-f]{64}", checksum), "missing registry checksum")
        if checksum is not None:
            require(re.fullmatch(r"[0-9a-f]{64}", checksum), "invalid archive checksum")
            properties.append({"name": "repotidy:cargo:crate-archive-sha256", "value": checksum})
        if package.get("license"):
            properties.append({"name": "repotidy:cargo:declared-license", "value": package["license"]})
        else:
            properties.append({"name": "repotidy:cargo:declared-license", "value": "unknown"})
        component["properties"] = properties
        components.append(component)
    members = metadata["workspace_members"]
    require(members and len(set(members)) == len(members) and set(members) <= refs.keys(), "invalid workspace members")
    nodes = metadata["resolve"]["nodes"]
    require(len(nodes) == len(refs) and {node["id"] for node in nodes} == refs.keys(), "incomplete dependency graph")
    dependencies = []
    for node in nodes:
        require(set(node["dependencies"]) <= refs.keys(), "dangling dependency")
        dependencies.append({"ref": refs[node["id"]], "dependsOn": sorted({refs[d] for d in node["dependencies"]})})
    root = "repotidy:workspace:" + commit
    dependencies.append({"ref": root, "dependsOn": sorted(refs[m] for m in members)})
    lock_only = sorted(set(locked) - identities)
    return {
        "bomFormat": "CycloneDX", "specVersion": "1.6", "version": 1,
        "metadata": {"component": {"type": "application", "name": "RepoTidy workspace", "bom-ref": root},
                     "properties": [
                         {"name": "repotidy:source-commit", "value": commit},
                         {"name": "repotidy:lock-sha256", "value": hashlib.sha256(lock_bytes).hexdigest()},
                         {"name": "repotidy:scope", "value": "unfiltered Cargo workspace resolution; not binary composition"},
                         {"name": "repotidy:lock-only-packages", "value": json.dumps(lock_only)}]},
        "components": sorted(components, key=lambda c: c["bom-ref"]),
        "dependencies": sorted(dependencies, key=lambda d: d["ref"]),
    }


class Tests(unittest.TestCase):
    def setUp(self):
        self.lock = ('[[package]]\nname="app"\nversion="1.0.0"\n'
                     '[[package]]\nname="dep"\nversion="2.0.0"\nsource="registry+fixture"\n'
                     'checksum="' + 'a' * 64 + '"\n').encode()
        self.metadata = {"version": 1, "workspace_members": ["path+private/app"],
                         "packages": [{"id": "path+private/app", "name": "app", "version": "1.0.0", "source": None},
                                      {"id": "dep", "name": "dep", "version": "2.0.0", "source": "registry+fixture", "license": "MIT"}],
                         "resolve": {"nodes": [{"id": "path+private/app", "dependencies": ["dep"]},
                                               {"id": "dep", "dependencies": []}]}}
        self.commit = "b" * 40

    def test_graph_and_privacy(self):
        result = build(self.metadata, self.lock, self.commit)
        self.assertEqual(len(result["components"]), 2)
        self.assertEqual(len(result["dependencies"]), 3)
        self.assertNotIn("path+private", json.dumps(result))
        self.assertIn("a" * 64, json.dumps(result))
        self.assertIn("unknown", json.dumps(result))
        self.metadata["packages"].reverse()
        self.metadata["resolve"]["nodes"].reverse()
        self.assertEqual(result, build(self.metadata, self.lock, self.commit))

    def test_missing_checksum(self):
        with self.assertRaises(ValueError):
            build(self.metadata, self.lock.replace(b'checksum="' + b'a' * 64 + b'"', b''), self.commit)

    def test_unknown_dependency(self):
        self.metadata["resolve"]["nodes"][0]["dependencies"] = ["missing"]
        with self.assertRaises(ValueError):
            build(self.metadata, self.lock, self.commit)

    def test_missing_node(self):
        self.metadata["resolve"]["nodes"].pop()
        with self.assertRaises(ValueError):
            build(self.metadata, self.lock, self.commit)

    def test_lock_mismatch(self):
        self.metadata["packages"][1]["version"] = "3.0.0"
        with self.assertRaises(ValueError):
            build(self.metadata, self.lock, self.commit)

    def test_lock_only_visible(self):
        lock = self.lock + b'[[package]]\nname="unused"\nversion="1.0.0"\n'
        result = build(self.metadata, lock, self.commit)
        self.assertIn("unused", result["metadata"]["properties"][-1]["value"])


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        unittest.main(argv=[sys.argv[0]], verbosity=2)
    else:
        metadata_path, lock_path, commit, output = sys.argv[1:]
        result = build(json.loads(Path(metadata_path).read_text(encoding="utf-8")), Path(lock_path).read_bytes(), commit)
        Path(output).write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
        print(f"SBOM: {len(result['components'])} components; {len(result['dependencies'])} graph nodes")
