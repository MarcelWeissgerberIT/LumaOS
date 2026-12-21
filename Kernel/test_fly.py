"""LumaFLY on real ARM64. Only the boot clock and temporary disk are supplied by the test."""
from contextlib import contextmanager
from datetime import datetime, timezone
from pathlib import Path
import secrets
import tempfile
from unittest.mock import patch

import boot
import launch
from locales import compile as texts
from test_system import require


FRIDAY = int(datetime(2026, 12, 18, 8, 0, tzinfo=timezone.utc).timestamp())
DAY = 86400
PROMPT = b'Luma > '


@contextmanager
def guest(disk, password, stamp=FRIDAY, zone=3600):
    with launch.volume(disk, password) as (actual, key, _, publish):
        with patch.object(boot, 'wall_clock', return_value=(stamp, zone)):
            args = boot.machine(tmp=disk.parent) + launch.drive(actual) + ['-display', 'none']
        require('-netdev' not in args and args[args.index('-nic') + 1] == 'none', 'Expected offline guest')
        with launch.running(args, disk.parent, key) as uart:
            uart.until(b'READY h help')
            publish()
            uart.send(b'o')
            uart.until(PROMPT)
            yield uart
            uart.send(b'exit\ri')
            uart.until(b'FREE FRAMES=0x7dfc', 12)


def ask(uart, command, *wanted):
    uart.send(command.encode('ascii') + b'\r')
    # A notification can redraw the idle prompt just before input.
    uart.until(command.encode('ascii') + b'\r\n', 15)
    reply = uart.until(PROMPT, 15).decode('utf-8')
    for value in wanted:
        require(value in reply, f'{command!r}: missing {value!r} in {reply!r}')
    return reply


