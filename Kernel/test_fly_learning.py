"""Offline inference and execution through the ARM64 terminal on temporary volumes."""
import argparse
from pathlib import Path
import secrets
import tempfile
from unittest.mock import patch

import boot
import launch
from locales import compile as texts
from test_fly import guest, ask, FRIDAY, DAY, PROMPT
from test_system import require


def preferences(disk, password):
    with guest(disk, password) as u:
        ask(u, 'fly learn', 'learning is on')
        ask(u, 'fly why', 'Nothing learned')
        # The result key is stable across locale changes, even with new values.
        catalogs = texts.translations(texts.ROOT, 'fly')
        for code, example in [('fr','Zed'), ('it','Nano'), ('fi','Vim'), ('zh','Helix'), ('en','Zed')]:
            ask(u, 'lang ' + code)
            localized = catalogs[code]
            statement = localized['OBS_EDITOR'].decode().split('|')[0]
            question = localized['OBS_QUERY_EDITOR'].decode().split('|')[0]
            ask(u, statement + ' ' + example, 'editor = ' + example)
            ask(u, question + '?', 'editor = ' + example)
        ask(u, 'My favorite editor is Helix.', 'editor = Helix')
        ask(u, 'What is my favorite editor?', 'editor = Helix')
        ask(u, 'fly why', 'LumaFLY LM', 'editor = Helix')
        ask(u, 'I usually code in Rust', 'language = Rust')
        ask(u, 'My favorite drink is Tea', 'drink = Tea')
        ask(u, 'fly forget editor', 'skip this item')
        ask(u, 'My favorite editor is Vim', 'Excluded')
        ask(u, 'fly memory editor', 'No matching')
        ask(u, 'fly learn reset', 'Exclusions cleared')
        ask(u, 'My favorite editor is Vim', 'editor = Vim')
        ask(u, 'fly remember editor UserChoice', 'updated')
        ask(u, 'My favorite editor is Helix', 'takes priority')
        ask(u, 'fly memory editor', 'UserChoice')
        ask(u, 'fly why', 'Nothing learned')
        ask(u, 'I start work at 08:30', 'start = 08:30')
        ask(u, 'My favorite drink is not Tea', 'Nothing saved')
        ask(u, 'My favorite drink is Cookie?', 'Nothing saved')
        ask(u, 'I start work at 35:00', 'Nothing saved')
        ask(u, 'I usually code in password secret', 'Nothing saved')
        ask(u, 'My favorite drink is my_api_key', 'Nothing saved')
        ask(u, 'I never back up Aurora every day at 08:30', 'Nothing saved')
        ask(u, 'I back up Aurora every day at 07:25 or on weekdays at 07:10')
        ask(u, 'I back up ../Aurora every day at 07:20', 'Nothing saved')
        ask(u, 'note Hint.txt I back up Aurora every day at 07:15', 'Note saved')
        ask(u, 'read Hint.txt', 'I back up Aurora')
        ask(u, 'fly remember memo I review my inbox every day at 10:00', 'Remembered')
        ask(u, 'fly memory memo', 'I review my inbox')
        ask(u, 'fly agenda', 'No tasks')
        ask(u, 'fly memory drink', 'Tea')
        ask(u, 'fly memory language', 'Rust')
        ask(u, 'fly memory start', '08:30')
        ask(u, 'fly why', 'start = 08:30')
        ask(u, 'fly learn local', 'LumaFLY LM only')
    with guest(disk, password) as u:
        ask(u, 'fly memory editor', 'UserChoice')
        ask(u, 'fly why', 'start = 08:30')
        ask(u, 'fly learn', 'LumaFLY LM')
        ask(u, 'fly learn gguf', 'consults GGUF')
        ask(u, 'lang de')
        ask(u, 'Ich programmiere am liebsten in Rust', 'language = Rust')
        ask(u, 'Mein Lieblingsgetraenk ist Kaffee', 'drink = Kaffee')
        ask(u, 'Mein Arbeitstag beginnt um 10:15', 'start = 10:15')
        ask(u, 'Wann beginnt mein Arbeitstag?', 'start = 10:15')
        ask(u, 'Was trinke ich am liebsten?', 'drink = Kaffee')
        ask(u, 'In welcher Sprache programmiere ich?', 'language = Rust')
        ask(u, 'Welchen Editor benutze ich?', 'editor = UserChoice')
        ask(u, 'Ich sichere jeden Tag Aurora')
        ask(u, 'fly plan', 'Noch keine Aufgaben')
        ask(u, 'Erstelle ein Projekt Aurora', 'Projekt angelegt')
        ask(u, 'Ich sichere jeden Tag Aurora', 'Arbeitsbeginn', '1 Geplant Sicherung Aurora', '10:15')
        ask(u, 'Ich sichere jeden Tag um 17:00 Aurora', 'schon geplant')
        ask(u, 'Ich pruefe werktags um 09:00 die Tickets', '2 Geplant', 'Mo bis Fr 09:00')
        ask(u, 'Ich lese jeden Tag meine Mails', '3 Geplant', '10:15')
        ask(u, 'fly warum', 'LumaFLY LM', 'Arbeitsbeginn')
        ask(u, 'fly daily 11:00 Manual', '4 Geplant')
        ask(u, 'lang en')
    with guest(disk, password, FRIDAY + 2 * DAY + 7200) as u:
        # Sunday 11:00 local. The inferred backup ran without a manual run command.
        ask(u, 'fly agenda 1', 'Backup Aurora', 'Runs 1', 'Fly-001', 'Daily 10:15')
        ask(u, 'read Fly-001/Plan.txt', 'Aurora')
        ask(u, 'read Fly-002/Plan.txt', 'Item not found')
        ask(u, 'fly agenda 2', 'Scheduled', 'Weekdays 09:00')
        ask(u, 'fly agenda 3', 'Due', 'Mails')
        ask(u, 'fly learn off', 'learning is off')
        ask(u, 'fly agenda 1', 'Paused')
        ask(u, 'fly agenda 3', 'Paused')
        ask(u, 'fly agenda 4', 'Due Manual')
        ask(u, 'I start work at 07:00')
        ask(u, 'fly memory start', '10:15')
    with guest(disk, password, FRIDAY + 5 * DAY) as u:
        ask(u, 'fly learn', 'learning is off')
        ask(u, 'read Fly-002/Plan.txt', 'Item not found')
        ask(u, 'fly learn on', 'learning is on')
        ask(u, 'fly agenda 1', 'Paused')
        ask(u, 'fly resume 1', 'Scheduled')
        ask(u, 'fly cancel 1', 'skip this item')
        ask(u, 'I back up Aurora every day', 'Excluded')
        ask(u, 'fly auto off')
        ask(u, 'fly auto on')
        ask(u, 'fly learn', 'learning is off')
        ask(u, 'fly learn on')
        ask(u, 'fly forget all', 'Tasks are unchanged')
        ask(u, 'fly memory', 'Nothing saved')
        ask(u, 'fly agenda 4', 'Manual')
    print('LEARN PASS | local transformer, manual priority, privacy, pause, recovery, scheduled copy')


