"""Offline semantic retrieval on the ARM64 kernel and a disposable LumaFS volume."""
import argparse
from functools import partial
from pathlib import Path
import re
import secrets
from statistics import median
import tempfile
from time import perf_counter_ns
from unittest.mock import patch

import boot

from test_fly import PROMPT, ask, guest
from test_system import require
from test_vault import digest


# Two cross-language prompts for each short document. None share literal
# tokens with their expected entry. This is a regression set for the model.

PROBES = (
    ('grocery', 'Buy bread and milk', 'Einkaufsliste', 'Lebensmittel kaufen'),
    ('trip', 'Flight to Berlin', 'Flugreise', 'Wo ist der Flughafen'),
    ('buildlog', 'Check crash logs', 'Welche Fehler', 'Absturz beheben'),
    ('agenda', 'Meeting in Oslo', 'Besprechung', 'Teamtreffen'),
    ('shelf', 'Read more books', 'Leseliste', 'Bibliothek'),
    ('meteo', 'Expect rain', 'Wetter', 'Vorhersage heute'),
    ('s7', 'WLAN verbinden', 'wireless connection', 'router'),
    ('s8', 'Dateien sichern', 'backup', 'recovery'),
    ('s9', 'Rechnung bezahlen', 'payment', 'invoice receipt'),
    ('s10', 'Laufen gehen', 'gym', 'exercise'),
    ('s11', 'Pflanzen giessen', 'garden', 'flowers'),
    ('s12', 'Paket abholen', 'delivery', 'parcel tracking'),
)


def ranked(uart, terms, fly=False):
    verb, empty = ('fly recall ', 'No matching memory.') if fly else ('db search ', 'No matching keys.')
    # Scanning a multi-million row reference volume can take much longer
    # than an ordinary console operation.
    command = (verb + terms).encode('ascii')
    uart.send(command + b'\r')
    uart.until(command + b'\r\n', 15)
    reply = uart.until(PROMPT, 240).decode('utf-8').removesuffix(PROMPT.decode()).splitlines()
    if reply == [empty]:
        return []
    require(1 <= len(reply) <= 3, f'Invalid result count {reply!r}')
    rows = []
    limit = 100
    for line in reply:
        row = re.fullmatch(r'(\d+)% (\S+) = (.+)', line)
        require(row and 22 <= int(row[1]) <= limit, f'Invalid ranking for {terms!r} in {reply!r}')
        limit = int(row[1])
        rows.append((row[2], row[3], limit))
    require(len(rows) == len(set(k for k, _, _ in rows)), f'Duplicate key in {reply!r}')
    return rows


def compare(uart, terms, expected=None, repeats=3, *, first_ms=None):
    """Time one query and optional warm repeats, returning all ranked rows."""
    samples = []
    first = None
    for _ in range(repeats + 1):
        start = perf_counter_ns()
        rows = ranked(uart, terms)
        samples.append((perf_counter_ns() - start) / 1e6)
        if first is None:
            first = rows
            if expected is not None:
                require(rows and rows[0][0] == expected, f'{terms!r}: wrong first hit {rows!r}')
        else:
            require(rows == first, f'Unstable ranking for {terms!r}')
    warm = f', median of {repeats} repeats {median(samples[1:]):.3f} ms' if repeats else ''
    if first_ms is not None:
        first_ms.append(samples[0])
    print(f'LUMADB SEARCH BENCH | {terms!r} first {samples[0]:.3f} ms{warm}')
    return first


def top(uart, terms, key, value, fly=False):
    rows = ranked(uart, terms, fly)
    require(rows and rows[0][:2] == (key, value), f'{terms!r} expected {key!r}, got {rows!r}')
    return rows


def check_probes(uart):
    def tokens(text):
        return set(re.findall('[a-z0-9]+', text.lower()))

    for key, value, *prompts in PROBES:
        for query in prompts:
            require(tokens(key + ' ' + value).isdisjoint(tokens(query)), 'Accidental literal match')
            top(uart, query, key, value)


