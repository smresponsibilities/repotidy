import copy
import unittest
from coverage_contract import evaluate_contract, validate_contract


class ContractTests(unittest.TestCase):
    def setUp(self):
        self.contract = {"modules": {"lib": ["tests::one"]}, "journeys": {
            "local_lifecycle": ["lifecycle"], "cli": ["cli_test"],
            "scale": ["scale_test"], "safety": ["safety_test"]}}
        self.modules = {"lib"}

    def test_valid_and_executed(self):
        log = "\n".join(f"test {test} ... ok" for group in self.contract.values() for tests in group.values() for test in tests)
        passed, rows = evaluate_contract(self.contract, self.modules, log)
        self.assertEqual(len(passed), 5)
        self.assertTrue(all(not row["missing"] for row in rows.values()))

    def test_missing_or_ignored_is_not_pass(self):
        _, rows = evaluate_contract(self.contract, self.modules, "test tests::one ... ignored\ntest lifecycle ... FAILED")
        self.assertTrue(all(row["missing"] for row in rows.values()))

    def test_interleaved_diagnostics_never_manufacture_a_pass(self):
        log = 'test tests::one ... sanitized HTTP trace: ["GET /user HTTP/1.1"]\nok\n'
        passed, rows = evaluate_contract(self.contract, self.modules, log)
        self.assertNotIn("tests::one", passed)
        self.assertEqual(rows["lib"]["missing"], ["tests::one"])
        grouped = 'test tests::one ... ok\n\n---- tests::one stdout ----\nsanitized HTTP trace: ["GET /user HTTP/1.1"]\n'
        passed, rows = evaluate_contract(self.contract, self.modules, grouped)
        self.assertIn("tests::one", passed)
        self.assertEqual(rows["lib"]["missing"], [])

    def test_empty_duplicate_invalid_and_removed_mappings(self):
        for value in ([], ["tests::one", "tests::one"], [""], [None], "tests::one"):
            with self.subTest(value=value), self.assertRaises(ValueError):
                contract = copy.deepcopy(self.contract)
                contract["modules"]["lib"] = value
                validate_contract(contract, self.modules)
        for section, key in (("modules", "lib"), ("journeys", "safety")):
            with self.subTest(section=section), self.assertRaises(ValueError):
                contract = copy.deepcopy(self.contract)
                del contract[section][key]
                validate_contract(contract, self.modules)

    def test_new_module_and_overlapping_keys_fail(self):
        with self.assertRaises(ValueError):
            validate_contract(self.contract, {"lib", "new"})
        self.contract["modules"]["cli"] = ["tests::two"]
        with self.assertRaises(ValueError):
            validate_contract(self.contract, {"lib", "cli"})


if __name__ == "__main__":
    unittest.main()
