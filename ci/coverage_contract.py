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
    passed = set(re.findall(r"^test (.+?) \.\.\. ok\s*$", log, re.M))
    rows = {}
    for mapping in contract.values():
        for feature, required in mapping.items():
            rows[feature] = {"required": required, "missing": [test for test in required if test not in passed]}
    return passed, rows
