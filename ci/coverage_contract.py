"""Fail-closed validation of the executable feature coverage contract."""
import re

REQUIRED_JOURNEYS = {"local_lifecycle", "cli", "scale", "safety"}
TEST_NAME = re.compile(r"[A-Za-z0-9_]+(?:::[A-Za-z0-9_]+)*\Z")


def validate_contract(contract, modules):
    if not isinstance(contract, dict) or set(contract) != {"modules", "journeys"}:
        raise ValueError("Invalid contract sections")
    for section, expected in (("modules", modules), ("journeys", REQUIRED_JOURNEYS)):
        mapping = contract[section]
        if not isinstance(mapping, dict) or set(mapping) != set(expected):
            raise ValueError(f"Incorrect {section} coverage keys")
        for feature, tests in mapping.items():
            if not isinstance(tests, list) or not tests:
                raise ValueError(f"Empty or invalid test mapping: {feature}")
            if any(not isinstance(test, str) or not TEST_NAME.fullmatch(test) for test in tests):
                raise ValueError(f"Invalid test identifier: {feature}")
            if len(set(tests)) != len(tests):
                raise ValueError(f"Duplicate test mapping: {feature}")
    if set(contract["modules"]) & set(contract["journeys"]):
        raise ValueError("Overlapping coverage keys")


def evaluate_contract(contract, modules, log):
    validate_contract(contract, modules)
    # Grouped libtest output lists execution statuses before diagnostics.
    # Ignore printed test-like lines in the stdout/stderr sections.
    passed = set()
    failed = set()
    diagnostics = False
    for line in log.splitlines():
        if line.startswith(("successes:", "failures:", "---- ")):
            diagnostics = True
        elif line.startswith("test result:"):
            diagnostics = False
        elif not diagnostics:
            match = re.fullmatch(r"test (.+?) \.\.\. (ok|FAILED|ignored)(?:,.*)?", line)
            if match:
                (passed if match[2] == "ok" else failed).add(match[1])
    passed -= failed
    rows = {}
    for mapping in contract.values():
        for feature, required in mapping.items():
            rows[feature] = {"required": required, "missing": [test for test in required if test not in passed]}
    return passed, rows



def rt_case_contract(matrix, passed):
    """Reconcile the original RT matrix without promoting related-only cases."""
    expected = {f"RT-C{i:02}" for i in range(1, 22)} | {f"RT-U{i:02}" for i in range(1, 34)}
    rows = {}
    for line in matrix.splitlines():
        if not re.match(r"^\| RT-[CU]\d\d \|", line):
            continue
        fields = [field.strip() for field in line.split("|")[1:-1]]
        if len(fields) != 5:
            raise ValueError("Malformed RT matrix row")
        case, _, evidence, status, _ = fields
        if case in rows or status not in {"PASS", "PARTIAL", "NOT RUN", "BLOCKED"}:
            raise ValueError("Duplicate or invalid RT case")
        tests = re.findall(r"`([^`]+)`", evidence)
        if any(not TEST_NAME.fullmatch(test) for test in tests):
            raise ValueError("Invalid RT test identifier")
        if status == "PASS" and not tests:
            raise ValueError("PASS requires direct executable evidence")
        rows[case] = {"original_case_status": status, "mapped_tests": tests,
                      "observed_tests": [test for test in tests if test in passed],
                      "required_missing": [test for test in tests if test not in passed]
                                          if status == "PASS" else []}
        if set(rows) == expected:
            break
    if set(rows) != expected:
        raise ValueError("Missing original RT case identifiers")
    return rows
