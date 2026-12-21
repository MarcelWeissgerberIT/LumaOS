"""Reproduce the bilingual LumaOS app classifier and check its embedded weights.

The host runs this Python trainer only on request. Normal kernel builds read
the checked-in weight table directly.
"""
from pathlib import Path
import sys


# Class order is shared with the EL0 program: background, Notes, System, Help, Files.
TRAIN_DE = (
    (
        'wie geht es dir', 'ich moechte musik hoeren', 'oeffne bitte einen browser',
        'zeig mir das wetter', 'was gibt es neues', 'welche farbe hat der himmel',
        'kannst du ein bild malen', 'heute ist mittwoch', 'bitte ansehen',
        'schliesse das fenster', 'wie spaet ist es', 'wie viel zeit habe ich',
        'wieviel kostet der zug', 'schalte das licht ein', 'suche im netz',
        'wo ist meine tasse', 'mein name ist lea', 'zeige mir den kalender',
        'zeige mir die uhr', 'was kann man kochen', 'danke fuer alles',
        'oeffne die kamera', 'guten tag', 'was machen wir heute',
        'ich will spielen', 'wer kommt zum essen', 'rechnen wir etwas aus',
        'bitte den fernseher starten', 'kaffee und tee', 'woran denkst du gerade',
        'ich habe eine frage', 'jetzt loslegen',
        'spiel ein video', 'mache ein foto', 'aktuelle nachrichten', 'wann ist mittag',
    ),
    (
        'notiz', 'neue notiz anlegen', 'meine notizen anzeigen',
        'oeffne notizen', 'schreib das auf', 'aufschreiben',
        'schreibe es bitte auf', 'eine liste schreiben', 'merk dir das',
        'meine merkliste', 'etwas notieren', 'bitte notiere das',
        'notizbuch oeffnen', 'gedanken aufschreiben', 'mache eine kurze notiz',
        'text schreiben', 'einen zettel schreiben', 'merkzettel anzeigen',
        'einen neuen eintrag notieren', 'notizen bearbeiten', 'schreib mir einen zettel',
        'ich will etwas festhalten', 'idee festhalten', 'zeig mein notizbuch',
        'neuen merkzettel', 'etwas merken', 'schreib eine erinnerung auf',
        'meine erinnerungen', 'stichpunkte aufschreiben', 'gedanken notieren',
        'zettel ablegen', 'zeig die merkliste',
        'text bearbeiten', 'schreib etwas ins tagebuch', 'neue idee notieren', 'meine zettel',
    ),
    (
        'system', 'zeige systeminfo', 'systemstatus',
        'wieviel ram ist frei', 'freien speicher anzeigen', 'speicherverbrauch',
        'wie viel arbeitsspeicher', 'ram belegung', 'pruefe die auslastung',
        'cpu auslastung', 'cpu last anzeigen', 'wie viele kerne',
        'welche prozesse laufen', 'laufende prozesse anzeigen', 'status anzeigen',
        'systeminformationen oeffnen', 'speicher frei', 'prozessor und ram',
        'anzahl der kerne', 'informationen zur hardware', 'hardware pruefen',
        'systemeinstellungen anzeigen', 'einstellungen', 'wie viel speicher ist belegt',
        'freier arbeitsspeicher', 'welche version', 'version des systems',
        'wie geht es dem computer', 'speicherstatus pruefen', 'sprache einstellen',
        'details zum computer', 'welche prozessoren sind vorhanden',
        'hintergrund waehlen', 'sprache wechseln', 'darstellung', 'cpu kerne',
    ),
    (
        'hilfe', 'ich brauche hilfe', 'zeig mir das handbuch',
        'erklaere die bedienung', 'befehle anzeigen', 'anleitung oeffnen',
        'was kann ich hier machen', 'was kann ich eingeben', 'was kannst du tun',
        'welche befehle gibt es', 'wie funktioniert das', 'hilfe anzeigen',
        'liste der befehle', 'kannst du mir helfen', 'hilf mir',
        'was soll ich tun', 'hilfe zur bedienung', 'was kann dieses programm',
        'wo finde ich hilfe', 'erste schritte', 'zeige mir die ersten schritte',
        'dokumentation oeffnen', 'anleitung zeigen', 'handbuch und dokumentation',
        'funktion erklaeren', 'wie funktioniert die oberflaeche', 'was ist moeglich',
        'moegliche kommandos', 'wie starte ich', 'kommandos anzeigen',
        'lies die dokumentation', 'hilfe bei der eingabe',
        'was kann ich damit tun', 'bedienung des desktops',
        'dokumentation zur bedienung', 'wo ist die dokumentation',
    ),
    (
        'dateien', 'datei oeffnen', 'zeige mir alle dateien',
        'ordner anzeigen', 'meine dokumente oeffnen', 'dateimanager starten',
        'such die datei', 'oeffne den ordner', 'dateiliste anzeigen',
        'wo liegen meine dokumente', 'suche eine datei', 'im ordner suchen',
        'verzeichnis oeffnen', 'was liegt im verzeichnis', 'laufwerke anzeigen',
        'zeige das laufwerk', 'meine downloads', 'downloadordner oeffnen',
        'unterlagen durchsuchen', 'oeffne die unterlagen', 'zeige die ablage',
        'meine ablage', 'oeffne den dateimanager', 'inhalt des ordners',
        'dokumente', 'was liegt im ordner', 'alle dokumente anzeigen',
        'wo sind meine dateien', 'mein dokument suchen', 'lade ein dokument',
        'wie finde ich dateien', 'in den ordner wechseln',
        'alle laufwerke', 'laufwerk suchen', 'verzeichnis wechseln', 'verzeichnis durchsuchen',
    ),
)