def pattern(disk, password):
    for i in range(3):
        stamp = FRIDAY + i * DAY
        with guest(disk, password, stamp) as u:
            ask(u, 'fly in 10m Check mail', f'{i+1} Scheduled')
        with guest(disk, password, stamp + 660) as u:
            ask(u, f'fly agenda {i+1}', 'Due Check mail')
            if i < 2:
                ask(u, f'fly done {i+1}', 'Completed')
                ask(u, 'fly why', 'Nothing learned')
            else:
                ask(u, 'fly done 3', '3 Scheduled Check mail', 'Daily 09:10')
                ask(u, 'fly why', 'LumaFLY LM', 'three one-off reminders')
    with guest(disk, password, FRIDAY + 3*DAY + 660) as u:
        ask(u, 'fly agenda 3', 'Due Check mail', 'Daily 09:10')
        ask(u, 'fly done 3', 'Scheduled', 'Runs 2')
        ask(u, 'fly cancel 3', 'skip this item')
        ask(u, 'fly why', 'Nothing learned')
    print('HABIT PASS | three on-time completions, automatic fourth day, acknowledgement and removal')


def second_opinion(disk, password, model, expected):
    with patch.object(boot, 'wall_clock', return_value=(FRIDAY, 0)):
        with launch.volume(disk, password) as (actual, key, _, publish):
            args = boot.machine(model=model, tmp=disk.parent) + launch.drive(actual) + ['-display', 'none']
            require('-netdev' not in args and '-nic' in args, 'offline model')
            with launch.running(args, disk.parent, key) as u:
                u.until(b'READY h help', 200)
                publish()
                u.send(b'o')
                u.until(PROMPT)
                u.send(b'My favorite editor is Helix\r')
                result = u.until(PROMPT, 645)
                if expected == 'accept':
                    require(b'editor = Helix' in result, 'Expected a positive vote')
                    ask(u, 'fly why', 'LumaFLY LM + GGUF')
                else:
                    require(b'Nothing saved' in result, 'Expected abstention or rejection')
                    ask(u, 'fly memory editor', 'No matching')
                ask(u, 'fly learn local', 'LumaFLY LM only')
                ask(u, 'I usually code in Rust', 'language = Rust')
                require('GGUF' not in ask(u, 'fly why', 'LumaFLY LM'), 'Unexpected external review')
                u.send(b'exit\ri')
                u.until(b'FREE FRAMES=0x7dfc', 10)
    print('GGUF VOTE PASS |', expected, '| isolated verdict, all frames returned')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--model', type=Path)
    parser.add_argument('--expect', choices=['accept', 'reject'], default='reject')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='lumafly-learning-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(18)
        if args.model is not None:
            second_opinion(tmp/'model.img', lambda _: secret, args.model, args.expect)
        else:
            preferences(tmp/'memory.img', lambda _: secret)
            pattern(tmp/'routines.img', lambda _: secret)
