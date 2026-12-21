"""Exercise LumaScript through the real offline ARM64 console and encrypted LumaFS."""
from pathlib import Path
import re
import secrets
import tempfile

import launch
from locales import compile as texts
from test_fly import DAY, FRIDAY, ask, guest
from test_fly_storage import check_disk
from test_system import require


def install(disk, password, name, source):
    path = disk.parent / (name + '.md')
    path.write_bytes(source.encode('utf-8'))
    launch.start(launch.options().parse_args(['--import-file', str(path)]), disk, password)


def block(code):
    return '```lumascript\n' + code + '\n```\n'


def error(u, command, code, line):
    reply = ask(u, 'fly script ' + command, f'L{code:02}')
    require(re.search(rf'\bline {line}:[1-9]\d*\b', reply),
            f'Wrong Markdown line or missing column in {reply!r}')


def value(u, command, label, expected):
    reply = ask(u, 'fly script ' + command)
    require(any(row.split() == [*label.split(), *str(expected).split()] for row in reply.splitlines()),
            f'{command!r}: expected {label} = {expected} in {reply!r}')
    return reply


def apps(disk, password):
    # A different code example and prose must not be interpreted. Preserve
    # the exact UTF-8 bytes and original CRLF offsets in the imported file.
    prefix = '# Lab\n\n```text\nfly remember sample ignored\n```\n\n'
    program = '''app "Café"
// Display the count after each button
state total: Int = 2
show "Séances" total
when total >= 5 "Goal reached"
button "Plus" add total 3
button "Minus" sub total 4
button "Maximum" set total 999999'''
    original = (prefix + block(program)).replace('\n', '\r\n')
    original += ' ' * (4096 - len(original.encode()))  # Exact source-page limit.
    install(disk, password, 'Cafe', original)
    status = '''app "Office"
state mode: Text = "Ready"
show "Status" mode
when mode == "Busy" "Until noon"
button "Focus" set mode "Busy"
button "Rest" set mode "Away"'''
    install(disk, password, 'Office', block(status))
    install(disk, password, 'WrongOp', block(status.replace('set mode "Busy"', 'add mode 1')))
    with guest(disk, password) as u:
        ask(u, 'fly script new Steps counter 7', 'Steps.md')
        source = ask(u, 'read Steps.md', '```lumascript', 'state ', ': Int = 0')
        label = re.search(r'show "([^"]+)"', source)
        require(label, f'Missing counter label in {source!r}')
        value(u, 'press Steps 1', label[1], 7)
        library = ask(u, 'fly script list', 'app  Steps.md', 'app  Cafe.md', 'app  Office.md')
        require('WrongOp' not in library, 'Invalid source listed as runnable')
        ask(u, 'fly script edit Steps', 'requires the desktop')
        ask(u, 'fly script check Steps.md', 'Valid', 'Steps.md')
        value(u, 'press Steps 1', label[1], 14)
        value(u, 'press Steps 2', label[1], 7)
        value(u, 'press Steps 3', label[1], 0)
        ask(u, 'fly script new Steps counter 9', 'name is taken')
        value(u, 'run Steps.md', label[1], 0)
        value(u, 'press Steps 1', label[1], 7)
        initial = value(u, 'run Cafe', 'Séances', 2)
        require(all(s in initial for s in ('Café', 'Plus', 'Minus', 'Maximum'))
                and 'Goal reached' not in initial, f'Unexpected controls in {initial!r}')
        # A failed operation must not wrap, reset or mutate the last value.
        error(u, 'press Cafe 2', 10, 14)
        require('Goal reached' in value(u, 'press Cafe 1', 'Séances', 5), 'Condition not met')
        value(u, 'press Cafe 3', 'Séances', 999999)
        error(u, 'press Cafe 1', 10, 13)
        value(u, 'press Cafe 2', 'Séances', 999995)
        value(u, 'run Cafe', 'Séances', 999995)
        value(u, 'reset Cafe', 'Séances', 2)
        ask(u, 'fly script new Desk status', 'Desk.md')
        ask(u, 'read Desk.md', '```lumascript', ': Text = "')
        ask(u, 'fly script check Desk', 'Valid', 'Desk.md')
        ready = value(u, 'run Office', 'Status', 'Ready')
        require('Until noon' not in ready and 'Focus' in ready and 'Rest' in ready,
                f'Unexpected initial text state in {ready!r}')
        require('Until noon' in value(u, 'press Office 1', 'Status', 'Busy'), 'Text equality failed')
        error(u, 'check WrongOp', 3, 6)
        require('Until noon' not in value(u, 'press Office 2', 'Status', 'Away'),
                'Old conditional label survived the state change')
        value(u, 'run Office', 'Status', 'Away')
        value(u, 'reset Office', 'Status', 'Ready')
        ask(u, 'fly agenda', 'No tasks')
        ask(u, 'fly memory sample', 'No matching')
    result = disk.parent / 'export.md'
    launch.start(launch.options().parse_args(['--export-file', 'Cafe.md', '--to', str(result)]),
                 disk, password)
    require(result.read_bytes() == original.encode(), 'Running the app modified its source')
    check_disk(disk, False, 'Steps.md', 'Goal reached', 'button "Maximum"')
    print('LUMASCRIPT APPS PASS | templates, UTF-8, Int and Text, checked operations, conditions, export')


