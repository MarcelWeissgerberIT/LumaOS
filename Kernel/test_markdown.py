"""Markdown-first documents on temporary, encrypted ARM64 volumes."""
import argparse
from functools import partial
from pathlib import Path
import secrets
import tempfile
from unittest.mock import patch

import boot
from test_fly import guest, ask
from test_system import require


def documents(disk, password):
    with guest(disk, password) as u:
        ask(u, 'create a project Aurora', 'Aurora/Plan.md')
        ask(u, 'read Aurora/Plan.md', '# Project Aurora', '## Goal',
            '## Next steps', '## Open questions')
        ask(u, 'take note Ideas - [ ] Test  the preview', 'Aurora/Ideas.md')
        ask(u, 'take note IDEAS.txt Collision', 'name is taken')
        ask(u, 'take note Ideas.MD Collision', 'name is taken')
        ask(u, 'read Aurora/Ideas.md', '- [ ] Test  the preview')
        ask(u, 'take note .md Empty', 'Use .md')
        ask(u, 'note Aurora/ Empty', 'missing')
        ask(u, 'note 1234567890123 TooLong', '12 characters')
        ask(u, 'note 123456789012.TxT Exact', '123456789012.md')
        ask(u, 'note Mixed.MD # Hello', 'Mixed.MD')
        ask(u, 'folder V.1', 'Folder created')
        ask(u, 'note V.1/Scope # Heading', 'V.1/Scope.md')
        ask(u, 'write Old.txt Original', 'Old.txt')
        ask(u, 'note Old.TXT # New', 'Old.md')
        ask(u, 'draft Outline What is a kernel?', 'Draft scheduled')
        u.until(b'JOB DRAFT saved', 20)
        ask(u, 'read Outline.md', 'The kernel manages')
        ask(u, 'lang de')
        ask(u, 'notiz Idee # Morgen', 'Idee.md')
        ask(u, 'notiere Team - [ ] Eine Aufgabe', 'Aurora/Team.md')
        ask(u, 'lang en')
    with guest(disk, password) as u:
        ask(u, 'read Old.txt', 'Original')
        ask(u, 'read Old.md', '# New')
        ask(u, 'read V.1/Scope.md', '# Heading')
        ask(u, 'read Aurora/Team.md', '- [ ] Eine Aufgabe')
        ask(u, 'read Aurora/Ideas.txt', 'Item not found')
        ask(u, 'read 123456789012.md', 'Exact')
    print('MARKDOWN PASS | names, collisions, paths, plan, note, draft, reboot')


def upgrade(kernel, disk, password):
    # Keep both the old note and the stored receipt of a real previous run.
    with patch.object(boot, 'machine', partial(boot.machine, kernel=kernel)):
        with guest(disk, password) as u:
            ask(u, 'create a project Aurora', 'Aurora/Plan.txt')
            ask(u, 'note Aurora/Team.txt TODO: Present the demo', 'Note saved')
            ask(u, 'fly flow Aurora handoff daily 14:00', '1 Scheduled')
            ask(u, 'fly run 1', 'Fly-001', 'Runs 1')
            ask(u, 'fly open 1', 'Fly-001.txt', 'Fly-001.html')
    with guest(disk, password) as u:
        ask(u, 'fly open 1', 'Fly-001.txt', 'Fly-001.html')
        ask(u, 'fly flow Aurora start', 'Ready Aurora', 'Plan.txt')
        require('Plan.md' not in ask(u, 'list Aurora'), 'A duplicate plan was created')
        ask(u, 'fly run 1', 'Runs 2', 'Fly-002.md')
        ask(u, 'read Aurora/Fly-002.md', '# Aurora', '- [ ] Present the demo')
        ask(u, 'read Aurora/Fly-001.txt', 'Present the demo')
    with guest(disk, password) as u:
        ask(u, 'fly open 1', 'Fly-002.md', 'Fly-002.html')
        ask(u, 'read Aurora/Plan.txt', 'Open questions')
    print('MARKDOWN MIGRATION PASS | old plan and report, new scheduled report, reboot')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--legacy-kernel', type=Path, help='previous ELF with .txt workflows')
    options = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='luma-markdown-') as name:
        root = Path(name)
        key = secrets.token_hex(16)
        documents(root / 'docs.img', lambda _: key)
        if options.legacy_kernel:
            upgrade(options.legacy_kernel.resolve(strict=True), root / 'upgrade.img', lambda _: key)