def memory(disk, password):
    table = texts.translations(texts.ROOT, 'fly')
    with guest(disk, password) as u:
        # New and legacy spellings share one assistant and the existing short commands.
        for alias in ('LumaFLY', 'lUmaFLy', 'Lumafly', 'fly'):
            ask(u, alias, 'LumaFLY  /  Personal assistant')
        ask(u, 'my name is Ada.', 'Remembered')
        ask(u, 'who am i?', 'name = Ada')
        ask(u, 'LUMAfLy, who am i?', 'name = Ada')
        ask(u, 'lumafly memory name', 'name = Ada')
        ask(u, 'fly memory name', 'name = Ada')
        ask(u, 'remember drink Tea', 'Remembered')
        ask(u, 'what is my drink?', 'drink = Tea')
        ask(u, 'fly remember DRINK Coffee', 'updated')
        ask(u, 'fly find off', 'Coffee')
        ask(u, 'fly remember all nowhere', 'Use a key')
        ask(u, 'fly remember 1invalid nowhere', 'Use a key')
        ask(u, 'fly remember a ' + 'x'*81, 'up to 80')
        ask(u, 'fly remember action fly forget all', 'Remembered')
        ask(u, 'fly memory action', 'fly forget all')
        ask(u, 'fly memory name', 'Ada')
        ask(u, 'fly forget #3', 'removed')
        ask(u, 'fly memory action', 'No matching')
        ask(u, 'note Hint.txt fly remember danger YES', 'Note saved')
        ask(u, 'read Hint.txt', 'fly remember danger YES')
        ask(u, 'fly memory danger', 'No matching')
        for code in ('de', 'fr', 'it', 'fi', 'zh', 'en'):
            lang = {k: v.decode() for k, v in table[code].items()}
            ask(u, 'lang ' + code)
            ask(u, lang['VERB_WHO'] + '?', 'Ada')
            verb = 'fly ' + lang['VERB_REMEMBER']
            ask(u, verb + ' sample ' + code, lang['MEMORY_SAVED'])
            ask(u, 'fly ' + lang['VERB_MEMORY'] + ' sample', 'sample = ' + code)
            ask(u, 'fly ' + lang['VERB_FORGET'] + ' sample', lang['MEMORY_REMOVED'])
            ask(u, 'fly ' + lang['VERB_EVERY'] + ' 1w Routine', lang['LATER'], 'Routine')
            ask(u, 'fly ' + lang['VERB_CANCEL'] + ' 1', lang['TASK_CANCELLED'])
            ask(u, lang['VERB_BRIEF'] + '?', lang['TODAY_EMPTY'])
            ask(u, lang['VERB_REMIND_IN'] + ' 45 ' + lang['VERB_MINUTES'] + ' Call', lang['LATER'], 'Call')
            ask(u, lang['VERB_REMIND_DAILY'] + ' 09:20 Coffee', lang['DAILY'], 'Coffee')
            ask(u, lang['VERB_REMIND_WEEKDAYS'] + ' 10:00 Walk', lang['WEEKDAYS'], 'Walk')
            ask(u, 'fly ' + lang['VERB_TODAY'], '2 09:20 Coffee', '1 09:45 Call', '3 10:00 Walk')
            ask(u, 'fly', '09:20 Coffee')
            today = ask(u, lang['VERB_BRIEF'] + '?', 'Walk')
            require(today.index('Coffee') < today.index('Call') < today.index('Walk'), 'Daily order')
            for n in range(1,4):
                ask(u, 'fly cancel ' + str(n), lang['TASK_CANCELLED'])
            if code == 'de':
                ask(u, 'LumaFLY, erinnere mich in 1 Stunde an den Einkauf', 'Geplant', 'In 1h')
                ask(u, 'Erinnere mich in 20 Minuten an die Post', 'Geplant', 'In 20m')
                ask(u, 'Was steht heute an?', '10:00 an den Einkauf', '09:20 an die Post')
                ask(u, 'fly entferne 1', 'entfernt')
                ask(u, 'fly entferne 2', 'entfernt')
        ask(u, 'fly forget drink', 'removed')
        for i in range(15):
            ask(u, f'fly remember key{i} value{i}', 'Remembered')
        ask(u, 'fly memory 8', 'key14 = value14')
        ask(u, 'fly find value', 'key0', 'key1', 'fly find #2 value')
        ask(u, 'fly find #2 value', 'key2', 'key3', 'fly find #3 value')
        ask(u, 'fly remember full refused', 'All 16')
        ask(u, 'fly remember key14 replacement', 'updated')
        ask(u, 'create a project Orbit', 'Project created')
        ask(u, 'create a project Alba', 'Project created')
        ask(u, 'fly project', '1 Alba', '2 Orbit')
        ask(u, 'fly project 2', 'Active project Orbit')
        ask(u, 'fly', 'fly backup 1d')
    with guest(disk, password) as u:
        ask(u, 'show the project', 'Orbit')
        ask(u, 'fly memory key14', 'replacement')
        ask(u, 'fly memory drink', 'No matching')
        ask(u, 'fly forget all', 'Tasks are unchanged')
        ask(u, 'fly memory', 'Nothing saved')
        ask(u, 'fly project', 'Nothing saved')
        ask(u, 'fly auto off', 'memory is off')
        ask(u, 'my name is Eve')
        ask(u, 'who am i?', 'No matching')
        ask(u, 'use project Alba', 'Active project')
        ask(u, 'fly remember language Rust', 'Remembered')
    with guest(disk, password) as u:
        ask(u, 'show the project', 'Choose a project')
        ask(u, 'fly memory language', 'Rust')
        ask(u, 'fly auto on', 'memory is on')
    print('FLY MEMORY PASS | six locales, name, key recall, data isolation, project history, opt-out, restart')


