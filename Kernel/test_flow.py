"""Cross-app workflows in offline ARM64 guests on throwaway encrypted disks."""
from pathlib import Path
import secrets
import tempfile

import launch
from locales import compile as texts
from test_fly import ask, guest, FRIDAY, DAY
from test_fly_storage import check_disk, replace_project
from test_system import require


def absent(reply, *values):
    for value in values:
        require(value not in reply, f'Unexpected {value!r} in {reply!r}')


def immediate(disk, password):
    with guest(disk, password) as u:
        ask(u, 'fly preview Aurora start remind 30m', 'Preview only', 'Material', 'Plan.md')
        ask(u, 'list', '0 entries')
        ask(u, 'fly agenda', 'No tasks')
        ask(u, 'fly project', 'Nothing saved')
        ask(u, 'fly flow Aurora review', 'existing project')
        for args in ('../etc start', 'Apps/test start', 'Programme start', 'Fly-001 start',
                     'Stand-001 start', 'x start every 1h', 'x start backup', 'Aurora start ; quit',
                     'x review remind 1s', 'x review every 20s', 'x handoff daily 24:00',
                     'x review web web', 'x handoff web', 'x review weekdays', 'x review run 1',
                     'x start | shell', 'a' * 16 + ' start'):
            ask(u, 'fly flow ' + args, 'fly flow PROJECT')
        ask(u, 'list', '0 entries')
        ask(u, 'LumaFLY, set up project Aurora', 'Ready Aurora', 'Plan.md')
        ask(u, 'fly flow Aurora start', 'Ready Aurora')
        ask(u, 'list Aurora', '2 entries', 'Material/', 'Plan.md')
        ask(u, 'note Aurora/Check.md TODO: fly flow Trap start', 'Note saved')
        ask(u, 'write Aurora/Next.MD - [ ] Mail <script> & "x"', 'Note saved')
        ask(u, 'note Aurora/Done.md - [x] Invisible', 'Note saved')
        # Collisions in different namespaces must move all three outputs together.
        ask(u, 'write Aurora/Fly-001.txt TODO: EarlierResult', 'Note saved')
        ask(u, 'write Aurora/Fly-002.html Existing', 'Note saved')
        ask(u, 'folder Fly-003', 'Folder')
        ask(u, 'fly preview Aurora handoff', 'Fly-004.md', 'Fly-004.html')
        absent(ask(u, 'list Aurora'), 'Fly-004')
        ask(u, 'fly flow Aurora handoff remind 30m', 'Fly-004.md', 'Fly-004.html',
            'Backup Fly-004', 'Reminder after 30m')
        note = ask(u, 'read Aurora/Fly-004.md', '# Aurora', '## Open tasks',
                   '- [ ] fly flow Trap start  (Check.md L1)',
                   r'- [ ] Mail &lt;script&gt; \& "x"  (Next.MD L1)')
        absent(note, 'Invisible', 'EarlierResult', '<script>')
        ask(u, 'read Aurora/Fly-001.txt', 'EarlierResult')
        ask(u, 'read Aurora/Fly-002.html', 'Existing')
        ask(u, 'read Fly-004/Fly-004.md', 'fly flow Trap start')
        ask(u, 'read Fly-004/Fly-004.html', '<title>Aurora</title>')
        ask(u, 'fly agenda 1', 'Aurora/Fly-004.md')
        absent(ask(u, 'list'), 'Trap/')
        ask(u, 'fly preview Aurora review ifopen 30m', 'Open tasks 2')
        ask(u, 'fly flow Aurora review web', 'Fly-005.md + Fly-005.html')
        absent(ask(u, 'list'), 'Fly-005/')
        ask(u, 'fly flow Aurora review backup', 'Fly-006.md', 'Backup Fly-006')
        absent(ask(u, 'list Aurora'), 'Fly-006.html')
        ask(u, 'folder Nova', 'Folder')
        ask(u, 'write Nova/Plan.txt TODO: Keep this', 'Note saved')
        ask(u, 'fly flow Nova start', 'Ready Nova', 'Plan.txt')
        ask(u, 'read Nova/Plan.txt', 'Keep this')
        ask(u, 'list Nova', 'Material/', '2 entries')
        ask(u, 'note Nova/Plan.md + [ ] Markdown', 'Note saved')
        ask(u, 'fly flow Nova start', 'Ready Nova', 'Plan.md')
        ask(u, 'fly flow Nova review', 'Fly-001.md')
        legacy = ask(u, 'read Nova/Fly-001.md', 'Markdown  (Plan.md L1)',
                     'Keep this  (Plan.txt L1)', '## Project contents')
        require(legacy.index('Markdown') < legacy.index('Keep this'), 'Scan Markdown first')
        ask(u, 'folder Taken', 'Folder')
        ask(u, 'folder Taken/Plan.md', 'Folder')
        ask(u, 'fly flow Taken start', 'Stopped')
        absent(ask(u, 'list Taken'), 'Material/')
    check_disk(disk, False, 'Aurora', 'Check.md', 'EarlierResult', 'Fly-004')
    local = disk.with_suffix('.html')
    launch.start(launch.options().parse_args(['--export-file', 'Aurora/Fly-004.html',
                                               '--to', str(local)]), disk, password)
    html = local.read_text()
    require('<h1>Aurora</h1>' in html and '<h2>Open tasks</h2>' in html
            and 'Mail &lt;script&gt; &amp; &quot;x&quot;  (Next.MD L1)' in html,
            'Local Web must render text once and retain the citation')
    absent(html, '<script>', 'EarlierResult', 'Invisible', 'Fly-001.txt')
    print('FLOW RESULTS PASS | Markdown, legacy notes, collisions, citations, no command replay')


