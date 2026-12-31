"""A run that a workflow starts wakes no `workflow_run`: Build's last job
starts Merge dependency updates and Retry and report itself. It must come
after every other job, or they would judge a run that has not ended; and the
report tells a failed test by its step's name."""

import re
import unittest
from pathlib import Path

WORKFLOWS = Path(__file__).resolve().parents[2] / "workflows"
JOB = re.compile(r"^  ([\w-]+):\n", re.M)
TEST_STEP = re.compile(r'\. == "([^"]+)"')


def read(name):
    return (WORKFLOWS / name).read_text(encoding="utf-8")


class HandOver(unittest.TestCase):
    def test_it_waits_for_every_other_job(self):
        jobs = read("build.yml").split("\njobs:\n", 1)[1]
        names = JOB.findall(jobs)
        self.assertEqual(names[-1], "hand-over")
        needs = jobs.split("\n  hand-over:\n", 1)[1].split("    if:", 1)[0]
        self.assertEqual(re.findall(r"^      - ([\w-]+)$", needs, re.M), names[:-1])

    def test_the_report_names_test_steps_that_exist(self):
        line = next(x for x in read("alarm.yml").splitlines() if "tests=$(" in x)
        names = TEST_STEP.findall(line)
        self.assertTrue(names)
        steps = read("build.yml") + read("checks.yml")
        for name in names:
            self.assertIn(f"- name: {name}\n", steps)


if __name__ == "__main__":
    unittest.main()