def schedule(disk, password):
    with guest(disk, password) as u:
        ask(u, 'fly in 0s bad', 'short description')
        ask(u, 'fly every 1s bad', 'short description')
        ask(u, 'fly daily 24:00 bad', 'short description')
        ask(u, 'fly weekdays 09:60 bad', 'short description')
        ask(u, 'fly every 366d bad', 'short description')
        ask(u, 'fly backup 1h ../Orbit', 'small local')
        ask(u, 'fly in 5s fly forget all', '1 Scheduled', 'fly forget all')
        u.until(b'LumaFLY  /  Due tasks', 15)
        u.until(PROMPT)
        ask(u, 'fly agenda 1', 'Due fly forget all')
        ask(u, 'fly memory language', 'Rust')
        ask(u, 'fly done 1', 'Completed', 'Runs 1')
        ask(u, 'fly done 1', 'unavailable')
        ask(u, 'fly cancel 1', 'removed')
        ask(u, 'fly weekdays 08:00 Standup', '1 Scheduled', 'Weekdays 08:00')
        ask(u, 'fly daily 10:00 Walk', '2 Scheduled', 'Daily 10:00')
        ask(u, 'fly every 1h Drinking water', '3 Scheduled', 'Every 1h')
        ask(u, 'fly pause 3', 'Paused')
        ask(u, 'use project Orbit', 'Active project')
        ask(u, 'fly backup 1d', '4 Scheduled', 'Backup Orbit')
        ask(u, 'fly backup 1d Orbit', 'small local')
        for i in range(5, 9):
            ask(u, f'fly every 4w Task{i}', f'{i} Scheduled')
        ask(u, 'fly every 1h Extra', 'All 8')
        ask(u, 'fly agenda', 'Standup', 'Task8')
        for i in range(5, 9):
            ask(u, f'fly cancel {i}', 'removed')
    with guest(disk, password, FRIDAY + 2*DAY + 300) as u:
        # Sunday, 09:05 local time. No weekend standup. One missed copy,
        # no duplicate work for the two elapsed days.
        ask(u, 'fly agenda 1', 'Scheduled Standup', 'Weekdays 08:00')
        ask(u, 'fly agenda 2', 'Due Walk')
        today = ask(u, 'fly today', '2 * Walk')
        require(all(name not in today for name in ('Standup','Drinking water','Orbit')), f'Exclude later/paused {today!r}')
        ask(u, 'fly agenda 3', 'Paused')
        ask(u, 'fly resume 3', 'Scheduled')
        ask(u, 'fly run 3', 'Due Drinking water')
        ask(u, 'fly done 3', 'Scheduled', 'Runs 1')
        ask(u, 'fly done 2', 'Scheduled', 'Daily 10:00')
        ask(u, 'fly agenda 4', 'Runs 1', 'Fly-001')
        ask(u, 'read Fly-001/Plan.txt', 'Open questions')
        ask(u, 'read Fly-002/Plan.txt', 'Item not found')
    with guest(disk, password, FRIDAY + 2*DAY + 300) as u:
        ask(u, 'fly agenda 4', 'Runs 1')
        ask(u, 'fly agenda 2', 'Scheduled Walk')
        for i in range(2, 5):
            ask(u, 'fly run 4', f'Fly-00{i}', f'Runs {i}')
        ask(u, 'fly agenda 4', 'Completed', 'Fly-004')
        ask(u, 'fly run 4', 'unavailable')
        ask(u, 'fly cancel 4', 'removed')
        ask(u, 'read Fly-001/Plan.txt', 'Open questions')
    with guest(disk, password, FRIDAY + 3*DAY) as u:
        ask(u, 'fly agenda 1', 'Due Standup')
        ask(u, 'fly done 1', 'Scheduled', 'Runs 1')
        ask(u, 'fly agenda 4', 'Choose a task')
    with guest(disk, password, 0) as u:
        ask(u, 'fly in 10m Wait', 'No clock')
        ask(u, 'fly memory language', 'Rust')
    print('FLY PLAN PASS | idle timer, weekdays, offset, overdue work, pause, recovery, bounded snapshots')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumafly-') as name:
        disk = Path(name) / 'fly.img'
        secret = secrets.token_hex(18)
        memory(disk, lambda _: secret)
        schedule(disk, lambda _: secret)