def automations(disk, password):
    install(disk, password, 'Once', block('automation "Once"\nin 10m\nremind "fly remember sample ignored"'))
    install(disk, password, 'Daily', block('automation "Desk"\ndaily 10:00\nremind "Clear desk"'))
    with guest(disk, password) as u:
        ask(u, 'read Once.md', 'fly remember sample ignored')
        ask(u, 'fly script check Once', 'Valid', 'Once.md')
        ask(u, 'fly script start Once')
        ask(u, 'fly agenda', 'No tasks')
        ask(u, 'fly script new Water reminder 5', 'Water.md', 'Preview')
        ask(u, 'read Water.md', 'every 5m', 'remind "Water"')
        ask(u, 'fly agenda', 'No tasks')
    with guest(disk, password) as u:
        # A preview is private to the current session and authorizes only
        # one explicit start of the selected automation.
        ask(u, 'fly script start Water')
        ask(u, 'fly agenda', 'No tasks')
        ask(u, 'fly script run Water.md', 'Preview', 'Water')
        ask(u, 'fly script list', 'automation  Water.md')
        ask(u, 'fly script start water', '1 Scheduled Water', 'Every 5m')
        ask(u, 'fly script start Water')
        ask(u, 'fly agenda 2', 'task number')
        ask(u, 'fly script run Water', 'Preview')
        ask(u, 'fly script start Water', 'already scheduled')
        ask(u, 'fly flow Aurora start', 'Ready Aurora')
        ask(u, 'fly script new Morning review Aurora', 'Morning.md', 'Preview')
        ask(u, 'fly script start Morning', '2 Scheduled', 'Weekdays 09:00')
        ask(u, 'fly script new Ship handoff Aurora', 'Ship.md', 'Preview')
        ask(u, 'fly script start Ship', '3 Scheduled', 'Weekdays 16:00')
        ask(u, 'fly script run Daily', 'Preview', 'Clear desk')
        ask(u, 'fly script run Once', 'Preview', 'fly remember sample ignored')
        ask(u, 'fly script start Daily')
        ask(u, 'fly agenda 4', 'task number')
        ask(u, 'fly script run Once', 'Preview')
        ask(u, 'fly script start Once', '4 Scheduled', 'fly remember sample ignored')
        ask(u, 'fly script run Daily', 'Preview', 'Clear desk')
        ask(u, 'fly script start Daily', '5 Scheduled Clear desk', 'Daily 10:00')
        ask(u, 'note Aurora/Team - [ ] Rehearse', 'Note saved')
        ask(u, 'list Aurora', '3 entries')
    # Friday 17:00 local time. One handoff, no replay of the reminder text.
    with guest(disk, password, FRIDAY + 8*3600) as u:
        ask(u, 'fly agenda 1', 'Due Water')
        ask(u, 'fly done 1', 'Scheduled', 'Runs 1')
        ask(u, 'fly agenda 2', 'Runs 0')
        ask(u, 'fly agenda 3', 'Runs 1', 'Fly-001.html', 'Backup Fly-001')
        ask(u, 'read Fly-001/Fly-001.md', '- [ ] Rehearse', 'Team.md L1')
        ask(u, 'fly agenda 4', 'Due fly remember sample ignored')
        ask(u, 'fly done 4', 'Completed')
        ask(u, 'fly memory sample', 'No matching')
        ask(u, 'fly agenda 5', 'Due Clear desk', 'Daily 10:00')
    # Monday 10:00. The review runs once and uses the saved project.
    with guest(disk, password, FRIDAY + 3*DAY + 3600) as u:
        ask(u, 'fly agenda 1', 'Due Water', 'Runs 1')
        ask(u, 'fly agenda 2', 'Runs 1', 'Fly-002.md')
        ask(u, 'fly agenda 3', 'Runs 1', 'Fly-001.html')
        ask(u, 'read Aurora/Fly-002.md', '- [ ] Rehearse')
        ask(u, 'read Aurora/Fly-002.html', 'Item not found')
        ask(u, 'fly agenda 4', 'Completed', 'Runs 1')
    print('LUMASCRIPT SCHEDULE PASS | preview, activation, recurring and one-shot tasks, handoff, review')


