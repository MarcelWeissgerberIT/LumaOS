"""Language switching in a running Luma session with an isolated, temporary volume."""
from pathlib import Path
import secrets
import tempfile

import boot
import launch
from test_agent_dialog import ask
from test_agent_plan import watch
from test_system import require


def dialog(uart):
    ask(uart, 'lang fr', 'Type lang en or lang de')
    ask(uart, 'What is a kernel?', 'The kernel manages memory, processes and devices.')
    ask(uart, 'Create a project Aurora', 'Project created', 'Project is active.')
    ask(uart, 'Please use project Aurora', 'Active project', '1 entry', 'Plan.txt')
    ask(uart, 'What does it say about questions?', '1 result', 'Plan.txt L7', 'Open questions')
    ask(uart, 'read result 1', 'Open questions')
    ask(uart, 'take note Guide.txt Kernel memory', 'Note saved', 'Aurora/Guide.txt')
    ask(uart, 'create a note Safe.md lang de', 'Aurora/Safe.md')
    ask(uart, 'note Other.txt Kernel OUTSIDE', 'Note saved')
    answer = ask(uart, 'Search in project Aurora for kernel', '1 result', 'Guide.txt L1')
    require(b'OUTSIDE' not in answer, 'Project search leaked a file outside the active project')
    ask(uart, 'And about memory?', 'Guide.txt L1', 'Kernel memory')
    ask(uart, 'read file Safe.md', 'lang de')
    ask(uart, 'Which project is active?', 'Active project', 'Aurora')
    ask(uart, 'lang de', 'Deutsch ist jetzt aktiv.')
    ask(uart, 'zeige das Projekt', 'Aktives Projekt', 'Aurora')
    ask(uart, 'lies Treffer 1', 'Kernel memory')
    ask(uart, 'Was ist ein Kernel?', 'Der Kernel verwaltet Speicher, Prozesse und Geraete.')
    ask(uart, 'lang en', 'Language set to English.')
    ask(uart, 'search again', 'Guide.txt L1')
    ask(uart, 'forget project', 'Project context cleared')
    ask(uart, 'read result 1', 'Choose a project')
    ask(uart, 'What about questions in project Aurora?', 'Plan.txt L7')


def queued(uart):
    # The same job must keep the original model and plan language all the
    # way through verification, while the console reflects the new locale.
    ask(uart, 'goal Beta What is a kernel?', 'Goal active')
    ask(uart, 'lang de', 'Deutsch ist jetzt aktiv.')
    watch(uart, [1, 2, 4, 5, 7, 9])
    ask(uart, 'aufgaben', 'Ziel erreicht', 'Stand-001')
    ask(uart, 'lies Beta/Modell.txt', 'The kernel manages memory')
    ask(uart, 'lies Beta/Schritte.txt', 'Goal', 'Collect material', 'Review the answer')
    ask(uart, 'lies Stand-001/Schritte.txt', 'Write down open questions')
    ask(uart, 'entwurf Reply.txt Was ist ein Kernel?', 'Entwurf geplant')
    ask(uart, 'lang en', 'Language set to English.')
    uart.until(b'JOB DRAFT saved', 20)
    ask(uart, 'tasks', 'Completed')
    ask(uart, 'read Reply.txt', 'Der Kernel verwaltet Speicher, Prozesse und Geraete.')


def main():
    with tempfile.TemporaryDirectory(prefix='luma-languages-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        with launch.volume(tmp / 'agent.img', lambda _: secret) as (disk, key, _, publish):
            args = boot.machine(tmp=tmp) + ['-display', 'none'] + launch.drive(disk)
            require('-netdev' not in args and '-nic' in args, 'Unexpected network device')
            with launch.running(args, tmp, key) as uart:
                uart.until(b'READY h help')
                publish()
                uart.send(b'o')
                uart.until(b'Luma > ')
                dialog(uart)
                queued(uart)
                uart.send(b'exit\ri')
                uart.until(b'FREE FRAMES=0x7dfc', 10)
    print('AGENT LANGUAGES PASS | English boot, German, project, follow-ups, jobs, frames')


if __name__ == '__main__':
    main()
