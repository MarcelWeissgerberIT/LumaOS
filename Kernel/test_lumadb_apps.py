"""Verify private LumaScript state on disposable, offline ARM64 guests."""
from pathlib import Path
import secrets
import tempfile

import boot
import desktop
from guest import Guest
import launch
from test_fly import DAY, FRIDAY, ask, guest
from test_fly_storage import check_disk, machine
from test_lumadb import RECORDS, appended, image_prefix, lines
from test_lumascript import install
from test_script_forms import preview, script
from test_script_state import files
from test_system import require
from test_vault import digest, toggle


BOARD = (Path(__file__).parent / 'scripts/database/Board.md').read_text(encoding='utf-8')


def isolation(disk, password):
    # Same exact source, title and state names. Only the file identity differs.
    for name in ('Read', 'Twin', 'Mode'):
        install(disk, password, name, BOARD)
    with guest(disk, password) as u:
        script(u, 'run Read', '[LumaDB]', '1 Owner', '3 Tasks 0', '4 Done 0')
        before = image_prefix(disk)
        script(u, 'press Read 1', 'L14')
        script(u, 'input Read 3 5', 'L14')
        require(before == image_prefix(disk), 'Rejected input changed persistent state')
        script(u, 'input Read 1 First owner', '1 Owner First owner')
        before = appended(disk, before, 1)
        script(u, 'input Read 2 Private review', '2 Task Private review')
        before = appended(disk, before, 2)
        script(u, 'press Read 1', '1 Private review', '3 Tasks 1')
        appended(disk, before, 3)
        script(u, 'press Read 2', '4 Done 1', '1 Owner First owner')
        lines(u, 'list', 'No matching keys.')
        lines(u, 'get owner', 'Key not found.')
        lines(u, 'history owner', 'Key not found.')
        ask(u, 'db put owner PublicName', 'Saved #')
        lines(u, 'begin', 'Transaction open.')
        ask(u, 'db put owner Temporary', 'Staged.')
        for name in ('Twin', 'Mode'):
            text = script(u, 'run ' + name, '3 Tasks 0', '4 Done 0')
            require('First owner' not in text and 'PublicName' not in text, 'State crossed scopes')
            script(u, 'input ' + name + ' 1 Private' + name, '1 Owner Private' + name)
        lines(u, 'rollback', 'Done.')
        lines(u, 'list', 'owner')
        lines(u, 'get owner', 'owner = PublicName')
    check_disk(disk, False, 'First owner', 'Private review', 'PrivateTwin', 'PrivateMode')
    before = digest(disk)
    with guest(disk, password) as u:
        script(u, 'run Read', '1 Owner First owner', '3 Tasks 1', '4 Done 1')
        script(u, 'rows Read', '1 Private review')
        script(u, 'run Twin', '1 Owner PrivateTwin')
        script(u, 'run Mode', '1 Owner PrivateMode')
        lines(u, 'get owner', 'owner = PublicName')
    require(before == digest(disk), 'Restoring app state wrote to disk')

    # Real desktop rename, delete and Markdown edit. Reimport a byte-identical
    # Twin in the free slot to check lifetime binding after a cold start.
    files(disk, password)
    install(disk, password, 'Twin', BOARD)
    with guest(disk, password) as u:
        for name in ('Twin', 'Mode'):
            text = script(u, 'run ' + name, '3 Tasks 0', '4 Done 0')
            require('Private' not in text, 'An edited or recreated file inherited prior state')
        script(u, 'run Renamed', '1 Owner First owner', '1 Private review')
        script(u, 'remove Renamed 1', '3 Tasks 0', '4 Done 1')
        lines(u, 'list', 'owner')
    print('DB APP IDENTITY PASS | private log, public isolation, rename, reuse and source change')


def templates(disk, password):
    with guest(disk, password) as u:
        ask(u, 'fly script', 'form [db]', 'list [db]')
        script(u, 'new Cart list db', '[LumaDB]', '1 New item', '2 List 0')
        script(u, 'input Cart 1 Coffee')
        script(u, 'press Cart 1', '1 Coffee')
        script(u, 'new Draft form db', '[LumaDB]', '1 Name', '2 Note')
        script(u, 'input Draft 1 Original')
        script(u, preview(u, 'Draft', 'Add a list', 'Draft-2'), '[LumaDB]', '1 Name Original')
        ask(u, 'read Draft-2.md', 'database local')
    with guest(disk, password) as u:
        script(u, 'run Draft-2', '1 Name Original', '4 List 0')
        script(u, 'input Draft-2 1 Fork')
        script(u, 'input Draft-2 3 Private row')
        script(u, 'press Draft-2 1', '1 Private row', '1 Name Fork')
        script(u, 'run Draft', '1 Name Original')
        lines(u, 'compact', 'Compacted.')
    with guest(disk, password) as u:
        script(u, 'run Cart', '1 Coffee')
        script(u, 'run Draft-2', '1 Name Fork', '1 Private row')
        text = script(u, 'reset Draft-2', '4 List 0')
        require('Original' not in text and 'Fork' not in text, 'Reset hid the initializers')
        lines(u, 'compact', 'Compacted.')
    with guest(disk, password) as u:
        text = script(u, 'run Draft-2', '4 List 0')
        require('Original' not in text and 'Fork' not in text, 'Reset revived a seed or update')
        script(u, 'run Draft', '1 Name Original')
        lines(u, 'list', 'No matching keys.')
    print('DB APP FORK PASS | templates, extension seed, independent copies, compaction and reset')


