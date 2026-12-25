"""Tests of breaking_update.py, on bodies shaped like Dependabot's."""

import importlib.util
import pathlib
import unittest

_SPEC = importlib.util.spec_from_file_location(
    'breaking_update', pathlib.Path(__file__).parents[1] / 'breaking_update.py'
)
breaking_update = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(breaking_update)
held = breaking_update.held

NOTES = """
<details>
<summary>Release notes</summary>
<blockquote>
<ul>
<li>Bump actions/download-artifact from 4 to 8 (<a href="https://example.com/150">#150</a>)</li>
<li>[various] Convert example boilerplate from Java to Kotlin</li>
</ul>
</blockquote>
</details>
"""


def group(title, rows, listed=None):
    table = ''.join(
        f'| [{name}](https://example.com/{name}) | `{old}` | `{new}` |\n' for name, old, new in rows
    )
    lines = ''.join(
        f'Updates `{name}` from {old} to {new}\n{NOTES}\n'
        for name, old, new in (rows if listed is None else listed)
    )
    body = f'Bumps the rust group with {len(rows)} updates:\n\n'
    if table:
        body += f'| Package | From | To |\n| --- | --- | --- |\n{table}\n'
    return title, body + lines


class BreakingUpdateTest(unittest.TestCase):
    def test_a_patch_update_is_merged_whatever_its_release_notes_bump(self):
        title = 'Bump actions/upload-pages-artifact from 5.0.0 to 5.0.1'
        body = (
            'Bumps [actions/upload-pages-artifact](https://example.com/a) from 5.0.0 to 5.0.1.'
            f'\n{NOTES}'
        )
        self.assertEqual(held(title, body), [])

    def test_a_minor_update_after_1_0_is_merged(self):
        title = 'Bump http from 1.6.0 to 1.7.0'
        self.assertEqual(
            held(title, 'Bumps [http](https://example.com/h) from 1.6.0 to 1.7.0.'), []
        )

    def test_a_major_update_is_left_for_review(self):
        title = 'Bump actions/stale from 10.4.0 to 11.0.0'
        body = 'Bumps [actions/stale](https://example.com/s) from 10.4.0 to 11.0.0.'
        self.assertEqual(held(title, body), ['10.4.0 to 11.0.0'])

    def test_a_minor_update_before_1_0_is_left_for_review(self):
        title = 'Bump rusqlite from 0.43.0 to 0.44.0 in /native/lumtub_core'
        body = 'Bumps [rusqlite](https://example.com/r) from 0.43.0 to 0.44.0.'
        self.assertEqual(held(title, body), ['0.43.0 to 0.44.0'])

    def test_a_patch_update_before_1_0_is_merged(self):
        title = 'Bump oo7 from 0.7.1 to 0.7.2 in /native/lumtub_core in the rust group'
        body = (
            'Bumps the rust group in /native/lumtub_core with 1 update: '
            '[oo7](https://example.com/o).\n\nUpdates `oo7` from 0.7.1 to 0.7.2\n'
        )
        self.assertEqual(held(title, body), [])

    def test_a_group_is_merged_when_none_of_it_breaks(self):
        rows = [
            ('rustls', '0.23.48', '0.23.49'),
            ('tokio', '1.54.1', '1.54.2'),
            ('lindera', '7.3.0', '7.4.2'),
        ]
        title = 'Bump the rust group in /native/lumtub_core with 3 updates'
        self.assertEqual(held(*group(title, rows)), [])

    def test_a_group_is_left_for_review_for_each_breaking_update(self):
        rows = [
            ('sha2', '0.11.1', '0.11.3'),
            ('rquickjs', '0.14.0', '0.15.0'),
            ('windows', '0.62.2', '0.101.0'),
        ]
        title = 'Bump the rust group in /native/lumtub_core with 3 updates'
        self.assertEqual(held(*group(title, rows)), ['0.14.0 to 0.15.0', '0.62.2 to 0.101.0'])

    def test_a_group_cut_short_is_still_read_from_its_table(self):
        rows = [('crc32fast', '1.5.5', '1.5.6'), ('lindera', '6.2.0', '7.0.0')]
        title = 'Bump the rust group in /native/lumtub_core with 2 updates'
        self.assertEqual(held(*group(title, rows, listed=rows[:1])), ['6.2.0 to 7.0.0'])

    def test_a_group_with_updates_missing_is_left_for_review(self):
        rows = [('crc32fast', '1.5.5', '1.5.6'), ('flate2', '1.1.10', '1.1.11')]
        title, body = group('Bump the rust group with 2 updates', [], listed=rows[:1])
        self.assertEqual(held(title, body), ['only 1 of 2 updates could be read'])

    def test_a_pull_request_naming_no_update_is_left_for_review(self):
        self.assertEqual(held('Update the lockfile', NOTES), ['no update could be read'])

    def test_a_version_that_is_no_number_is_left_for_review(self):
        title = 'Bump some/action from abc1234 to def5678'
        self.assertEqual(held(title, ''), ['abc1234 to def5678 could not be read'])


if __name__ == '__main__':
    unittest.main()