def check_search(disk, password):
    with guest(disk, password) as u:
        require(not ranked(u, 'Getraenk'), 'Nonempty result before first write')
        # Force sequence reuse on compaction. Query before deletion so even
        # the very first slot contains a cached embedding from another topic.
        ask(u, 'db put first Xylomax', 'Saved')
        top(u, 'xylomax', 'first', 'Xylomax')
        for k, v, *_ in PROBES:
            ask(u, f'db put {k} {v}', 'Saved')
        check_probes(u)
        print(f'LUMADB SEARCH PASS | {2*len(PROBES)} cross-language top-1 probes on {len(PROBES)} target keys')
        ask(u, 'db delete first', 'Deleted')
        require(not ranked(u, 'xylomax'), 'Deleted key is still searchable')
        ask(u, 'db compact')
        check_probes(u)
        require(not ranked(u, 'xylomax'), 'Reused sequence retained a stale embedding')
        for ignored in ('THE and my', 'ist das meine', '???', 'grokzel1901'):
            require(not ranked(u, ignored), f'Spurious hit for {ignored!r}')
        # One lexical match on a document with 25 distinct unseen words
        # gives 20% cosine. It should fall below the 22% cutoff.
        ask(u, 'db put noisy ' + ' '.join(f'n{i}' for i in range(24)), 'Saved')
        require(not ranked(u, 'n6'), 'Below-threshold result returned')
        # FNV-1a fingerprints share small bucket 7314, but differ in
        # their upper bits. Each lookup must still match only one row.
        ask(u, 'db put alpha9 token488', 'Saved')
        ask(u, 'db put beta9 token794', 'Saved')
        for q, key in [('token794', 'beta9'), ('token488', 'alpha9')]:
            require(ranked(u, q) == [(key, q, 70)], 'A lexical collision changed ranking')
        ask(u, 'db put unique Delta239', 'Saved')
        top(u, 'DELTA239', 'unique', 'Delta239')
        ask(u, 'db begin')
        ask(u, 'db put unique Omicron755')
        require(not ranked(u, 'omicron755'), 'Search disclosed a pending transaction')
        top(u, 'Delta239', 'unique', 'Delta239')
        ask(u, 'db commit')
        require(not ranked(u, 'Delta239'), 'Superseded value is still searchable')
        top(u, 'OMIcron755', 'unique', 'Omicron755')
        # Exercise the exact early exit on a long list, then invalidate
        # cached answers on update and deletion.
        for i in range(20):
            ask(u, f'db put hit{i} Solara998', 'Saved')
        rows = ranked(u, 'solara998')
        require([k for k, _, _ in rows] == ['hit19', 'hit18', 'hit17'], f'Bad tie handling {rows!r}')
        require(ranked(u, 'solara998') == rows, 'Cache changed the ordering')
        ask(u, 'db put hit19 Other123', 'Saved')
        require([k for k, _, _ in ranked(u, 'solara998')] == ['hit18', 'hit17', 'hit16'],
                'Stale cached result after update')
        ask(u, 'db delete hit18', 'Deleted')
        rows = ranked(u, 'solara998')
        require([k for k, _, _ in rows] == ['hit17', 'hit16', 'hit15'],
                'Stale cached result after deletion')
        # An older short row must outrank a prefix of newer long rows.
        # The bound cannot decide here and has to fall back to full scoring.
        ask(u, 'db put precise Cosmo771 Theta447', 'Saved')
        for i in range(16):
            ask(u, f'db put broad{i} Cosmo771 Theta447 Filler778', 'Saved')
        result = top(u, 'Cosmo771 Theta447', 'precise', 'Cosmo771 Theta447')
        require([v for _, _, v in result] == [81, 70, 70], f'Bad cosine bound {result!r}')
        # A query sharing only its first word with a cached one must miss.
        top(u, 'Cosmo771 Filler778', 'broad15', 'Cosmo771 Theta447 Filler778')
        ask(u, 'db put literal fly forget all', 'Saved')
        ask(u, 'fly remember drink coffee', 'Remembered')
        ask(u, 'fly remember editor Vim', 'Remembered')
        top(u, 'literal', 'literal', 'fly forget all')
        top(u, 'Getraenk', 'drink', 'coffee', fly=True)
        top(u, 'Texteditor', 'editor', 'Vim', fly=True)
        require(not ranked(u, 'Flugreise', fly=True), 'LumaFLY searched unrelated database entries')
        require(not ranked(u, 'Getraenk'), 'Search leaked a private LumaFLY preference')
        ask(u, 'fly forget drink', 'removed')
        require(not ranked(u, 'Getraenk', fly=True), 'LumaFLY retained forgotten data')
    before = digest(disk)
    with guest(disk, password) as u:
        check_probes(u)
        require(ranked(u, 'solara998') == rows, 'Search changed after restart')
        require(not ranked(u, 'Getraenk', fly=True), 'Forgotten data returned on reboot')
        top(u, 'Texteditor', 'editor', 'Vim', fly=True)
    require(digest(disk) == before, 'A read-only search modified the volume')
    print('LUMADB VECTOR PASS | threshold, cache, top 3, transactions, compaction, restart, LumaFLY isolation')