def automatic(disk, password):
    with guest(disk, password) as u:
        ask(u, 'fly flow Alba start', 'Ready')
        ask(u, 'I start work at 08:30', 'start = 08:30')
        ask(u, 'fly flow Alba handoff remind 30m weekdays', '1 Scheduled', 'Weekdays 08:30')
        ask(u, 'fly flow Alba review web backup remind 30m weekdays 08:30', 'already scheduled')
        ask(u, 'fly open 1', 'No matching result')
        ask(u, 'fly done 1', 'unavailable')
        ask(u, 'fly pause 1', 'Paused')
        ask(u, 'fly run 1', 'unavailable')
        ask(u, 'fly flow Alba review in 30m', '2 Scheduled')
        ask(u, 'note Alba/Next.md TODO: Prepared after scheduling', 'Note saved')
        ask(u, 'fly flow Other start', 'Ready')
    with guest(disk, password, FRIDAY + 3*DAY) as u:
        ask(u, 'fly agenda 1', 'Paused', 'Runs 0')
        ask(u, 'fly agenda 2', 'Completed', 'Runs 1', 'Fly-001.md')
        ask(u, 'read Alba/Fly-001.md', 'Prepared after scheduling')
        absent(ask(u, 'list Alba'), 'Fly-001.html', 'Fly-002')
        ask(u, 'show the project', 'Other')
        ask(u, 'fly open 2', 'Completed')
        ask(u, 'show the project', 'Alba')
        ask(u, 'fly resume 1', 'Scheduled', 'Weekdays 08:30')
        ask(u, 'use project Other', 'Active project')
    with guest(disk, password, FRIDAY + 10*DAY) as u:
        # Seven offline days result in one run and one follow-up.
        ask(u, 'show the project', 'Other')
        ask(u, 'fly agenda 1', 'Runs 1', 'Fly-002.html', 'Backup Fly-002')
        ask(u, 'fly agenda 3', 'Scheduled Alba/Fly-002.md', '30m')
        absent(ask(u, 'list'), 'Fly-003/')
        ask(u, 'read Fly-002/Fly-002.md', 'Prepared after scheduling')
        ask(u, 'lang de')
        ask(u, 'fly oeffne 1', 'Fly-002.html')
        ask(u, 'lang en')
        ask(u, 'fly run 1', 'Runs 2', 'Fly-003')
        ask(u, 'fly run 1', 'Runs 3', 'Fly-004')
        ask(u, 'fly run 1', 'Completed', 'Runs 4', 'Fly-005')
        ask(u, 'fly run 1', 'unavailable')
        ask(u, 'fly cancel 2', 'removed')
    with guest(disk, password, FRIDAY + 21*DAY) as u:
        ask(u, 'fly open 1', 'Completed', 'Fly-005')
        ask(u, 'fly agenda 3', 'Due Alba/Fly-002.md')
        absent(ask(u, 'list'), 'Fly-006/')
        ask(u, 'fly cancel 1', 'removed')
        ask(u, 'read Alba/Fly-005.md', 'Prepared after scheduling')
    print('FLOW SCHEDULE PASS | learned start, weekend, pause, recovery, coalescing, four-run limit')


