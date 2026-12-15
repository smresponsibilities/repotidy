"""Release archives: bounded inputs, exact platform set, independent checksum check."""
import argparse
import hashlib
import io
import json
from pathlib import Path
import re
import stat
import tarfile
import tempfile
import unittest
import zipfile

TARGETS = ("x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc",
           "aarch64-apple-darwin", "x86_64-apple-darwin")
VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+\Z")
SHA = re.compile(r"[0-9a-f]{40}\Z")
MAX_BYTES = 256 * 1024 * 1024

def require(ok, message):
    if not ok:
        raise ValueError(message)

def hash_file(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()

def names(version, target):
    require(VERSION.fullmatch(version) and target in TARGETS, "invalid version or target")
    windows = target.endswith("windows-msvc")
    return ("repotidy.exe" if windows else "repotidy",
            f"repotidy-{version}-{target}." + ("zip" if windows else "tar.gz"))

def package(binary, output, version, target, commit):
    name, archive_name = names(version, target)
    require(SHA.fullmatch(commit), "invalid commit")
    require(binary.name == name and binary.is_file() and not binary.is_symlink(), "invalid executable")
    size = binary.stat().st_size
    require(0 < size <= MAX_BYTES, "invalid executable size")
    output.mkdir(parents=True, exist_ok=False)
    archive = output / archive_name
    data = binary.read_bytes()
    require(len(data) == size, "executable size drift")
    if name.endswith(".exe"):
        info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
        info.create_system = 3
        info.external_attr = (stat.S_IFREG | 0o755) << 16
        info.compress_type = zipfile.ZIP_DEFLATED
        with zipfile.ZipFile(archive, "x") as z:
            z.writestr(info, data)
    else:
        import gzip
        info = tarfile.TarInfo(name)
        info.mode = 0o755
        info.size = size
        with archive.open("xb") as raw, gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0) as gz:
            with tarfile.open(fileobj=gz, mode="w", format=tarfile.USTAR_FORMAT) as t:
                t.addfile(info, io.BytesIO(data))
    receipt = {"version": version, "target": target, "commit": commit,
               "archive": archive_name, "archive_sha256": hash_file(archive),
               "binary_sha256": hashlib.sha256(data).hexdigest(), "binary_size": size}
    verify_archive(archive, receipt)
    (output / "receipt.json").write_text(json.dumps(receipt, sort_keys=True) + "\n", encoding="utf-8")

def verify_archive(archive, receipt):
    name, expected = names(receipt["version"], receipt["target"])
    size = receipt["binary_size"]
    require(type(size) is int and 0 < size <= MAX_BYTES, "invalid binary size")
    require(archive.name == expected and archive.is_file() and not archive.is_symlink()
            and archive.stat().st_size <= MAX_BYTES + 1024 * 1024, "wrong archive")
    require(hash_file(archive) == receipt["archive_sha256"], "archive digest mismatch")
    if name.endswith(".exe"):
        with zipfile.ZipFile(archive) as z:
            members = z.infolist()
            require(len(members) == 1 and members[0].filename == name and
                    members[0].file_size == size and not members[0].is_dir() and
                    members[0].create_system == 3 and
                    members[0].external_attr >> 16 == stat.S_IFREG | 0o755,
                    "unexpected ZIP content or executable mode")
            with z.open(members[0]) as stream:
                data = stream.read(size + 1)
    else:
        with tarfile.open(archive, "r:gz") as t:
            member = t.next()
            require(member is not None and member.name == name and member.isfile() and
                    member.size == size and member.mode == 0o755, "unexpected TAR content")
            with t.extractfile(member) as stream:
                data = stream.read(size + 1)
            require(t.next() is None, "extra TAR member")
    require(len(data) == size and hashlib.sha256(data).hexdigest() == receipt["binary_sha256"],
            "binary digest mismatch")

