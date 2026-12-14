"""Check canonical acceptance bookkeeping, never certify underlying evidence."""
import argparse
from collections import Counter
from pathlib import Path
import re
import unittest


COUNTS = {2: 5, 3: 4, 4: 5, 5: 4, 6: 5, 7: 5, 8: 5, 9: 5,
          10: 5, 11: 5, 12: 5, 13: 5}
EXPECTED = [f"{issue}.{item}" for issue, count in COUNTS.items()
            for item in range(1, count + 1)]
STATUSES = ("PASS", "PARTIAL", "FAIL", "BLOCKED", "NOT RUN")
HEADER = "| ID | Required behavior | Implementation/test location | Exact executable test or job | Evidence | Evidence SHA | Status | Remaining limitation / verified scope | Close? |"
SUMMARY = re.compile(r"^\*\*PASS (\d+); PARTIAL (\d+); FAIL (\d+); BLOCKED (\d+); NOT RUN (\d+)\. (\d+)/58 criteria closeable\b")


def validate(text):
    lines = text.splitlines()
    index = lines.index(HEADER)
    summaries = [m for line in lines[:index] if (m := SUMMARY.match(line))]
    if len(summaries) != 1:
        raise ValueError("expected one current summary before canonical table")
    summary = tuple(map(int, summaries[0].groups()))
    separator = lines[index + 1].strip()
    if not re.fullmatch(r"\|(?:\s*:?-+:?\s*\|){9}", separator):
        raise ValueError("invalid canonical table separator")
    rows = []
    for line in lines[index + 2:]:
        if not line.startswith("|"):
            break
        if not line.endswith("|"):
            raise ValueError("unterminated canonical row")
        fields = [field.strip() for field in line.split("|")[1:-1]]
        if len(fields) != 9 or any(not field for field in fields):
            raise ValueError("malformed canonical row")
        identifier, status, close = fields[0], fields[6], fields[8]
        if status not in STATUSES:
            raise ValueError(f"invalid status: {identifier}")
        if status == "PASS":
            if not close.startswith("Yes — ") or not close[6:].strip():
                raise ValueError(f"PASS lacks scoped closure: {identifier}")
        elif close != "No":
            raise ValueError(f"non-PASS closure: {identifier}")
        rows.append((identifier, status))
    if [identifier for identifier, _ in rows] != EXPECTED:
        raise ValueError("canonical criterion IDs missing, duplicated or reordered")
    counts = Counter(status for _, status in rows)
    actual = tuple(counts[status] for status in STATUSES) + (counts["PASS"],)
    if summary != actual:
        raise ValueError("summary disagrees with canonical rows")
    return {status: counts[status] for status in STATUSES}


class ContractTests(unittest.TestCase):
    def fixture(self):
        summary = "**PASS 1; PARTIAL 57; FAIL 0; BLOCKED 0; NOT RUN 0. 1/58 criteria closeable**"
        rows = [f"| {identifier} | requirement | code | test | evidence | sha | "
                + ("PASS | scope | Yes — tested scope |" if i == 0 else "PARTIAL | scope | No |")
                for i, identifier in enumerate(EXPECTED)]
        return "\n".join([summary, "", HEADER, "|---" * 9 + "|", *rows, "", *rows])

    def test_canonical_ignores_historical_rows(self):
        self.assertEqual(validate(self.fixture())["PASS"], 1)

    def test_rejects_invalid_bookkeeping(self):
        original = self.fixture()
        changes = [("PASS 1;", "PASS 2;"), ("1/58", "0/58"),
                   ("| 2.2 |", "| 2.1 |"), ("| 2.2 |", "| 2.9 |"),
                   ("| PARTIAL | scope | No |", "| PARTIAL | scope | Yes — scope |"),
                   ("| PASS | scope | Yes — tested scope |", "| PASS | scope | No |"),
                   ("| PARTIAL |", "| UNKNOWN |"), ("| code |", "|  |"),
                   ("|---|---", "|---"), ("| 2.2 |", "\n| 2.2 |")]
        for old, new in changes:
            with self.subTest(old=old, new=new), self.assertRaises(ValueError):
                validate(original.replace(old, new, 1))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scorecard", type=Path)
    args = parser.parse_args()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(ContractTests)
    if not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful():
        raise SystemExit(1)
    print(validate(args.scorecard.read_text(encoding="utf-8")))