def bench(disk, password, count, reference):
    # Populate once. Both kernels then boot from the same volume.
    with guest(disk, password) as u:
        for start in range(0, count, 16):
            ask(u, 'db begin', 'Transaction open.')
            for i in range(start, min(start + 16, count)):
                value = 'Buy milk' if i == 0 else 'Pay invoice'
                ask(u, f'db put item{i} {value}', 'Staged.')
            ask(u, 'db commit', 'Done.')

    before = digest(disk)
    def run(u):
        # Replay has already built the index. The result cache starts empty.
        # Alternate a popular topic, selective literal and mixed queries.
        output = [compare(u, 'Einkaufsliste', 'item0', 15)]
        output.append(compare(u, f'item{count-1}', f'item{count-1}', 5))
        if count > 1:
            output.append(compare(u, 'Rechnung', f'item{count-1}', 5))
        for q in ['milk pay', 'Einkaufsliste item0', 'item0', 'invoice invoice',
                  'Buy milk', 'item0 Rechnung payment', 'item1', '123456789xyz']:
            output.append(ranked(u, q))
        return output

    print(f'LUMADB INDEX | {count} keys, console round trips')
    with guest(disk, password) as u:
        actual = run(u)
    if reference:
        print(f'LUMADB REFERENCE | {count} keys, console round trips')
        with patch.object(boot, 'machine', partial(boot.machine, kernel=reference)):
            with guest(disk, password) as u:
                expected = run(u)
        require(actual == expected, f'Ranking diverged: {actual!r} vs {expected!r}')
        print('LUMADB COMPARISON PASS | identical scores, values and tie order')
    require(digest(disk) == before, 'Benchmark changed its fixture')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--bench', type=int, nargs='?', const=128, metavar='KEYS')
    parser.add_argument('--reference', type=Path, help='Also benchmark a reference kernel ELF')
    options = parser.parse_args()
    if options.reference and options.bench is None:
        parser.error('--reference requires --bench')
    if options.bench is not None and not 1 <= options.bench <= 2032:
        parser.error('Choose a benchmark size from 1 to 2032')
    secret = secrets.token_hex(18)

    def password(_):
        return secret

    with tempfile.TemporaryDirectory(prefix='lumadb-search-') as name:
        check_search(Path(name) / 'search.img', password)
        if options.bench:
            bench(Path(name) / 'bench.img', password, options.bench,
                  options.reference.resolve(strict=True) if options.reference else None)


if __name__ == '__main__':
    main()
