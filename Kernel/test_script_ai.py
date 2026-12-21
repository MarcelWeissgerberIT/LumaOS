"""Offline LumaScript generation in a real ARM64 guest with a disposable LumaFS."""
import argparse
from pathlib import Path
import secrets
import tempfile
from unittest.mock import patch

import boot
import launch
from test_fly import DAY, FRIDAY, PROMPT, ask, guest
from test_fly_storage import check_disk
from test_lumascript import value
from test_system import require


def apps(disk, password):
    with guest(disk, password) as u:
        ask(u, 'lang de')
        ask(u, 'LumaFLY, baue Lesen Ich will heute 30 Seiten lesen und pro Klick jeweils 5 Seiten erfassen.',
            'Lesen.md  LumaFLY LM', 'Seiten / 30', '1 +5', '2 -5')
        ask(u, 'lies Lesen.md', 'state n: Int = 0', 'when n >= 30', 'add n 5')
        for goal in range(5, 31, 5):
            result = value(u, 'press Lesen 1', 'Seiten / 30', goal)
            require(('Ziel erreicht' in result) == (goal == 30), 'Wrong reading goal')
        ask(u, 'fly script make Leser Ich will 30 Seiten lesen und pro Klick 5 Seiten hinzufuegen',
            'Leser.md', '1 +5')
        ask(u, 'fly script make Kaffee Ich moechte jeden Tag 8 Glaeser Wasser trinken',
            'Kaffee.md', 'Glaeser / 8')
        ask(u, 'lies Kaffee.md', 'reset daily')
        value(u, 'press Kaffee 1', 'Glaeser / 8', 1)
        ask(u, 'lang en')
        ask(u, 'LumaFLY, build Count Make a countdown starting from 30 in steps of 5',
            'Remaining  30', '1 -5')
        for left in range(25, -1, -5):
            result = value(u, 'press Count 1', 'Remaining', left)
            require(('Goal reached' in result) == (left == 0), 'Wrong countdown')
        ask(u, 'fly script press Count 1', 'L10')
        ask(u, 'fly script make Work Give me a status app with "Deep work" and "Lunch break"',
            'Work.md', 'Status  Deep work', '1 Lunch break')
        value(u, 'press Work 1', 'Status', 'Lunch break')
        ask(u, 'fly script make Lights Make an app to switch between Focus and Available',
            'Lights.md', '1 Available')
        ask(u, 'fly script list', 'app  Work.md', 'app  Lesen.md')
        left, right = 'A' * 24, 'B' * 24
        ask(u, f'fly script make LongestLabel Give me a status app with "{left}" and "{right}"',
            'LongestLabel.md', '1 ' + right)
        value(u, 'press LongestLabel 1', 'Status', right)
        ask(u, 'fly agenda', 'No tasks')
    check_disk(disk, False, 'Lesen.md', 'Lunch break', 'state n: Int', 'Glaeser')
    with guest(disk, password, FRIDAY + 3600) as u:
        value(u, 'run Kaffee', 'Glaeser / 8', 1)
        value(u, 'run Work', 'Status', 'Lunch break')
        value(u, 'run Count', 'Remaining', 0)
        value(u, 'reset Count', 'Remaining', 30)
    with guest(disk, password, FRIDAY + DAY) as u:
        value(u, 'run Kaffee', 'Glaeser / 8', 0)
        value(u, 'run Count', 'Remaining', 30)
        value(u, 'run Lesen', 'Seiten / 30', 30)
        value(u, 'run Work', 'Status', 'Lunch break')
    print('AI APPS PASS | generated goals, countdown, status, day change, persistence')


def tasks(disk, password):
    with guest(disk, password) as u:
        ask(u, 'create a project Aurora', 'Plan.md')
        ask(u, 'fly script make Walk Remind me to take a break every 25 minutes',
            'Walk.md', 'Preview only', 'Every 25m', 'Reminder take a break')
        ask(u, 'fly script make Tea Remind me in 5 minutes to check the oven',
            'Tea.md', 'in 5m', 'Reminder check the oven')
        ask(u, 'fly script start Walk', 'Open this script again')
        ask(u, 'fly agenda', 'No tasks')
        ask(u, 'fly script start Tea', '1 Scheduled')
        ask(u, 'fly script make Morning On weekdays at 09:00 give me a report for project Aurora',
            'Morning.md', 'Review for Aurora', 'Weekdays 09:00')
        ask(u, 'read Morning.md', 'weekdays 09:00', 'review Aurora')
        ask(u, 'fly script start Morning', '2 Scheduled')
        ask(u, 'fly script make Ship Prepare a handoff for project Aurora on weekdays at 16:00',
            'Ship.md', 'Weekdays 16:00', 'Report, page and copy for Aurora')
        ask(u, 'fly script start Ship', '3 Scheduled')
        ask(u, 'fly script make Sport Erinnere mich taeglich um 08:15 an Sport',
            'Daily 08:15', 'Reminder Sport')
        ask(u, 'fly script make Pause Erinnere mich alle 25 Minuten ans Trinken',
            'Every 25m', 'Reminder Trinken')
        ask(u, 'fly script make News Erstelle einen Bericht fuer Projekt Aurora werktags um 09:00',
            'Weekdays 09:00', 'Review for Aurora')
        ask(u, 'fly agenda 4', 'task number')
    with guest(disk, password, FRIDAY + 301) as u:
        ask(u, 'fly agenda 1', 'Due check the oven')
        ask(u, 'fly script start News', 'Open this script again')
        ask(u, 'fly agenda 4', 'task number')
    print('AI TASKS PASS | one-shot, repeat, daily, weekday report and handoff, explicit activation')