def diagnostics(disk, password):
    counter = 'app "Meter"\nstate n: Int = 1\nshow "Total" n\nbutton "Up" add n 1'
    timer = 'automation "Timer"\nevery 5m\nremind "Pause"'
    cases = [
        ('Unclosed', '# Text\n' + block(counter)[:-4], 1, 2),
        ('Two', block(timer) + block(timer), 1, 6),
        ('Syntax', block(timer + ' extra'), 2, 4),
        ('Type', block(counter.replace('Int', 'String')), 3, 3),
        ('Name', block(counter.replace('n:', '1n:')), 4, 3),
        ('Value', block(counter.replace('= 1', '= 1000000')), 5, 3),
        ('Reference', block(counter.replace('add n', 'add m')), 6, 5),
        ('Buttons', block(counter + '\nbutton "Up" set n 0'), 7, 6),
        ('Interval', block(timer.replace('5m', '59s')), 8, 3),
        ('Clock', block(timer.replace('every 5m', 'weekdays 24:00')), 8, 3),
        ('Action', block(timer.replace('remind', 'unknown')), 9, 4),
        ('Order', block(timer + '\nreview Aurora'), 11, 5),
        ('Label', block(counter.replace('Meter', 'a' * 33)), 12, 2),
    ]
    for name, source, _, _ in cases:
        install(disk, password, name, source)
    install(disk, password, 'Oversize', block(timer).ljust(4097))
    with guest(disk, password) as u:
        for name, _, code, line in cases:
            error(u, 'run ' + name, code, line)
        ask(u, 'fly script check Oversize', 'L13')
        ask(u, 'note Readme prose only', 'Note saved')
        ask(u, 'fly script run Readme', 'L01')
        for name in ('../Outside', 'Nested/File', 'Invalid.txt', 'x' * 13):
            ask(u, f'fly script new {name} counter')
        for i, template in enumerate(('counter 0', 'counter 1000', 'reminder 0',
                                      'reminder 1441', 'counter 1 extra', 'unknown')):
            ask(u, f'fly script new Invalid{i} {template}')
        ask(u, 'list', f'{len(cases) + 2} entries')
        ask(u, 'fly script list', 'LumaScript  0')
        ask(u, 'fly agenda', 'No tasks')
    print('LUMASCRIPT DIAGNOSTICS PASS | Markdown lines, types, names, order, effects, schedules, size')


def languages(disk, password):
    table = texts.translations(texts.ROOT, 'fly')
    with guest(disk, password) as u:
        for language, words in table.items():
            ask(u, 'lang ' + language)
            # Localized commands and labels share a single source grammar.
            name = 'Counter-' + language
            create = 'LumaFLY, ' + words['VERB_COUNTER_APP'].decode()
            ask(u, f'{create} {name} 999', name + '.md', words['LS_RESET'].decode())
            value(u, f'press {name} 1', words['LS_COUNT'].decode(), 999)
            create = 'LumaFLY, ' + words['VERB_STATUS_APP'].decode()
            ask(u, f'{create} Work-{language}', words['LS_FREE'].decode())
            ask(u, f'fly script press Work-{language} 1', words['LS_BUSY'].decode(), words['LS_FOCUS'].decode())
            create = 'LumaFLY, ' + words['VERB_TIMER_APP'].decode()
            ask(u, f'{create} Timer-{language} 25', words['FLOW_PREVIEW'].decode())
        ask(u, 'lang en')
        ask(u, 'fly agenda', 'No tasks')
        # A language switch must not rewrite a previously saved program.
        ask(u, 'fly script run Counter-de', table['de']['LS_RESET'].decode())
        pages = [ask(u, f'fly script list {i}', 'LumaScript  18') for i in range(1, 4)]
        for language in table:
            for kind in ('Counter', 'Timer', 'Work'):
                require(''.join(pages).count(f'{kind}-{language}.md') == 1, 'Wrong library page')
    print('LUMASCRIPT LOCALES PASS | six languages, natural requests, stable source')


def examples(disk, password):
    root = Path(__file__).parent / 'scripts'
    for path in sorted(root.glob('*.md')):
        install(disk, password, path.stem, path.read_text('utf-8'))
    with guest(disk, password) as u:
        ask(u, 'fly script list', 'LumaScript  6', 'app  Reading.md', 'app  Atlas.md')
        ask(u, 'fly script run Atlas', '1 Verantwortlich Mira', '2 Status In Arbeit')
        ask(u, 'fly script press Atlas 2', '2 Status Freigegeben')
        ask(u, 'fly script run Reading', 'Pages per session 10', 'Pages read 0')
        ask(u, 'fly script run Lesetag', 'Heute gelesene Seiten')
        for count in (10, 20, 30):
            reply = value(u, 'press Lesetag 1', 'Heute gelesene Seiten', count)
            require(('Tagesziel erreicht!' in reply) == (count == 30), 'Wrong reading goal')
        ask(u, 'fly script run Desk', 'Available')
        ask(u, 'fly script press Desk 1', 'Deep work', 'Back at noon')
        ask(u, 'fly script press Desk 2', 'On a break')
        ask(u, 'fly script run Pause', 'Preview', 'Every 25m')
        ask(u, 'fly script run Standup', 'Choose an existing project')
        ask(u, 'create a project Aurora', 'Plan.md')
        ask(u, 'fly script run Standup', 'Preview', 'Weekdays 09:00')
        ask(u, 'fly agenda', 'No tasks')
    print('LUMASCRIPT EXAMPLES PASS | six real Markdown documents')


if __name__ == '__main__':
    for test in (apps, automations, diagnostics, languages, examples):
        with tempfile.TemporaryDirectory(prefix='lumascript-') as name:
            key = secrets.token_hex(18)
            test(Path(name) / 'guest.img', lambda _: key)