TRAIN_EN = (
    (
        'how are you', 'play a song', 'open the browser', 'show me the weather',
        'what is new today', 'what color is the sky', 'draw a picture', 'today is monday',
        'please take a look', 'close this window', 'what time is it', 'how much time is left',
        'how much is a train ticket', 'switch the lights on', 'search the web', 'where is my cup',
        'my name is lee', 'show my calendar', 'show the clock', 'what can i cook',
        'thank you', 'start the camera', 'good morning', 'what shall we do today',
        'i want to play', 'who is coming to dinner', 'calculate a sum', 'start the tv',
        'coffee and tea', 'what are you thinking about', 'what is for lunch', 'get started now',
        'play a video', 'take a photo', 'find the latest news', 'which apps are available',
    ),
    (
        'notes', 'new note', 'take a note', 'create a notebook',
        'open my notes', 'write that down', 'please jot this down', 'write a shopping list',
        'remember this', 'show my reminders', 'take notes', 'make a quick note',
        'show the notebook', 'write my thoughts down', 'please take a memo', 'edit text',
        'write some text', 'edit a note', 'jot down a reminder', 'new journal entry',
        'write me a list', 'record an idea', 'save this thought', 'open a notepad',
        'start a new memo', 'remember something', 'write a reminder', 'read my reminders',
        'write down some ideas', 'capture this idea', 'start a journal', 'my shopping list',
        'create a new note', 'take a quick memo', 'edit my notes', 'keep a journal',
    ),
    (
        'system settings', 'system info', 'system status', 'available ram',
        'free memory', 'memory usage', 'how much memory', 'ram usage',
        'cpu load', 'processor usage', 'show cpu details', 'number of cores',
        'running processes', 'list running processes', 'computer status', 'system information',
        'memory available', 'processor and ram', 'how many cores', 'hardware information',
        'check hardware', 'open settings', 'preferences', 'change the language',
        'display settings', 'version number', 'system version', 'computer details',
        'check the memory', 'language settings', 'device information', 'my device',
        'choose a wallpaper', 'language preferences', 'appearance', 'change wallpaper',
    ),
    (
        'open help', 'i need help', 'show the manual', 'explain the controls',
        'show commands', 'open instructions', 'what can i do here', 'what can i type',
        'what can you do', 'available commands', 'how does this work', 'show me help',
        'list commands', 'can you help me', 'help please', 'user guide',
        'help with controls', 'what does this program do', 'where is help', 'first steps',
        'getting started', 'read the documentation', 'show instructions', 'open the user guide',
        'explain the functions', 'how does the desktop work', 'keyboard shortcuts', 'command list',
        'how do i get started', 'show shortcuts', 'open documentation', 'help with typing',
        'desktop manual', 'read the manual', 'desktop documentation', 'user documentation',
    ),
    (
        'files', 'open a file', 'show all files', 'list folders',
        'open my documents', 'start file manager', 'find a file', 'open the folder',
        'file list', 'where are my documents', 'search for files', 'search a folder',
        'open directory', 'directory contents', 'show drives', 'show my drive',
        'my downloads', 'open downloads folder', 'browse documents', 'open folder',
        'show storage', 'my folders', 'open file manager', 'folder contents',
        'find a document', 'what is in this folder', 'list documents', 'where are my files',
        'locate a file', 'load a file', 'browse files', 'change directory',
        'list drives', 'search by filename', 'files in a directory', 'browse folders',
    ),
)

