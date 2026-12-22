"""Release archives: bounded inputs, exact platform set, independent checksum check."""
import argparse
import hashlib
import io
import json
from pathlib import Path
import re
import stat
import struct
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

def verify_architecture(data, target):
    """Check native executable headers, not just an archive's declared target."""
    if target == TARGETS[0]:
        require(len(data) >= 64 and data[:6] == b'\x7fELF\x02\x01'
                and struct.unpack_from('<HH', data, 16) in ((2, 62), (3, 62)),
                'expected Linux ELF64 x86-64 executable')
    elif target == TARGETS[1]:
        require(len(data) >= 64 and data[:2] == b'MZ', 'expected Windows PE executable')
        offset = struct.unpack_from('<I', data, 60)[0]
        require(64 <= offset <= len(data) - 26 and data[offset:offset + 4] == b'PE\0\0'
                and struct.unpack_from('<H', data, offset + 4)[0] == 0x8664
                and struct.unpack_from('<H', data, offset + 24)[0] == 0x20b,
                'expected Windows PE32+ x64 executable')
    else:
        require(target in TARGETS[2:], 'invalid executable target')
        cpu = 0x0100000c if target == TARGETS[2] else 0x01000007
        require(len(data) >= 32 and data[:4] == b'\xcf\xfa\xed\xfe'
                and struct.unpack_from('<I', data, 4)[0] == cpu
                and struct.unpack_from('<I', data, 12)[0] == 2,
                'expected native Mach-O executable')


def fixture_binary(target):
    """Header-only synthetic input for archive tests; never executed."""
    if target == TARGETS[0]:
        data = bytearray(64)
        data[:6] = b'\x7fELF\x02\x01'
        struct.pack_into('<HH', data, 16, 3, 62)
    elif target == TARGETS[1]:
        data = bytearray(128)
        data[:2] = b'MZ'
        struct.pack_into('<I', data, 60, 64)
        data[64:68] = b'PE\0\0'
        struct.pack_into('<H', data, 68, 0x8664)
        struct.pack_into('<H', data, 88, 0x20b)
    else:
        require(target in TARGETS[2:], 'invalid fixture target')
        data = bytearray(32)
        data[:4] = b'\xcf\xfa\xed\xfe'
        struct.pack_into('<I', data, 4, 0x0100000c if target == TARGETS[2] else 0x01000007)
        struct.pack_into('<I', data, 12, 2)
    return bytes(data)


def package(binary, output, version, target, commit):
    name, archive_name = names(version, target)
    require(SHA.fullmatch(commit), "invalid commit")
    require(binary.name == name and binary.is_file() and not binary.is_symlink(), "invalid executable")
    size = binary.stat().st_size
    require(0 < size <= MAX_BYTES, "invalid executable size")
    data = binary.read_bytes()
    require(len(data) == size, "executable size drift")
    verify_architecture(data, target)
    output.mkdir(parents=True, exist_ok=False)
    archive = output / archive_name
    if name.endswith(".exe"):
        info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
        # Use the same regular-file metadata on every build host.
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
                    members[0].file_size == size and not members[0].is_dir(), "unexpected ZIP content")
            require(members[0].create_system == 3 and
                    members[0].external_attr >> 16 == (stat.S_IFREG | 0o755),
                    "ZIP executable must be a regular file with canonical permissions")
            member = members[0]
            require(member.header_offset == 0 and member.flag_bits == 0 and
                    member.compress_type == zipfile.ZIP_DEFLATED and
                    member.date_time == (1980, 1, 1, 0, 0, 0) and
                    not member.extra and not member.comment and not z.comment and
                    member.external_attr == (stat.S_IFREG | 0o755) << 16,
                    "unexpected ZIP layout or metadata")
            # No self-extracting prefix, concatenated archive, trailing bytes,
            # ZIP64 or extra directory records are emitted by our bounded writer.
            local_header = member.FileHeader(zip64=False)
            central_offset = len(local_header) + member.compress_size
            central_size = 46 + len(name.encode("ascii"))
            with archive.open("rb") as raw:
                require(raw.read(len(local_header)) == local_header,
                        "unexpected ZIP local header")
                require(archive.stat().st_size == central_offset + central_size + 22,
                        "unexpected ZIP length")
                raw.seek(-22, 2)
                require(raw.read(22) == struct.pack("<4s4H2LH", b"PK\x05\x06",
                        0, 0, 1, 1, central_size, central_offset, 0),
                        "unexpected ZIP end record")
            with z.open(member) as stream:
                data = stream.read(size + 1)
    else:
        # The writer produces exactly one USTAR file, two end blocks and
        # record padding. tarfile.next() alone stops at the first end marker
        # and can miss appended members in a concatenated gzip/TAR stream.
        import gzip
        expected_header = tarfile.TarInfo(name)
        expected_header.mode = 0o755
        expected_header.size = size
        header = expected_header.tobuf(format=tarfile.USTAR_FORMAT)
        file_padding = (-size) % tarfile.BLOCKSIZE
        used = len(header) + size + file_padding + 2 * tarfile.BLOCKSIZE
        padding = file_padding + 2 * tarfile.BLOCKSIZE + (-used) % tarfile.RECORDSIZE
        with gzip.open(archive, "rb") as stream:
            require(stream.read(len(header)) == header, "unexpected TAR header")
            data = stream.read(size)
            require(stream.read(padding + 1) == b"\0" * padding,
                    "unexpected TAR padding or appended content")
    require(len(data) == size and hashlib.sha256(data).hexdigest() == receipt["binary_sha256"],
            "binary digest mismatch")
    verify_architecture(data, receipt["target"])

