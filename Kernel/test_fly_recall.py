"""Read-only local retrieval of private LumaFLY facts on an offline ARM64 guest."""
from pathlib import Path
import re
import secrets
import tempfile

from locales import compile as texts
from test_fly import PROMPT, ask, guest
from test_system import require
from test_vault import digest


def results(uart, query, expected):
    reply = ask(uart, query).removesuffix(PROMPT.decode()).splitlines()
    require(1 <= len(reply) <= 3, 'Unexpected number of ranked facts')
    previous = 100
    for row in reply:
        match = re.fullmatch(r'(\d+)% (.+ = .+)', row)
        require(match and 1 <= int(match[1]) <= previous, f'Invalid result {row!r}')
        previous = int(match[1])
    require(reply[0].endswith('% ' + expected), f'{query!r}: received {reply!r}')
    return reply


def recall(disk, password):
    with guest(disk, password) as u:
        ask(u, 'fly remember drink coffee', 'Remembered')
        ask(u, 'fly remember action fly forget all', 'Remembered')
        ask(u, 'fly recall', 'fly recall TOPIC')
        results(u, 'fly recall action', 'action = fly forget all')
        keys = ('editor', 'editorx', 'editorxx', 'editorxxx')
        for key in keys:
            ask(u, f'fly remember {key} Vim', 'Remembered')
        rows = results(u, 'fly recall Vim', 'editor = Vim')
        require(len(set(rows)) == 3, 'Expected three distinct results')
        value = 'Vim ' + 'x'*76
        for key in keys:
            ask(u, f'fly remember {key} {value}', 'updated')
        rows = results(u, 'fly recall Vim', 'editor = ' + value)
        require(len(rows) == 2 and all(row.endswith(value) for row in rows),
                'Long replies must end at a complete result')
        ask(u, 'fly forget all', 'Tasks are unchanged')
        ask(u, 'fly remember drink coffee', 'Remembered')
    before = digest(disk)
    with guest(disk, password) as u:
        for code, catalog in texts.translations(texts.ROOT, 'fly').items():
            ask(u, 'lang ' + code)
            cmd = 'fly ' + catalog['VERB_RECALL'].decode()
            results(u, cmd + ' Getraenk', 'drink = coffee')
            results(u, 'fly recall Getraenk', 'drink = coffee')
            ask(u, cmd + ' Texteditor', catalog['NO_MATCH'].decode())
        ask(u, 'lang en')
        ask(u, 'fly memory drink', 'drink = coffee')
    require(digest(disk) == before, 'A recall query changed the volume')
    print('LUMAFLY RECALL PASS | local ranking, live facts only, six locales, read-only replay')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumafly-recall-') as name:
        secret = secrets.token_hex(18)
        recall(Path(name) / 'recall.img', lambda _: secret)