# Held-out phrases are never used to count trigrams or compute weights.
CHECKS_DE = (
    ('wie wird das wetter morgen', 'welcher tag ist heute', 'guten abend',
     'ich suche ein rezept', 'bitte spiele musik', 'generiere ein bild',
     'xyz', '1234567890'),
    ('Schreib eine Notiz', 'Bitte Notizbuch starten', 'meine notizen',
     'etwas aufschreiben', 'gedanken festhalten', 'mein Merkzettel',
     'notiere den termin', 'neuen zettel anlegen'),
    ('Wie viel Speicher ist frei', 'Wieviel RAM habe ich', 'zeig den systemstatus',
     'die cpu pruefen', 'prozesse auflisten', 'systemeinstellungen oeffnen',
     'wie hoch ist die auslastung', 'sind kerne aktiv'),
    ('Was kann ich tun', 'Bitte hilf mir', 'wo ist das handbuch',
     'wie bediene ich das', 'alle befehle', 'gibt es eine Anleitung',
     'kann mir jemand helfen', 'ich suche die Dokumentation'),
    ('Zeig mir meine Dateien', 'Dateimanager', 'oeffne meine Ordner',
     'welche dokumente gibt es', 'ich suche unterlagen', 'Downloads oeffnen',
     'ein verzeichnis ansehen', 'welche laufwerke sind verbunden'),
)


CHECKS_EN = (
    ('What is the weather tomorrow', 'what day is it', 'good evening',
     'find a recipe', 'play music please', 'generate an image',
     'what is your name', 'please open the web browser'),
    ('Write a note', 'launch my notebook', 'show notes',
     'jot down an idea', 'record my thoughts', 'make a shopping list',
     'please write it down', 'open the notepad'),
    ('Show system information', 'how much RAM is free', 'view system status',
     'check the cpu', 'show running processes', 'open system settings',
     'what is my memory usage', 'switch language'),
    ('Help', 'please help me', 'where is the manual',
     'how do i use the desktop', 'all commands', 'is there a guide',
     'list keyboard shortcuts', 'show the documentation'),
    ('My files', 'file manager', 'open my folders',
     'which documents are available', 'search my documents', 'open downloads',
     'show this directory', 'which drives are connected'),
)


def combine(english, german, per_group):
    for corpus in (english, german):
        if len(corpus) != 5 or any(len(group) != per_group for group in corpus):
            raise ValueError('Expected five balanced groups per language')
    return tuple(en + de for en, de in zip(english, german))


