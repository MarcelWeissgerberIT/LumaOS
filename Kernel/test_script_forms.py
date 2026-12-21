"""Offline ARM64 integration tests for window state and LumaFLY extensions."""
import argparse
from functools import partial
from pathlib import Path
import re
import secrets
import tempfile
from unittest.mock import patch

import boot
import launch
from test_fly import DAY, FRIDAY, ask, guest
from test_fly_storage import check_disk, console
from test_lumascript import block, install, value
from test_system import require
from test_vault import digest

READING = (Path(__file__).parent / 'scripts/Reading.md').read_text(encoding='utf-8')
CARD = block('''window "Card"
state note: Text = "Bücher"
state title: Text = ""
field "Note" note
show "Title" title
button "Copy" set title note
when title == "Bücher" "Saved"''')


def script(u, cmd, *wanted):
    return ask(u, 'fly script ' + cmd, *wanted)


def forms(disk, password):
    install(disk, password, 'Reading', READING)
    install(disk, password, 'Card', CARD)
    with guest(disk, password) as u:
        script(u, 'run Reading', '1 Book', '2 Books 0', '3 Pages per session 10', '4 Pages read 0')
        script(u, 'press Reading 1', 'L14')
        script(u, 'press Reading 3', 'L10')
        script(u, 'input Reading 4 19', 'L14')
        script(u, 'input Reading 3 hundred', 'L14')
        script(u, 'input Reading 3 1000000', 'L14')
        script(u, 'input Reading 1 ' + 'x'*25, 'L14')
        script(u, 'input Reading 3 15', '3 Pages per session 15')
        script(u, 'input Reading 1 The Trial', '1 Book The Trial', '3 Pages per session 15')
        script(u, 'press Reading 1', '2 Books 1', '1 The Trial')
        script(u, 'press Reading 2', '4 Pages read 15')
        script(u, 'press Reading 2', '4 Pages read 30', 'Reading goal reached')
        for i in range(2, 9):
            script(u, f'input Reading 1 Volume {i}', f'1 Book Volume {i}')
            script(u, 'press Reading 1', f'2 Books {i}')
        script(u, 'input Reading 1 Last volume', '1 Book Last volume')
        script(u, 'press Reading 1', 'L15')
        script(u, 'rows Reading', '1 The Trial', '8 Volume 8')
        script(u, 'remove Reading 2', '1 Book Last volume', '2 Books 7')
        script(u, 'remove Reading 8', 'L16')
        script(u, 'press Reading 1', '2 Books 8')
        require('Volume 2' not in script(u, 'rows Reading', '2 Volume 3', '8 Last volume'), 'Bad removal')
        script(u, 'run Card', '1 Note Bücher')
        script(u, 'press Reading 4', 'Open this script again')
        script(u, 'press Card 1', '2 Title Bücher', 'Saved')
        script(u, 'input Card 1 fly remember marker YES')
        script(u, 'press Card 1', '2 Title fly remember marker YES')
        ask(u, 'fly memory marker', 'No matching')
    check_disk(disk, False, 'The Trial', 'Last volume', 'Volume 3', 'fly remember marker')
    before = digest(disk)
    with guest(disk, password) as u:
        script(u, 'run Reading', '4 Pages read 30', '2 Books 8', 'Reading goal reached')
        script(u, 'rows Reading 8', '8 Last volume')
        script(u, 'run Card', '2 Title fly remember marker YES')
        script(u, 'check Reading', 'Valid')
        script(u, 'list', 'app  Reading.md', 'app  Card.md')
    require(digest(disk) == before, 'Inspection rewrote the volume')
    with console(disk, password, grow=True) as u:
        script(u, 'run Reading', '4 Pages read 30', '2 Books 8')
        script(u, 'rows Reading', '8 Last volume')
        script(u, 'press Reading 4', '4 Pages read 0', '2 Books 8')
    check_disk(disk, True, 'Last volume', 'fly remember marker')
    with guest(disk, password) as u:
        script(u, 'run Reading', '4 Pages read 0', '2 Books 8')
        script(u, 'reset Reading', '2 Books 0', '3 Pages per session 10')
        script(u, 'run Card', '2 Title fly remember marker YES')
    print('FORM PASS | four slots, input validation, arithmetic, full list, reboot, growth and reset')


