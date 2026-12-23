"""Rerun jobs cancelled by hosted-runner capacity, once, on a pull request.

A cancelled job cannot retry itself from inside a workflow. A job at the end of
the run asks the REST API which jobs were cancelled, and reruns each one that
was cancelled on its first attempt. It never retries a failed job (a real
failure is left to a person) and never retries a job that already ran twice, so
a capacity outage cannot loop. It is best effort: an absent or read-only token
prints a message and succeeds.
"""
import argparse
import json
import os
import unittest
import urllib.error
import urllib.request


def plan(jobs, ignored=()):
    """Decide which cancelled jobs to rerun, from the run's job list.

    Returns (decision, job ids). Running jobs have no conclusion yet and are
    ignored; skipped jobs are fine. Jobs named in ignored are derived summaries
    of other jobs (certification, the retry job itself) and do not count as a
    failure of their own. Any other failure means no retry at all.
    """
    done = [job for job in jobs if job.get("conclusion") is not None
            and job.get("name") not in ignored]
    if any(job["conclusion"] == "failure" for job in done):
        return "failed", []
    cancelled = [job for job in done if job["conclusion"] == "cancelled"]
    if not cancelled:
        return "none", []
    # run_attempt is 1 on the first attempt; a job already retried has 2 or more.
    rerun = [job["id"] for job in cancelled if job.get("run_attempt", 1) == 1]
    if not rerun:
        return "exhausted", []
    return "retry", rerun


class Api:
    def __init__(self, base, repo, token):
        self.base = base.rstrip("/")
        self.repo = repo
        self.token = token

    def call(self, path, method="GET"):
        request = urllib.request.Request(
            self.base + "/repos/" + self.repo + path, method=method,
            headers={"Accept": "application/vnd.github+json",
                     "Authorization": "Bearer " + self.token,
                     "X-GitHub-Api-Version": "2022-11-28"})
        with urllib.request.urlopen(request, timeout=60) as response:
            data = response.read()
        return json.loads(data) if data else None


def main(run_id):
    token = os.environ.get("GH_TOKEN")
    if not token:
        print("no token: cancelled jobs are left for a person")
        return
    api = Api(os.environ.get("GITHUB_API_URL", "https://api.github.com"),
              os.environ["GITHUB_REPOSITORY"], token)
    try:
        jobs = []
        page = 1
        while True:
            listing = api.call(f"/actions/runs/{run_id}/jobs?per_page=100&page={page}")
            jobs.extend(listing["jobs"])
            if len(listing["jobs"]) < 100:
                break
            page += 1
        decision, rerun = plan(jobs, ignored=tuple(
            name for name in os.environ.get("RETRY_IGNORED", "").split(",") if name))
        print("decision:", decision, "rerun:", rerun)
        if decision != "retry":
            return
        for job_id in rerun:
            api.call(f"/actions/jobs/{job_id}/rerun", method="POST")
            print("rerun job", job_id)
    except urllib.error.HTTPError as error:
        # A token that cannot rerun (read-only, for example from a fork) must
        # not turn this green workflow red; the job is left visible. Print the
        # response body, because 403 alone does not say why.
        print(f"{error.code} {error.reason}: cancelled jobs are left for a person")
        print("body:", error.read().decode("utf-8", "replace")[:500])


class Tests(unittest.TestCase):
    def test_plan(self):
        self.assertEqual(plan([]), ("none", []))
        self.assertEqual(plan([{"id": 1, "conclusion": "success"},
                               {"id": 2, "conclusion": None}]), ("none", []))
        self.assertEqual(plan([{"id": 1, "conclusion": "cancelled", "run_attempt": 1},
                               {"id": 2, "conclusion": "success", "run_attempt": 1}]), ("retry", [1]))
        # A real failure means a person looks at it; nothing is retried.
        self.assertEqual(plan([{"id": 1, "conclusion": "cancelled", "run_attempt": 1},
                               {"id": 2, "conclusion": "failure", "run_attempt": 1}]), ("failed", []))
        # A job already retried once is not retried again.
        self.assertEqual(plan([{"id": 1, "conclusion": "cancelled", "run_attempt": 2}]), ("exhausted", []))
        self.assertEqual(plan([{"id": 1, "conclusion": "cancelled", "run_attempt": 1},
                               {"id": 2, "conclusion": "cancelled", "run_attempt": 2}]), ("retry", [1]))
        self.assertEqual(plan([{"id": 1, "conclusion": "skipped", "run_attempt": 1}]), ("none", []))
        # A derived summary job's failure (certification, retry itself) is not
        # evidence of its own and does not veto a retry.
        self.assertEqual(plan([{"id": 1, "name": "build", "conclusion": "cancelled", "run_attempt": 1},
                               {"id": 2, "name": "certification", "conclusion": "failure", "run_attempt": 1},
                               {"id": 3, "name": "retry", "conclusion": "success", "run_attempt": 1}],
                              ignored=("certification", "retry")), ("retry", [1]))
        # An ignored name only stops that job counting; a real failure still does.
        self.assertEqual(plan([{"id": 1, "name": "build", "conclusion": "cancelled", "run_attempt": 1},
                               {"id": 2, "name": "native", "conclusion": "failure", "run_attempt": 1}],
                              ignored=("certification", "retry")), ("failed", []))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("test", "run"))
    parser.add_argument("--run-id", type=int)
    args = parser.parse_args()
    if args.command == "run":
        if args.run_id is None:
            parser.error("--run-id is required")
        main(args.run_id)
    else:
        if not unittest.TextTestRunner(verbosity=2).run(
                unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful():
            raise SystemExit(1)
