import copy
import unittest
from coverage_contract import evaluate_contract, validate_contract, rt_case_contract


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

    def test_diagnostic_and_failed_status_cannot_satisfy_contract(self):
        log = ("test tests::one ... ok\ntest tests::one ... FAILED\n"
               "successes:\n---- other stdout ----\ntest lifecycle ... ok\n"
               "test result: FAILED.\n")
        passed, rows = evaluate_contract(self.contract, self.modules, log)
        self.assertNotIn("tests::one", passed)
        self.assertNotIn("lifecycle", passed)
        self.assertEqual(rows["lib"]["missing"], ["tests::one"])

    def test_original_rt_cases_require_exact_pass_and_never_promote_partial(self):
        cases = [f"RT-C{i:02}" for i in range(1, 22)] + [f"RT-U{i:02}" for i in range(1, 34)]
        lines = [f"| {case} | Fixture | `tests::one` | PARTIAL | Limit |" for case in cases]
        lines[0] = lines[0].replace("PARTIAL", "PASS")
        result = rt_case_contract("\n".join(lines), {"tests::one"})
        self.assertEqual(len(result), 54)
        self.assertEqual(result["RT-C01"]["required_missing"], [])
        self.assertEqual(result["RT-C02"]["original_case_status"], "PARTIAL")
        self.assertEqual(rt_case_contract("\n".join(lines), set())["RT-C01"]["required_missing"],
                         ["tests::one"])
        with self.assertRaises(ValueError):
            rt_case_contract("\n".join(lines[:-1]), set())
        with self.assertRaises(ValueError):
            rt_case_contract("\n".join([lines[0], *lines]), set())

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