TRAIN = combine(TRAIN_EN, TRAIN_DE, 36)
CHECKS = combine(CHECKS_EN, CHECKS_DE, 8)


def features(text):
    """Within-word trigrams use 0 for boundaries and 1 through 26 for letters."""
    word = [0]
    for ch in text.lower() + ' ':
        if 'a' <= ch <= 'z':
            word.append(ord(ch) - 96)
        else:
            if len(word) >= 3:
                word.append(0)
                for a, b, c in zip(word, word[1:], word[2:]):
                    yield (a * 27 + b) * 27 + c
            word = [0]


def train():
    counts = {}
    for category, examples in enumerate(TRAIN):
        for phrase in examples:
            for index in set(features(phrase)):
                counts.setdefault(index, [0] * len(TRAIN))[category] += 1
    weights = {}
    for index, seen in sorted(counts.items()):
        # Use the winning margin over the runner-up. Two extra observations
        # smooth the contribution of small samples.
        best = max(seen)
        if seen[0] or best < 2:
            continue
        category = seen.index(best)
        second = sorted(seen)[-2]
        gain = 32 * (best - second) // (sum(seen) + 2)
        if category and gain:
            weights[index] = (category, gain)
    return weights


def scores(text, weights):
    total = [0] * 5
    for index in features(text):
        if index in weights:
            category, gain = weights[index]
            total[category] += gain
    return total


def classify(text, weights):
    if not 1 <= len(text) <= 64 or not all(' ' <= ch <= '~' for ch in text):
        return 0
    total = scores(text, weights)
    first, second = sorted(total, reverse=True)[:2]
    return total.index(first) if first >= 32 and first >= 2 * second else 0


def render(weights):
    # Each row packs an index and four weights. Missing rows stay zero.
    lines = [
        '// LumaOS. Generated by python3 intent_train.py --write.',
        '.pushsection .rodata.intent,"a",%progbits',
        '.balign 8',
        '.global __intent_weights',
        '__intent_weights:',
    ]
    for index, (category, gain) in weights.items():
        packed = (index << 32) | (gain << (8 * (category - 1)))
        lines.append(f'    .quad 0x{packed:016x}')
    lines.extend(['.global __intent_end', '__intent_end:', '.popsection', ''])
    return '\n'.join(lines)


def main():
    if sys.argv[1:] not in ([], ['--write']):
        raise SystemExit('Usage: python3 intent_train.py [--write]')
    corpus = {s.lower() for group in TRAIN for s in group}
    validation = {s.lower() for group in CHECKS for s in group}
    if len(corpus) != 360 or len(validation) != 80 or corpus & validation:
        raise SystemExit('Duplicate or overlapping training and validation examples')
    if not all(1 <= len(s) <= 64 and s.isascii() and s.isprintable() for s in corpus | validation):
        raise SystemExit('All examples must fit the EL0 input format')
    weights = train()
    for language, checks in (('EN', CHECKS_EN), ('DE', CHECKS_DE)):
        for target, group in enumerate(checks):
            for phrase in group:
                actual = classify(phrase, weights)
                if actual != target:
                    raise SystemExit(f'{language} {phrase!r} expected {target}, got {actual}')
        print(f'{language} PASS | {sum(map(len, checks))} development examples')
    for text in ['', '!', 'x' * 65, 'Hilfe\0', 'Grüße', 'hilfe oder system', 'help or system']:
        if classify(text, weights) != 0:
            raise SystemExit(f'Invalid or ambiguous input accepted: {text!r}')

    # Only update the checked-in table after all checks pass.
    source = Path(__file__).with_name('intent_weights.inc')
    result = render(weights)
    if sys.argv[1:]:
        source.write_text(result, encoding='utf-8')
    if source.read_text(encoding='utf-8') != result:
        raise SystemExit('Embedded weights do not match training')
    print(f'Training reproduced | {len(corpus)} examples | {len(weights)} features')


if __name__ == '__main__':
    main()