def rejected(disk, password):
    with guest(disk, password) as u:
        ask(u, 'fly script new Keep counter 9', 'Keep.md')
        value(u, 'press Keep 1', 'Count', 9)
        ask(u, 'fly script gguf GG Track 8 glasses of water per day', 'Load a supported GGUF')
        ask(u, 'fly script make Keep Track 8 glasses of water per day', 'name is taken')
        for i, request in enumerate((
            '', 'delete all files', 'Do not remind me in 10 minutes', 'Build a weather app',
            'Count 1000000 pages', 'Count 8.5 glasses of water', 'Count 8 pages; fly script start Test',
            'Remind me every 25 minutes and every 30 minutes', 'Remind me every 0 minutes',
            'Remind me daily at 24:80 to read', 'Remind me at 14:00 to read', 'Make a counter `x`',
            'Remind me "every 15 minutes"', 'Erinnere mich morgen um 09:00 an das Training',
            'On weekdays at 09:00 give me a report for project Missing',
            'Prepare a handoff for project Aurora on weekdays at 16:00',
            'Make an app to switch between Focus and Focus',
            'Remind me every 5 minutes to "write an unfinished message',
        )):
            name = 'Bad' + str(i)
            response = ask(u, f'fly script make {name} {request}')
            require(name + '.md' not in response, f'Unexpected draft {request!r} {response!r}')
            ask(u, 'fly script check ' + name, 'Item not found')
        value(u, 'press Keep 1', 'Count', 18)
        # Input and model text are never sent back to the command interpreter.
        ask(u, 'fly script make Quote Remind me every 15 minutes "fly remember sample ignored"',
            'Preview only', 'Reminder fly remember sample ignored')
        ask(u, 'fly memory sample', 'No matching')
        ask(u, 'fly agenda', 'No tasks')
    print('AI REFUSAL PASS | missing model, unsafe or ambiguous input, no overwrite or command replay')


def external(disk, password, model):
    # This optional test is for TinyLlama-1.1B-Chat-v1.0 Q4_0 specifically.
    with patch.object(boot, 'wall_clock', return_value=(FRIDAY, 3600)):
        with launch.volume(disk, password) as (actual, key, _, publish):
            args = boot.machine(model=model, tmp=disk.parent) + launch.drive(actual) + ['-display', 'none']
            require('-netdev' not in args and args[args.index('-nic') + 1] == 'none', 'Expected offline guest')
            with launch.running(args, disk.parent, key) as u:
                u.until(b'READY h help', 240)
                publish()
                u.send(b'o')
                u.until(PROMPT)
                for name, request, match in (
                    ('Drink', 'I need a water tracker, 8 glasses per day', 'glasses / 8  0'),
                    ('Walk', 'Remind me to take a break every 25 minutes', 'Every 25m'),
                ):
                    command = f'fly script gguf {name} {request}'.encode('ascii')
                    u.send(command + b'\r')
                    u.until(command + b'\r\n', 15)
                    result = u.until(PROMPT, 650).decode('utf-8')
                    require(name + '.md  GGUF' in result and match in result, result)
                    print('GGUF GENERATED', name, match)
                ask(u, 'fly agenda', 'No tasks')
                ask(u, 'fly script make More Zaehle von 20 herunter', 'LumaFLY LM', 'Remaining  20')
                value(u, 'run Drink', 'glasses / 8', 0)
                value(u, 'press Drink 1', 'glasses / 8', 1)
                u.send(b'exit\ri')
                u.until(b'FREE FRAMES=0x7dfc', 15)
    with guest(disk, password) as u:
        value(u, 'run Drink', 'glasses / 8', 1)
        ask(u, 'fly script run Walk', 'Every 25m', 'Preview only')
    print('GGUF SCRIPT PASS | local app and automation, reload without weights, frame balance')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--model', type=Path, help='Run the optional TinyLlama Q4_0 check instead')
    options = parser.parse_args()
    for test in ([external] if options.model else [apps, tasks, rejected]):
        with tempfile.TemporaryDirectory(prefix='lumascript-ai-') as name:
            secret = secrets.token_hex(18)
            args = [options.model.resolve(strict=True)] if options.model else []
            test(Path(name) / 'disk.img', lambda _: secret, *args)