def assemble(source, output, version, commit, allow_partial=False, annotate=True):
    """Assemble present target archives.

    A pull-request rehearsal may assemble only the platforms that actually built,
    so one stalled runner cannot stop the other platforms from being exercised;
    the manifest then records targets_complete=false. A release path never passes
    allow_partial and still requires the exact four-target matrix. annotate is
    off in tests, so a fixture does not raise a workflow warning of its own.
    """
    require(VERSION.fullmatch(version) and SHA.fullmatch(commit), "invalid release identity")
    present = sorted(p.name for p in source.iterdir())
    expected = {"release-" + t for t in TARGETS}
    complete = set(present) == expected
    if not complete:
        require(allow_partial, "missing or extra targets")
        require(present and set(present) < expected
                and all(name.startswith("release-") and name[8:] in TARGETS for name in present),
                "missing or extra targets")
    receipts = []
    for folder_name in present:
        target = folder_name[len("release-"):]
        folder = source / folder_name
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
        "targets_complete": complete, "assets": receipts}, sort_keys=True, indent=2) + "\n",
        encoding="utf-8")
    if not complete and annotate:
        missing = sorted(t for t in TARGETS if "release-" + t not in present)
        # A workflow command, so a partial rehearsal is visibly not a full matrix.
        print(f"::warning::Partial rehearsal: assembled {len(receipts)} of {len(TARGETS)} targets; "
              f"not a full-matrix release bundle. Missing: {', '.join(missing)}", flush=True)