def preview(u, name, description, target):
    text = script(u, f'extend {name} {description}', target + '.md')
    match = re.search(r'fly script apply (\S+) (\d+)', text)
    require(match and match[1] == name, 'Missing approval command ' + text)
    return 'apply ' + match[1] + ' ' + match[2]


def extensions(disk, password):
    original = '# Desk\n\n```text\napp "Example"\n```\n\n' + block('''// Keep comments
app "Reading"
state n: Int = 2
show "Pages" n
when n >= 6 "On target"
button "Next" add n 2''') + '\nEnd of guide.\n'
    original = original.replace('\n', '\r\n')
    install(disk, password, 'Desk', original)
    install(disk, password, 'Taken', block('''app "Names"
state entry: Int = 0
show "New item" entry
button "Add" add entry 5'''))
    with guest(disk, password) as u:
        value(u, 'run Desk', 'Pages', 2)
        value(u, 'press Desk 1', 'Pages', 4)
        one = preview(u, 'Desk', 'Add a counter', 'Desk-2')
        two = preview(u, 'Desk', 'Add a list', 'Desk-2')
        script(u, one, 'new preview')
        script(u, 'check Desk-2', 'Item not found')
        value(u, 'press Desk 1', 'Pages', 6)
        script(u, two, 'Desk-2.md', '1 Pages 6', 'On target', '3 List 0')
        script(u, two, 'new preview')
        script(u, 'input Desk-2 2 Test book')
        script(u, 'press Desk-2 2', '1 Test book')
        script(u, 'press Desk-2 1', '1 Pages 8')
        three = preview(u, 'Desk-2', 'Add a text field', 'Desk-2-2')
        script(u, three, '1 Pages 8', '4 Note', '1 Test book')
        script(u, 'input Desk-2-2 4 Private note', '4 Note Private note')
        script(u, 'extend Desk-2-2 Add a counter', '4 variables')
        script(u, 'extend Desk delete all files', 'Choose a list')
        script(u, 'new Tea reminder 25')
        script(u, 'extend Tea Add a list', 'Only apps')
        ask(u, 'fly agenda', 'No tasks')
        script(u, 'new Focus status')
        value(u, 'press Focus 1', 'Status', 'Focus')
        script(u, preview(u, 'Focus', 'Add a form', 'Focus-2'),
               '1 Status Focus', 'Do not disturb', '2 Name', '3 Note')
        collision = preview(u, 'Desk', 'Add a counter', 'Desk-3')
        script(u, 'new Desk-3 counter 7')
        script(u, collision, 'name is taken')
        value(u, 'press Desk-3 1', 'Count', 7)
        script(u, preview(u, 'Taken', 'Add a list', 'Taken-2'), '2 New item 2', '[2] Add 2')
        script(u, 'input Taken-2 2 Same names')
        script(u, 'press Taken-2 2', '1 Same names')
        script(u, 'press Taken-2 1', '1 New item 5', '1 Same names')
        stale = preview(u, 'Desk', 'Add a list', 'Desk-4')
    with guest(disk, password) as u:
        script(u, stale, 'new preview')
        value(u, 'run Desk', 'Pages', 6)
        script(u, 'run Desk-2', '1 Pages 8', '1 Test book')
        script(u, 'run Desk-2-2', '1 Pages 8', '1 Test book', '4 Note Private note')
        script(u, 'run Focus-2', '1 Status Focus', 'Do not disturb')
        script(u, 'press Focus-2 2', '1 Status Available')
        value(u, 'run Focus', 'Status', 'Focus')
    for name in ('Desk', 'Desk-2'):
        dst = disk.parent / (name + '-export.md')
        launch.start(launch.options().parse_args(['--export-file', name + '.md', '--to', str(dst)]),
                     disk, password)
        doc = dst.read_bytes().decode('utf-8')
        if name == 'Desk':
            require(doc == original, 'The original document changed')
        else:
            require(doc.startswith(original.split('app "Reading"')[0] + 'window "Reading"')
                    and doc.endswith('```\r\n\r\nEnd of guide.\r\n')
                    and 'Test book' not in doc, 'Unexpected source export')
    print('EXTENSION PASS | one-use preview, target collision, latest state, nested fork, exact source')


