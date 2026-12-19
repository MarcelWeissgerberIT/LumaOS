"""LumaOS. Deterministisches Training und Vergleich der eingebetteten Gewichte.

Python 3 auf dem Entwicklungsrechner. Der normale Kernel-Build nutzt die
eingecheckten Koeffizienten direkt und ruft diesen Trainer nicht auf.
"""
from pathlib import Path
import sys


# Eigene Beispiele. 0 ist eine Hintergrundklasse für allgemeine Wörter.
TRAIN = (
    (
        'wie geht es dir', 'ich moechte musik hoeren', 'oeffne bitte einen browser',
        'zeig mir das wetter', 'was gibt es neues', 'welche farbe hat der himmel',
        'kannst du ein bild malen', 'heute ist montag', 'bitte ansehen',
        'schliesse das fenster', 'wie spaet ist es', 'wie viel zeit habe ich',
        'wieviel kostet der zug', 'schalte das licht ein', 'suche im netz',
        'wo ist meine tasse', 'mein name ist lea', 'zeige mir den kalender',
        'zeige mir die uhr', 'was kann man kochen', 'danke fuer alles',
        'oeffne die kamera', 'guten tag', 'was machen wir heute',
        'ich will spielen', 'wer kommt zum essen', 'rechnen wir etwas aus',
        'bitte den fernseher starten', 'kaffee und tee', 'woran denkst du gerade',
        'ich habe eine frage', 'jetzt loslegen',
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
        'wie geht es dem computer', 'speicherstatus pruefen', 'ram usage',
        'computer details', 'welche prozessoren sind vorhanden',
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
    ),
)

# Getrennte Prüfbeispiele. Daraus werden keine Koeffizienten abgeleitet.
CHECKS = (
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


def features(text):
    """Trigramme im Wort. 0 steht an den Wortgrenzen, a bis z sind 1..26."""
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
        # Der Vorsprung gegenüber der zweitstärksten Klasse bestimmt
        # das Gewicht. Zwei zusätzliche Beobachtungen glätten kleine Stichproben.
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
    # Je Eintrag ein Index und vier Gewichte. Alle fehlenden Zeilen bleiben null.
    lines = [
        '// LumaOS. Erzeugt mit python3 intent_train.py --write.',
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
        raise SystemExit('Aufruf: python3 intent_train.py [--write]')
    corpus = {s.lower() for group in TRAIN for s in group}
    validation = {s.lower() for group in CHECKS for s in group}
    if len(corpus) != 160 or len(validation) != 40 or corpus & validation:
        raise SystemExit('Trainings- und Prüfbeispiele kontrollieren')
    weights = train()
    source = Path(__file__).with_name('intent_weights.inc')
    result = render(weights)
    if sys.argv[1:]:
        source.write_text(result, encoding='utf-8')
    if source.read_text(encoding='utf-8') != result:
        raise SystemExit('Eingebettete Gewichte stimmen nicht mit dem Training überein')
    print(f'Training reproduziert · {len(corpus)} Beispiele · {len(weights)} Merkmale')
    hits = 0
    for target, group in enumerate(CHECKS):
        for phrase in group:
            predicted = classify(phrase, weights)
            if predicted == target:
                hits += 1
            else:
                print(f'Abweichung bei „{phrase}“ · Soll {target} · Modell {predicted}')
    print(f'Entwicklungsbeispiele · {hits} von {len(validation)} richtig')
    # Die fünf im Gast geprüften Fälle müssen auch im Referenzlauf stimmen.
    for target, group in enumerate(CHECKS):
        if classify(group[0], weights) != target:
            raise SystemExit(f'Fehler in Klasse {target}')
    for text in ['', '!', 'x' * 65, 'Hilfe\0', 'Grüße', 'hilfe oder system']:
        if classify(text, weights) != 0:
            raise SystemExit('Ungültige oder mehrdeutige Eingabe angenommen')


if __name__ == '__main__':
    main()