def coverage(bundle):
    """Return the GitHub step-summary lines describing a rehearsal bundle."""
    manifest = json.loads((Path(bundle) / "release-manifest.json").read_text(encoding="utf-8"))
    present = sorted(a["target"] for a in manifest["assets"])
    missing = sorted(t for t in TARGETS if t not in present)
    complete = bool(manifest.get("targets_complete", False))
    lines = [
        "### Release rehearsal coverage", "",
        f"- Version: `{manifest['version']}`",
        f"- Commit: `{manifest['commit']}`",
        f"- Status: {'complete, full four-target matrix' if complete else '**partial rehearsal — not a full-matrix bundle**'}",
        f"- Targets present ({len(present)} of {len(TARGETS)}): " + ", ".join(f"`{t}`" for t in present),
    ]
    if missing:
        lines.append("- Targets absent: " + ", ".join(f"`{t}`" for t in missing))
        lines.append("- A package channel is exercised only for a target whose archive is present.")
    return lines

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
                binary.write_bytes(fixture_binary(target))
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

    def test_architecture_binding(self):
        for target in TARGETS:
            data = fixture_binary(target)
            verify_architecture(data, target)
            for wrong in TARGETS:
                if wrong != target:
                    with self.assertRaises(ValueError):
                        verify_architecture(data, wrong)
            for invalid in (b"", data[:6], b"not executable"):
                with self.assertRaises(ValueError):
                    verify_architecture(invalid, target)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            binary = root / "repotidy"
            binary.write_bytes(fixture_binary(TARGETS[3]))
            with self.assertRaises(ValueError):
                package(binary, root / "bad", "0.1.0", TARGETS[2], "a" * 40)
            self.assertFalse((root / "bad").exists())

    def test_zip_member_metadata(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            target = TARGETS[1]
            name, filename = names("0.1.0", target)
            archive = root / filename
            data = fixture_binary(target)
            for system, mode, accepted in (
                (3, stat.S_IFREG | 0o755, True),
                (3, stat.S_IFLNK | 0o755, False),
                (3, stat.S_IFIFO | 0o755, False),
                (3, stat.S_IFCHR | 0o755, False),
                (3, stat.S_IFREG | 0o777, False),
                (3, stat.S_IFREG | 0o4755, False),
                (0, stat.S_IFREG | 0o755, False),
            ):
                with self.subTest(system=system, mode=mode):
                    info = zipfile.ZipInfo(name)
                    info.create_system = system
                    info.compress_type = zipfile.ZIP_DEFLATED
                    info.external_attr = mode << 16
                    with zipfile.ZipFile(archive, "w") as z:
                        z.writestr(info, data)
                    receipt = {"version": "0.1.0", "target": target, "commit": "a" * 40,
                               "archive": filename, "archive_sha256": hash_file(archive),
                               "binary_sha256": hashlib.sha256(data).hexdigest(), "binary_size": len(data)}
                    if accepted:
                        verify_archive(archive, receipt)
                    else:
                        with self.assertRaisesRegex(ValueError, "regular file"):
                            verify_archive(archive, receipt)

    def test_tar_exact_layout(self):
        import gzip
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            target = TARGETS[0]
            name, filename = names("0.1.0", target)
            binary = root / name
            binary.write_bytes(fixture_binary(target))
            package(binary, root / "out", "0.1.0", target, "a" * 40)
            archive = root / "out" / filename
            receipt = json.loads((root / "out" / "receipt.json").read_text())
            original = archive.read_bytes()
            raw = gzip.decompress(original)
            appended = io.BytesIO()
            with tarfile.open(fileobj=appended, mode="w:gz") as t:
                item = tarfile.TarInfo("unexpected-file")
                item.size = 3
                t.addfile(item, io.BytesIO(b"bad"))
            for label, invalid in (
                ("concatenated TAR", original + appended.getvalue()),
                ("extra zero block", gzip.compress(raw + b"\0" * 512)),
                ("short padding", gzip.compress(raw[:-512])),
                ("nonzero padding", gzip.compress(raw[:-1] + b"x")),
                ("altered header", gzip.compress(raw[:100] + b"x" + raw[101:])),
            ):
                with self.subTest(label=label):
                    archive.write_bytes(invalid)
                    receipt["archive_sha256"] = hash_file(archive)
                    with self.assertRaisesRegex(ValueError, "TAR"):
                        verify_archive(archive, receipt)
            archive.write_bytes(original)
            receipt["archive_sha256"] = hash_file(archive)
            verify_archive(archive, receipt)

    def test_zip_exact_layout(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            target = TARGETS[1]
            name, filename = names("0.1.0", target)
            binary = root / name
            binary.write_bytes(fixture_binary(target))
            package(binary, root / "out", "0.1.0", target, "a" * 40)
            archive = root / "out" / filename
            receipt = json.loads((root / "out" / "receipt.json").read_text())
            original = archive.read_bytes()
            for label, invalid in (
                ("prefix", b"hidden" + original),
                ("suffix", original + b"hidden"),
                ("concatenation", original + original),
                ("local timestamp", original[:10] + b"\x01" + original[11:]),
                ("archive comment", original[:-2] + b"\x01\x00x"),
            ):
                with self.subTest(label=label):
                    archive.write_bytes(invalid)
                    receipt["archive_sha256"] = hash_file(archive)
                    with self.assertRaisesRegex(ValueError, "ZIP"):
                        verify_archive(archive, receipt)
            archive.write_bytes(original)
            receipt["archive_sha256"] = hash_file(archive)
            verify_archive(archive, receipt)

    def test_invalid_inputs(self):
        for v, t in (("../bad", TARGETS[0]), ("0.1.0", "../bad"), ("v0.1.0", TARGETS[0])):
            with self.assertRaises(ValueError):
                names(v, t)
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(ValueError):
                assemble(Path(tmp), Path(tmp) / "out", "0.1.0", "a" * 40)

    def test_partial_matrix_only_when_explicitly_allowed(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / "in"
            source.mkdir()
            commit = "a" * 40
            for target in TARGETS[:3]:
                name, _ = names("0.1.0", target)
                binary = root / name
                binary.write_bytes(fixture_binary(target))
                package(binary, source / ("release-" + target), "0.1.0", target, commit)
            # A stalled runner must not be able to assemble a release silently.
            with self.assertRaisesRegex(ValueError, "missing or extra targets"):
                assemble(source, root / "release", "0.1.0", commit)
            assemble(source, root / "rehearsal", "0.1.0", commit, allow_partial=True, annotate=False)
            manifest = json.loads((root / "rehearsal" / "release-manifest.json").read_text(encoding="utf-8"))
            self.assertFalse(manifest["targets_complete"])
            self.assertEqual({a["target"] for a in manifest["assets"]}, set(TARGETS[:3]))
            self.assertEqual(len((root / "rehearsal" / "SHA256SUMS").read_text().splitlines()), 3)
            # An unexpected directory is refused even when partial is allowed.
            (source / "release-not-a-target").mkdir()
            with self.assertRaises(ValueError):
                assemble(source, root / "junk", "0.1.0", commit, allow_partial=True)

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
    all_.add_argument("--allow-partial", action="store_true")
    cover = sub.add_parser("coverage")
    cover.add_argument("bundle", type=Path)
    a = parser.parse_args()
    if a.command == "test":
        if not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful():
            raise SystemExit(1)
    elif a.command == "package":
        package(a.binary, a.output, a.version, a.target, a.commit)
    elif a.command == "coverage":
        print("\n".join(coverage(a.bundle)))
    else:
        assemble(a.source, a.output, a.version, a.commit, a.allow_partial)