def generation(disk, password):
    with guest(disk, password) as u:
        script(u, 'make Shop I want a shopping list', 'Shop.md  LumaFLY LM', '2 List 0')
        script(u, 'make Info I want a form', 'Info.md  LumaFLY LM', '1 Name', '2 Note')
        script(u, 'new Manual form', '1 Name', '2 Note')
        script(u, 'new Books list', '2 List 0')
        ask(u, 'lang de')
        script(u, 'make Markt Ich brauche eine Einkaufsliste', 'Markt.md', '2 Liste 0')
        script(u, 'input Markt 1 Apfel')
        script(u, 'press Markt 1', '1 Apfel')
        cmd = preview(u, 'Markt', 'Ergaenze einen Zaehler', 'Markt-2')
        script(u, cmd, '1 Apfel')
        script(u, 'press Markt-2 2', '1 Apfel')
        ask(u, 'lang en')
        for code in ('de', 'fr', 'it', 'fi', 'zh', 'en'):
            ask(u, 'lang ' + code)
            script(u, 'new L-' + code + ' list', 'L-' + code + '.md')
            script(u, 'new F-' + code + ' form', 'F-' + code + '.md')
    print('LOCAL MODEL PASS | English and German descriptions, six localized list and form templates')


def diagnostics(disk, password):
    for name, old, new in [
        ('Duplicate', 'state pages:', 'state step:'),
        ('SecondList', 'state pages: Int = 0', 'state pages: List = []'),
        ('WrongView', 'list "Books"', 'field "Books"'),
        ('WrongType', 'append books book', 'append books step'),
        ('Hidden', 'field "Book"', 'show "Book"'),
        ('TooMany', 'when pages', 'state extra: Int = 0\nwhen pages'),
        ('TooLong', 'book: Text = ""', 'book: Text = "' + '界'*9 + '"')]:
        install(disk, password, name, READING.replace(old, new))
    install(disk, password, 'Daily', READING.replace('field "Book"', 'reset daily\nfield "Book"'))
    with guest(disk, password) as u:
        for name, code in [('Duplicate', '04'), ('SecondList', '03'), ('WrongView', '03'),
                           ('WrongType', '03'), ('Hidden', '06'), ('TooMany', '13'), ('TooLong', '12')]:
            script(u, 'check ' + name, 'L' + code)
        script(u, 'run Daily')
        script(u, 'input Daily 1 Chapter')
        script(u, 'press Daily 1', '1 Chapter')
        script(u, 'press Daily 2', '4 Pages read 10')
    with guest(disk, password, FRIDAY + DAY) as u:
        script(u, 'run Daily', '4 Pages read 0', '2 Books 0')
    print('VALIDATION PASS | duplicate states, types, field bindings, limits, UTF-8 and daily reset')


def upgrade(kernel, disk, password):
    with patch.object(boot, 'machine', partial(boot.machine, kernel=kernel)):
        with guest(disk, password) as u:
            script(u, 'new Old counter 3')
            value(u, 'press Old 1', 'Count', 3)
    with guest(disk, password) as u:
        value(u, 'run Old', 'Count', 3)
        script(u, preview(u, 'Old', 'Add a list', 'Old-2'), '1 Count 3')
        script(u, 'input Old-2 2 Kept')
        script(u, 'press Old-2 4', '1 Kept')
    with guest(disk, password) as u:
        value(u, 'run Old', 'Count', 3)
        script(u, 'run Old-2', '1 Count 3', '1 Kept')
    print('UPGRADE PASS | prior scalar volume extended and rebooted')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--legacy-kernel', type=Path, help='Previous scalar LumaScript ELF')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='lumascript-forms-') as name:
        root = Path(name)
        secret = secrets.token_hex(18)
        for test in (forms, extensions, generation, diagnostics):
            test(root / (test.__name__ + '.img'), lambda _: secret)
        if args.legacy_kernel:
            upgrade(args.legacy_kernel.resolve(strict=True), root / 'old.img', lambda _: secret)