def assemble(source, output, version, commit):
    require(VERSION.fullmatch(version) and SHA.fullmatch(commit), "invalid release identity")
    require(set(p.name for p in source.iterdir()) == {"release-" + t for t in TARGETS},
            "missing or extra targets")
    receipts = []
    for target in TARGETS:
        folder = source / ("release-" + target)
        _, filename = names(version, target)
        require(folder.is_dir() and not folder.is_symlink() and
                set(p.name for p in folder.iterdir()) == {filename, "receipt.json"}, "wrong target contents")
        rp = folder / "receipt.json"
        require(not rp.is_symlink() and rp.stat().st_size <= 4096, "invalid receipt")
        r = json.loads(rp.read_text(encoding="utf-8"))
        require(r["version"] == version and r["target"] == target and r["commit"] == commit
                and r["archive"] == filename, "receipt identity mismatch")
        verify_archive(folder / filename, r)
        receipts.append(r)
    output.mkdir(parents=True, exist_ok=False)
    for r in receipts:
        import shutil
        name = r["archive"]
        dest = output / name
        shutil.copyfile(source / ("release-" + r["target"]) / name, dest)
        verify_archive(dest, r)
    (output / "SHA256SUMS").write_text("".join(f'{r["archive_sha256"]}  {r["archive"]}\n'
                                                for r in sorted(receipts, key=lambda x: x["archive"])),
                                       encoding="ascii")
    (output / "release-manifest.json").write_text(json.dumps({"commit": commit, "version": version,
        "assets": receipts}, sort_keys=True, indent=2) + "\n", encoding="utf-8")

class Tests(unittest.TestCase):
    def test_complete_matrix_and_tamper(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / "in"
            source.mkdir()
            commit = "a" * 40
            for target in TARGETS:
                name, _ = names("0.1.0", target)
                binary = root / name
                binary.write_bytes(target.encode())
                package(binary, source / ("release-" + target), "0.1.0", target, commit)
            assemble(source, root / "out", "0.1.0", commit)
            self.assertEqual(len((root / "out" / "SHA256SUMS").read_text().splitlines()), 4)
            with self.assertRaises(ValueError):
                assemble(source, root / "wrong", "0.1.0", "b" * 40)
            target = TARGETS[0]
            _, filename = names("0.1.0", target)
            (source / ("release-" + target) / filename).write_bytes(b"tampered")
            with self.assertRaises(ValueError):
                assemble(source, root / "bad", "0.1.0", commit)

    def test_windows_zip_rejects_nonregular_and_wrong_modes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            target = "x86_64-pc-windows-msvc"
            name, filename = names("0.1.0", target)
            archive = root / filename
            data = b"test executable"
            for mode in (stat.S_IFLNK | 0o777, stat.S_IFREG | 0o644,
                         stat.S_IFIFO | 0o755, stat.S_IFREG | 0o755):
                info = zipfile.ZipInfo(name)
                info.create_system = 3
                info.external_attr = mode << 16
                with zipfile.ZipFile(archive, "w") as z:
                    z.writestr(info, data)
                receipt = {"version": "0.1.0", "target": target,
                           "binary_size": len(data), "archive_sha256": hash_file(archive),
                           "binary_sha256": hashlib.sha256(data).hexdigest()}
                if mode == stat.S_IFREG | 0o755:
                    verify_archive(archive, receipt)
                else:
                    with self.assertRaises(ValueError):
                        verify_archive(archive, receipt)

    def test_invalid_inputs(self):
        for v, t in (("../bad", TARGETS[0]), ("0.1.0", "../bad"), ("v0.1.0", TARGETS[0])):
            with self.assertRaises(ValueError):
                names(v, t)
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(ValueError):
                assemble(Path(tmp), Path(tmp) / "out", "0.1.0", "a" * 40)

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("test")
    one = sub.add_parser("package")
    one.add_argument("binary", type=Path)
    one.add_argument("output", type=Path)
    one.add_argument("version")
    one.add_argument("target")
    one.add_argument("commit")
    all_ = sub.add_parser("assemble")
    all_.add_argument("source", type=Path)
    all_.add_argument("output", type=Path)
    all_.add_argument("version")
    all_.add_argument("commit")
    a = parser.parse_args()
    if a.command == "test":
        if not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful():
            raise SystemExit(1)
    elif a.command == "package":
        package(a.binary, a.output, a.version, a.target, a.commit)
    else:
        assemble(a.source, a.output, a.version, a.commit)