def validation(disk, password):
    declaration = 'database local'
    for name, substitute in [('Twice', declaration + '\n' + declaration),
                             ('Missing', 'database'), ('Scope', 'database shared'),
                             ('Foreign', declaration + ' Read')]:
        install(disk, password, name, BOARD.replace(declaration, substitute))
    late = BOARD.replace(declaration, '').replace('state tasks:', declaration + '\nstate tasks:')
    install(disk, password, 'Late', late)
    install(disk, password, 'Today', BOARD.replace(declaration, declaration + '\nreset daily'))
    with guest(disk, password) as u:
        for name in ('Twice', 'Late'):
            script(u, 'check ' + name, 'L11')
        for name in ('Missing', 'Scope', 'Foreign'):
            script(u, 'check ' + name, 'L02')
        script(u, 'run Today', '[LumaDB]')
        script(u, 'press Today 2', '4 Done 1')
    with guest(disk, password, stamp=0) as u:
        script(u, 'run Today', '4 Done 1')
        script(u, 'press Today 2', '4 Done 2')
    with guest(disk, password, stamp=FRIDAY + DAY) as u:
        script(u, 'run Today', '4 Done 0')
        for code in ('de', 'fr', 'it', 'fi', 'zh', 'en'):
            ask(u, 'lang ' + code)
            ask(u, 'fly script', 'form [db]', 'list [db]')
            for kind in ('form', 'list'):
                name = kind + '-' + code
                script(u, f'new {name} {kind} db', '[LumaDB]')
                script(u, f'input {name} 1 Sample-{code}', 'Sample-' + code)
                script(u, f'run {name}', '[LumaDB]', 'Sample-' + code)
    print('DB APP VALIDATION PASS | declarations, missing clock, daily reset and six locales')


def graphics(disk, password):
    install(disk, password, 'Desk', BOARD)
    tmp = disk.parent
    with launch.volume(disk, password) as (actual, key, _, publish):
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        args = machine(tmp, actual) + boot.blob(0xc300c008, control) + launch.graphics(tmp)
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            publish()
            vm.type('fly script open Desk')
            desktop.expect_event(vm, lambda: vm.key('ret'), 'WM OPEN id=0x7')
            vm.type('Project owner')
            vm.key('down')
            vm.type('Private draft')
            desktop.expect_event(vm, lambda: vm.key('s', 'ctrl'),
                                 'WM SCRIPT ACTION id=0x7 op=0x51 failed=0x0')
            for marker in ('APP STOP', 'WM DENIED', 'Project owner', 'Private draft'):
                require(marker not in vm.log(), 'Renderer failed or private contents were logged')
    with guest(disk, password) as u:
        script(u, 'run Desk', '[LumaDB]', '1 Owner Project owner', '2 Task Private draft')
        script(u, 'press Desk 1', '1 Private draft')
        lines(u, 'list', 'No matching keys.')
    print('DB APP DESKTOP PASS | keyboard, native window, two-field save and terminal reload')


def refusal(disk, password):
    with guest(disk, password) as u:
        script(u, 'new Water reminder 5', 'Water.md')
        script(u, 'new Plain form')
        script(u, 'input Plain 1 Unaffected')
        script(u, 'new Saved form db')
        script(u, 'input Saved 1 Retained')
    before = digest(disk)
    toggle(disk, RECORDS + 91)
    try:
        with guest(disk, password) as u:
            ask(u, 'db stats', 'LumaDB log damaged.')
            script(u, 'check Saved', 'Valid')
            script(u, 'run Saved', 'LumaDB log damaged.')
            script(u, 'reset Saved', 'LumaDB log damaged.')
            script(u, 'new Refused form db', 'LumaDB log damaged.')
            script(u, 'check Refused', 'Item not found')
            script(u, 'run Plain', '1 Name Unaffected')
            script(u, 'run Water', 'Preview')
            script(u, 'start Water', 'memory is unavailable')
            ask(u, 'fly memory', 'memory is unavailable')
    finally:
        toggle(disk, RECORDS + 91)
    require(before == digest(disk), 'Access after a damaged record changed the volume')
    with guest(disk, password) as u:
        script(u, 'run Saved', '1 Name Retained')
        toggle(disk, launch.HEADER + 24)
        try:
            text = script(u, 'input Saved 1 Discard', 'STORAGE DENIED', 'LumaDB storage error.')
            require('1 Name Discard' not in text, 'UI published an unsaved app state')
        finally:
            toggle(disk, launch.HEADER + 24)
    require(before == digest(disk), 'A changed volume accepted a private app write')
    with guest(disk, password) as u:
        script(u, 'run Saved', '1 Name Retained')
    print('DB APP REFUSAL PASS | no stale fallback, changed device refused, legacy app unchanged')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumadb-apps-') as name:
        root = Path(name)
        secret = secrets.token_hex(18)
        for test in (isolation, templates, validation, graphics, refusal):
            test(root / (test.__name__ + '.img'), lambda _: secret)
