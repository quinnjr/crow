#!/usr/bin/env python

# Copyright 2023 The Servo Project Developers. See the COPYRIGHT
# file at the top-level directory of this distribution.
#
# Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
# http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
# <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
# option. This file may not be copied, modified, or distributed
# except according to those terms.

import logging
import unittest
from typing import Type


class TestGithubActionRunURLRegex(unittest.TestCase):
    """Tests that the URL used for detecting Github action runs works correctedly."""

    def test_action_run_url(self) -> None:
        from . import update

        simple_url = "https://github.com/servo/servo/actions/runs/19952163512"
        self.assertRegexpMatches(simple_url, update.GITHUB_ACTION_RUN_URL_REGEX)
        match = update.GITHUB_ACTION_RUN_URL_REGEX.search(simple_url)
        assert match
        self.assertEquals(match.group(1), "servo/servo")
        self.assertEquals(match.group(2), "19952163512")

        url_with_cases = "https://github.com/CaMeL/CaSe/actions/runs/19952163512"
        match = update.GITHUB_ACTION_RUN_URL_REGEX.search(url_with_cases)
        assert match
        self.assertEquals(match.group(1), "CaMeL/CaSe")

        url_with_bad_run_id = "https://github.com/servo/servo/actions/runs/19952aa163512"
        match = update.GITHUB_ACTION_RUN_URL_REGEX.search(url_with_bad_run_id)
        self.assertIsNone(match)


def run_tests() -> bool:
    verbosity = 1 if logging.getLogger().level >= logging.WARN else 2

    def run_suite(test_case: Type[unittest.TestCase]) -> bool:
        return (
            unittest.TextTestRunner(verbosity=verbosity)
            .run(unittest.TestLoader().loadTestsFromTestCase(test_case))
            .wasSuccessful()
        )

    return all(
        [
            run_suite(TestGithubActionRunURLRegex),
        ]
    )
