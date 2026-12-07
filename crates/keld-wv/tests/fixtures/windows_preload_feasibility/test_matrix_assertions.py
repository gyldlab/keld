"""Offline checks for natural-forcing summary evidence."""
import unittest

from matrix_assertions import assert_natural_forcing


class WorkloadSummaryTest(unittest.TestCase):
    def setUp(self):
        self.config = {
            "url": "fixture:old",
            "successorUrl": "fixture:next",
            "variant": "busy",
            "busyMs": 50,
        }
        self.result = {
            "nativeCreated": True,
            "status": "OBSERVED",
            "traceFailure": None,
            "browserExited": True,
            "cleanup": dict.fromkeys((
                "controllerClosed", "browserExitEventObserved",
                "browserHandleSignaled", "profileRemoved", "windowDestroyed",
                "complete",
            ), True),
            "scenario": {
                "raceOrigin": "NATURAL",
                "successorContentLoading": {"source": "fixture:next", "nativeSeq": 2},
                "oldDocumentObservationTag": "expected",
                "oldMessagesObserved": 0,
                "atRiskCount": 0,
            },
            "messages": [],
        }

    def test_workload_required_even_when_reported_counts_agree(self):
        self.result["messages"].append({
            "source": "fixture:old", "nativeSeq": 1,
            "body": {"kind": "forcing-burst", "tag": "unrelated"},
        })
        with self.assertRaisesRegex(AssertionError, "no matching workload"):
            assert_natural_forcing(self.result, self.config)

    def test_observed_workload_does_not_require_late_arrivals(self):
        self.result["messages"].append({
            "source": "fixture:old", "nativeSeq": 1,
            "body": {"kind": "forcing-burst", "tag": "expected"},
        })
        self.result["scenario"]["oldMessagesObserved"] = 1
        summary = assert_natural_forcing(self.result, self.config)
        self.assertEqual(summary["ruleExercise"], "RULE_NOT_EXERCISED")
        self.assertEqual(summary["atRiskCount"], 0)
        self.assertEqual(summary["fullRuleDiscrimination"], "NOT_RUN")

    def test_no_force_control_can_report_no_workload(self):
        self.config["variant"] = "no-force"
        summary = assert_natural_forcing(self.result, self.config)
        self.assertEqual(summary["oldMessagesObserved"], 0)
        self.assertEqual(summary["ruleExercise"], "RULE_NOT_EXERCISED")


if __name__ == "__main__":
    unittest.main()
