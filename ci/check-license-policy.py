"""Check that the credential audit cannot weaken the application policy."""
import argparse
from pathlib import Path
import tomllib
import unittest
import copy


def validate(application, credential):
    if application.keys() != credential.keys():
        raise ValueError("policy sections differ")
    for name in application:
        if name != "licenses" and application[name] != credential[name]:
            raise ValueError(f"credential {name} policy differs")
    app = application["licenses"]
    fixture = credential["licenses"]
    if app.keys() != fixture.keys():
        raise ValueError("license policy keys differ")
    if any(app[k] != fixture[k] for k in app if k != "allow"):
        raise ValueError("non-allowlist license policy differs")
    for allow in (app["allow"], fixture["allow"]):
        if (not isinstance(allow, list) or not allow
                or any(not isinstance(x, str) or not x for x in allow)
                or len(allow) != len(set(allow))):
            raise ValueError("invalid license allowlist")
    if not set(fixture["allow"]) <= set(app["allow"]):
        raise ValueError("credential graph permits a license not allowed by the application")
    return len(app["allow"]), len(fixture["allow"])


class PolicyTests(unittest.TestCase):
    def test_narrower_policy_and_refusals(self):
        app = {
            "graph": {"targets": ["target"]},
            "advisories": {"yanked": "deny"},
            "sources": {"unknown-git": "deny"},
            "licenses": {"private": {"ignore": True}, "allow": ["MIT", "ISC"]},
        }
        fixture = copy.deepcopy(app)
        fixture["licenses"]["allow"] = ["MIT"]
        self.assertEqual(validate(app, fixture), (2, 1))
        for section, key, value in (
            ("graph", "targets", []),
            ("advisories", "yanked", "warn"),
            ("sources", "unknown-git", "allow"),
            ("licenses", "private", {"ignore": False}),
            ("licenses", "allow", ["MIT", "GPL-3.0-only"]),
            ("licenses", "allow", ["MIT", "MIT"]),
            ("licenses", "allow", []),
            ("licenses", "allow", "MIT"),
        ):
            with self.subTest(section=section, key=key, value=value):
                changed = copy.deepcopy(fixture)
                changed[section][key] = value
                with self.assertRaises(ValueError):
                    validate(app, changed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("application", type=Path)
    parser.add_argument("credential", type=Path)
    args = parser.parse_args()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(PolicyTests)
    if not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful():
        raise SystemExit(1)
    with args.application.open("rb") as f:
        application = tomllib.load(f)
    with args.credential.open("rb") as f:
        credential = tomllib.load(f)
    app_count, fixture_count = validate(application, credential)
    print(f"Policy subset verified: application={app_count}, credential={fixture_count}")
