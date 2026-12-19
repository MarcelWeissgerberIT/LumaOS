"""Optionaler Modelltest nach Codex-Installation und Anmeldung im LumaFS.

Ohne --online wird keine VM gestartet. Mit --online stellt die originale
Codex CLI im Gast eine kurze Rechenfrage. Der Test zeigt keine Antwort an.
"""
import argparse
import contextlib
import getpass
import os
import secrets
import sys
import warnings

import codex


def _request(opts):
    left = 100 + secrets.randbelow(900)
    right = 100 + secrets.randbelow(900)
    expected = str(left + right)
    prompt = (f'Add {left} and {right} mentally. Do not use any tools, files or commands. '
              'Reply only with the sum in decimal digits, without punctuation or explanation.')
    results = []

    def check(answer):
        results.append(isinstance(answer, str) and len(answer) <= 16
                       and answer.strip(' \t\r\n') == expected)

    terminal = sys.stdout

    def unlock(new):
        if new:
            raise ValueError('Ein bestehendes LumaFS mit Anmeldung ist erforderlich.')
        return getpass.getpass('LumaFS-Passphrase  ', stream=terminal)

    # Ausschließlich das Prüfergebnis verlässt den Dialog. Auch Diagnoseausgaben
    # und Ausnahmen können Fragmente der Antwort enthalten.
    with warnings.catch_warnings(), open(os.devnull, 'w') as silent, \
            contextlib.redirect_stdout(silent), contextlib.redirect_stderr(silent):
        warnings.simplefilter('error', getpass.GetPassWarning)
        status = codex.start(opts, password=unlock, question=lambda _: prompt, display=check)
    return status == 0 and results == [True]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('--online', action='store_true',
                        help='Eine echte Modellanfrage über das angemeldete Konto erlauben')
    if not parser.parse_args(argv).online:
        print('SKIP · Offline. Erst --online erlaubt den Modelltest.')
        return 0
    if not sys.stdin.isatty() or not sys.stdout.isatty():
        print('Für den Modelltest ist ein interaktives Terminal erforderlich.', file=sys.stderr)
        return 2
    print('Eine zufällige Rechenfrage geht an OpenAI. Die Anfrage kann Kontingent '
          'verbrauchen oder Kosten verursachen. Es werden keine Projektdateien freigegeben.',
          flush=True)
    try:
        opts = codex.options().parse_args(['ask', '--online'])
        ok = _request(opts)
    except KeyboardInterrupt:
        print('Modelltest abgebrochen.', file=sys.stderr)
        return 130
    except Exception:
        print('Modelltest fehlgeschlagen. Installation, Anmeldung und Verbindung prüfen.',
              file=sys.stderr)
        return 1
    if not ok:
        print('Modelltest fehlgeschlagen. Keine eindeutige korrekte Antwort.', file=sys.stderr)
        return 1
    print('LIVE PASS · Der Gast hat die Rechenaufgabe korrekt beantwortet.')
    return 0


if __name__ == '__main__':
    sys.exit(main())