def limits(disk, password):
    with guest(disk, password) as u:
        ask(u, 'fly flow Scope start', 'Ready')
        ask(u, 'fly flow Scope review remind 1h every 2h', '1 Scheduled')
        for i in range(2, 9):
            ask(u, f'fly in 3h Reminder{i}', f'{i} Scheduled')
        ask(u, 'fly run 1', 'Stopped')
        ask(u, 'fly agenda 1', 'Stopped', 'Runs 0')
        ask(u, 'fly flow Scope review remind 1h', 'All 8')
        absent(ask(u, 'list Scope'), 'Fly-')
        ask(u, 'fly cancel 8', 'removed')
        ask(u, 'fly resume 1', 'Scheduled')
        ask(u, 'fly run 1', 'Runs 1')
        ask(u, 'fly agenda 8', 'Scope/Fly-001.md')
        # Including root, Material, Plan and Fly-001, 27 more nodes would
        # cause an attempted two-document backup to exceed the 32-node cap.
        for i in range(27):
            ask(u, f'note Scope/N{i}.md TODO: item {i}', 'Note saved')
        ask(u, 'fly flow Scope handoff', 'Stopped')
        ask(u, 'read Scope/Fly-002.md', 'Item not found')
        ask(u, 'read Scope/Fly-002.html', 'Item not found')
        ask(u, 'fly flow Scope review web', 'Fly-002.html')
        ask(u, 'read Scope/Fly-002.md', 'item 0', 'item 1')
    print('FLOW LIMIT PASS | full agenda, explicit resume, size checks before writes')


def conditional(disk, password):
    with guest(disk, password) as u:
        ask(u, 'fly flow Tasks start ifopen 30m', 'fly flow PROJECT')
        ask(u, 'fly flow Tasks start', 'Ready')
        ask(u, 'note Tasks/Done.md - [x] Already done', 'Note saved')
        ask(u, 'fly flow Tasks review web ifopen 61s daily 11:00',
            '1 Scheduled', '61s')
        absent(ask(u, 'fly run 1', 'Open tasks 0', 'Fly-001.html'), 'Reminder after')
        absent(ask(u, 'fly agenda'), 'Tasks/Fly-001.md')
        ask(u, 'note Tasks/TODO.md 1. [ ] ![image](https://local) `code`', 'Note saved')
        ask(u, 'fly preview Tasks review web ifopen 61s', 'Open tasks 1', 'Reminder after 61s')
        absent(ask(u, 'list Tasks'), 'Fly-002')
        ask(u, 'fly learn off')
    with guest(disk, password, FRIDAY + DAY) as u:
        ask(u, 'fly agenda 1', 'Runs 2', 'Open tasks 1', 'Reminder after 61s')
        ask(u, 'fly agenda 2', 'Tasks/Fly-002.md')
        ask(u, 'read Tasks/Fly-002.md', r'- [ ] \!\[image\](https\://local) \`code\`  (TODO.md L1)')
        ask(u, 'fly learn off')
        ask(u, 'fly open 1', 'Open tasks 1')
        ask(u, 'fly cancel 1', 'removed')
        ask(u, 'fly open 1', 'task number')
    print('FLOW CONDITIONAL PASS | completed work ignored, new work found on reboot, exact delay')


def stale(disk, password):
    # Use the same boot clock as test_fly_storage.replace_project so the
    # scheduled handoff is not due until after the replacement.
    stamp = 1800000000
    with guest(disk, password, stamp) as u:
        ask(u, 'create a project Orbit', 'Project created')
        ask(u, 'fly flow Orbit handoff every 1h', '1 Scheduled')
    replace_project(disk, password, 'Second')
    with guest(disk, password, stamp + 2*DAY) as u:
        ask(u, 'fly agenda 1', 'Stopped', 'Runs 0')
        ask(u, 'fly resume 1', 'Stopped')
        ask(u, 'list Orbit', '1 entry', 'Plan.md')
        ask(u, 'list', '1 entry', 'Orbit/')
        ask(u, 'read Orbit/Plan.md', 'Second')
    print('FLOW BINDING PASS | reboot rejects recycled name and node ID')


def languages(disk, password):
    tables = texts.translations(texts.ROOT, 'fly')
    with guest(disk, password) as u:
        for i, (code, values) in enumerate(tables.items(), 1):
            t = {k: v.decode() for k, v in values.items()}
            ask(u, 'lang ' + code)
            project = 'P' + str(i)
            ask(u, 'LumaFLY, ' + t['VERB_SETUP_PROJECT'] + ' ' + project, t['FLOW_READY'])
            ask(u, 'fly ' + t['VERB_PREVIEW'] + ' ' + project + ' ' + t['VERB_REVIEW'],
                t['FLOW_PREVIEW'])
            ask(u, 'LumaFLY, ' + t['VERB_PROJECT_REVIEW'] + ' ' + project, 'Fly-001.md')
            ask(u, 'LumaFLY, ' + t['VERB_PROJECT_HANDOFF'] + ' ' + project, f'Fly-{i+1:03}.html')
        ask(u, 'lang en')
    print('FLOW LOCALE PASS | six languages and direct requests')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumafly-') as name:
        for test in (immediate, automatic, conditional, limits, stale, languages):
            secret = secrets.token_hex(18)
            test(Path(name) / (test.__name__ + '.img'), lambda _: secret)
