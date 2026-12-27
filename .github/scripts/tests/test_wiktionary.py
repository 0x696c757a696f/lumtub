"""Tests of .github/learning/wiktionary.py, on lines shaped like kaikki.org's."""

import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).parents[2] / 'learning' / 'wiktionary.py'


def verb(word, meaning, forms):
    return {
        'word': word,
        'lang_code': 'pl',
        'pos': 'verb',
        'senses': [{'glosses': [meaning]}],
        'forms': [{'form': form, 'tags': ['present']} for form in forms],
    }


def built(entries):
    """The base words of each word in the dictionary made of [entries]."""
    with tempfile.TemporaryDirectory() as folder:
        out = pathlib.Path(folder)
        lines = ''.join(json.dumps(e, ensure_ascii=False) + '\n' for e in entries)
        (out / 'pl.jsonl').write_text(lines, encoding='utf-8')
        (out / 'zh.jsonl').write_text('', encoding='utf-8')
        subprocess.run(
            [sys.executable, SCRIPT, out / 'zh.jsonl', out, f'pl={out / "pl.jsonl"}'],
            check=True,
            capture_output=True,
            env={**os.environ, 'MIN_WORDS': '1'},
        )
        rows = (out / 'pl-wiktionary.tsv').read_text(encoding='utf-8').splitlines()
    return {row.split('\t')[0]: row.split('\t')[6].split('|') for row in rows}


class ReflexiveVerbs(unittest.TestCase):
    def test_a_polish_verb_is_found_without_its_sie(self):
        words = built(
            [
                verb('bać się', 'to be afraid', ['boję się', 'boisz się']),
                verb('robić', 'to do', ['robię']),
            ]
        )
        self.assertEqual(words['boję'], ['bać się'])
        self.assertEqual(words['bać'], ['bać się'])
        self.assertEqual(words['robię'], ['robić'])
        self.assertNotIn('boję się', words)


if __name__ == '__main__':
    unittest.main()
