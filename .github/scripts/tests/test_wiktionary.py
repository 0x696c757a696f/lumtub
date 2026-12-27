"""Tests of .github/learning/wiktionary.py, on lines shaped like kaikki.org's."""

import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).parents[2] / 'learning' / 'wiktionary.py'


def verb(word, meaning, forms=(), tags=()):
    return {
        'word': word,
        'lang_code': 'pl',
        'pos': 'verb',
        'senses': [{'glosses': [meaning], 'tags': list(tags)}],
        'forms': [{'form': form, 'tags': ['present']} for form in forms],
    }


def built(english, chinese):
    """The dictionary's lines, cut at tabs, by word."""
    with tempfile.TemporaryDirectory() as folder:
        out = pathlib.Path(folder)
        for name, entries in {'pl': english, 'zh': chinese}.items():
            lines = ''.join(json.dumps(e, ensure_ascii=False) + '\n' for e in entries)
            (out / f'{name}.jsonl').write_text(lines, encoding='utf-8')
        subprocess.run(
            [sys.executable, SCRIPT, out / 'zh.jsonl', out, f'pl={out / "pl.jsonl"}'],
            check=True,
            capture_output=True,
            env={**os.environ, 'MIN_WORDS': '1'},
        )
        rows = (out / 'pl-wiktionary.tsv').read_text(encoding='utf-8').splitlines()
    return {row.split('\t')[0]: row.split('\t') for row in rows}


class PolishVerbs(unittest.TestCase):
    def test_a_reflexive_verb_has_the_meanings_listed_with_its_sie(self):
        words = built(
            [verb('bać', 'to be afraid', ['boję', 'boi się']), verb('robić', 'to do', ['robię'])],
            [verb('bać się', '害怕'), verb('robić', '做')],
        )
        self.assertEqual(words['bać'][4], '〔się〕v. 害怕')
        self.assertEqual(words['robić'][4], 'v. 做')
        self.assertEqual(words['boję'][6], 'bać')
        self.assertNotIn('boi się', words)

    def test_a_meaning_that_needs_sie_says_so(self):
        words = built([verb('czuć', 'to smell'), verb('czuć', 'to feel', tags=['reflexive'])], [])
        self.assertEqual(words['czuć'][5], 'v. to smell\\nv. (się) to feel')

    def test_a_form_listed_without_a_meaning_has_none(self):
        words = built([verb('robić', 'to do', ['robię'])], [verb('robię', '')])
        self.assertEqual(words['robię'][4], '')
        self.assertEqual(words['robię'][6], 'robić')


if __name__ == '__main__':
    unittest.main()
