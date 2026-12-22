# Sprachpakete für LumaOS

[English](README.md) · Deutsch

## Sprache auswählen

Desktop und Luma-Konsole enthalten alle sechs Sprachen. Öffne mit **F3** die App **System** und wähle den dritten Reiter **Sprache**. Klicke dort auf eine Sprache oder drücke die zugehörige Taste. In der interaktiven Luma-Konsole verwendest du den passenden `lang`-Befehl. Die Änderung wirkt sofort.

| Katalog | Sprache | Taste im Reiter Sprache | Luma-Konsole |
|---|---|---|---|
| [en](en/) | English | E | `lang en` |
| [de](de/) | Deutsch | D | `lang de` |
| [zh](zh/) | 简体中文 (vereinfachtes Chinesisch) | Z | `lang zh` |
| [fr](fr/) | Français | F | `lang fr` |
| [it](it/) | Italiano | I | `lang it` |
| [fi](fi/) | Suomi | S | `lang fi` |

Der Desktop übernimmt beim ersten Start die erkannte Sprache aus den macOS- oder POSIX-Einstellungen. Im interaktiven Terminal schlägt das [Startprogramm](selection.py) diese Sprache vor. Bestätige mit Enter oder gib die Nummer oder das Kürzel einer anderen Sprache ein. Nach dem Entsperren speichert das Startprogramm das Kürzel in einer eigenen `.language`-Datei neben dem VM-Laufwerk. Änderungen auf dem Desktop und in der Luma-Konsole aktualisieren diese Auswahl. Die Standardsprache des Kernels ist Englisch.

Führe alle folgenden Befehle im Verzeichnis `Kernel/` aus. Für einen einzelnen Start kannst du ein Sprachkürzel angeben. Mit `auto` lässt du die Sprache des Entwicklungsrechners erneut erkennen. Beende die erste VM, bevor du eine weitere mit demselben Laufwerk startest.

```sh
sh Desktop.command --language zh
sh Start.command --language fi
sh Desktop.command --language auto
```

Neue ELF-Prozesse erhalten das aktuelle Kürzel in `LUMA_LANG`. Bestehende Dateien behalten ihren Inhalt. Bereits erteilte Aufträge verwenden weiterhin die ursprünglich gewählte Sprache für die Textgenerierung.

### Grenzen bei Eingabe und Modellen

- Die Befehlsgrammatik von Luma und die interaktive App-Konsole verwenden ASCII. Übernimm die Schreibweise aus der jeweiligen Hilfe, auch wenn Akzente oder Umlaute fehlen. Bei chinesischer Oberfläche sind die Befehle englisch, etwa `open project` und `list`. Der Desktop zeigt die chinesischen Schriftzeichen der mitgelieferten Kataloge an. Eine chinesische Eingabemethode (IME) fehlt bisher.
- Die beiden mitgelieferten [kleinen Sprachmodelle](../llm/README.md) erzeugen bei `de` deutsche Texte und bei den anderen fünf Einstellungen englische Texte. Menüs, Antworten auf Befehle und Projektvorlagen folgen der ausgewählten Sprache.

## Übersetzung bearbeiten

Der [englische Katalog](en/) legt die Schlüssel für jede Datei fest. Bearbeite die entsprechende JSON-Datei im jeweiligen Sprachordner in UTF-8. Die [Projektshell](../linux/shell/main.rs) verweist zum Beispiel über einen Schlüssel auf eine Fehlermeldung.

```rust
say!(shell::SEARCH_FAILED.ptr());
```

In [de/shell.json](de/shell.json) steht dazu der deutsche Text.

```json
{
  "SEARCH_FAILED": "Fehler beim Suchen.\n"
}
```

| Datei | Inhalt |
|---|---|
| [desktop.json](de/desktop.json) | Fenster, App-Suche, Luma, Notizen, System und Hilfe |
| [files.json](de/files.json) | Dateiverwaltung und Dialoge |
| [web.json](de/web.json) | Browser, Tabs und lokale HTML-Seiten |
| [agent.json](de/agent.json) | Antworten des Agenten, Aufträge und Projektvorlagen |
| [fly.json](de/fly.json) | Befehle, Gedächtnis und Aufgabenplanung von [LumaFLY](../LumaFLY.md#deutsch). Englische Befehle wie `fly agenda` funktionieren in allen sechs Sprachen zusätzlich zu den übersetzten Befehlen. |
| [phrases.json](de/phrases.json) | Sprachregeln für den Planer und die Prüfung durch den Kernel |
| [console.json](de/console.json) | Terminalmeldungen und Vorschläge |
| [commands.json](de/commands.json) | Befehle der interaktiven App-Konsole |
| [shell.json](de/shell.json) | Projektshell und Git-Ausgaben |
| [summe.json](de/summe.json) | Fehlermeldungen des Beispielprogramms |
| [boot.json](de/boot.json) | Bildschirm des separaten Apple-Startkerns |
| [launcher.json](de/launcher.json) | Meldungen und Hilfetexte des Startprogramms auf dem Entwicklungsrechner |

- Behalte dieselben Schlüssel in allen sechs Sprachordnern bei. Neue Schlüssel beginnen mit einem Buchstaben und bestehen aus englischen Großbuchstaben, Ziffern und Unterstrichen. Die Endungen `_RAW` und `_LEN` sind reserviert. Bei fehlenden Einträgen greift während der Entwicklung der englische Text. Veröffentlichte Pakete sollen alle Schlüssel enthalten.
- Erhalte Platzhalter, bedeutungstragende Leerzeichen, Zeilenumbrüche, Pfade, Optionen und Protokollnamen. Passe bei einer geänderten Befehlsphrase auch die Schnellaktion und die Hilfe an und teste den Aufruf im Gast. [Namen auf dem Laufwerk](storage.json), [Protokoll](wire.json) und [Testdaten](fixtures.json) bleiben außerhalb der Sprachkataloge.
- Prüfe die **Länge in Bytes** und den verfügbaren Platz. Die Grenzen liegen bei 104 Bytes für Beschriftungen in Desktop, Dateiverwaltung und Browser, 8192 für lokale HTML-Seiten, 256 für Agententexte, 128 für Befehlsphrasen und 133 für Befehle der App-Konsole. Ein chinesisches Zeichen belegt meist drei UTF-8-Bytes und zwei Spalten in einer Festbreitenschrift. Prüfe die Darstellung auch im kleinsten Fenster.
- Die Reihenfolge in [registry.json](registry.json) bestimmt die Sprach-IDs. Behalte sie bei, insbesondere Englisch an Position 0 und Deutsch an Position 1. Jeder Eintrag enthält ein eindeutiges Kürzel aus zwei Buchstaben, den Eigennamen der Sprache und ein Tastenkürzel.

Der [Katalogcompiler](compile.py) verwendet auf dem Entwicklungsrechner die Python-Standardbibliothek. Er prüft doppelte und unbekannte Schlüssel, unzulässige Zeichen und Bytegrenzen und erzeugt Rust-Konstanten unter `build/text/`. Der Gast liest die eingebetteten Texte direkt. Bei [Entry](entry.rs) liefert `.ptr()` einen Zeiger auf die Bytefolge mit Nullabschluss und `.len()` die Länge in Bytes ohne Abschluss.

Die Felder `OBS_*` in `fly.json` enthalten mit `|` getrennte, kleingeschriebene ASCII-Phrasen. Beim Lernen prüft der Kernel die erkannten Satzteile zusätzlich zur Modellkategorie. Prüfe neue Beispiele mit `python3 -B test_fly_learning.py` im Verzeichnis `Kernel`.

## Schriftzeichen

Der Gast liest UTF-8. [LumaOS Han](../../Desktop/fonts/README.md) enthält eine Auswahl aus GNU Unifont 18.0.02 unter der [SIL Open Font License 1.1](../../Desktop/fonts/OFL-1.1.txt). Die Bitmaps liegen in [han.hex](../../Desktop/fonts/han.hex) und [unifont.rs](../unifont.rs). Ein normaler Build kommt ohne Schrift-Download und Schriftbibliothek aus.

Ändert sich die Menge der Zeichen oberhalb von U+00FF in den Gastkatalogen oder Sprachnamen, besorge das in der Schriftdokumentation verlinkte Quellarchiv. Der erste Befehl erzeugt beide Dateien neu. Der zweite prüft die vorhandenen Dateien offline. Gib die Schriftlizenz und den Urheberrechtshinweis mit den Daten weiter.

```sh
python3 -B ../Desktop/cjk.py --source /pfad/zu/unifont-18.0.02.hex.gz
python3 -B ../Desktop/cjk.py --check
```

## Bauen, testen und exportieren

Verwende die [Entwicklungsumgebung des Kernels](../README.md) mit ARM64-Werkzeugen und QEMU. Baue nach Änderungen an eingebetteten Katalogen den Kernel neu und starte die VM erneut. Der Build aktualisiert auch den Fingerabdruck der Shell. Für ein bereits installiertes `lsh` beachte die [Hinweise zur Aktualisierung](../linux/Codex.md).

```sh
sh build.sh
sh linux/examples/build.sh
python3 -B test_locales.py
python3 -B test_packs.py
python3 -B test_languages.py
python3 -B test_agent_languages.py
python3 -B test_shell.py
python3 -B verify.py --boot
```

[test_packs.py](../test_packs.py) schaltet auf dem Desktop durch alle sechs Sprachen. Im Terminal legt der Test Projekte an, durchsucht sie und liest die Ergebnisse. Nach einem Neustart prüft er, ob die Konsole auf Finnisch startet und der ursprüngliche chinesische Projekttext weiterhin lesbar ist.

Der [Apple-Startkern](../apple/README.md) verwendet eine beim Bauen festgelegte Sprache. Die Voreinstellung ist Englisch. Verwende beim Bauen und Prüfen dasselbe Kürzel. Der Test vergleicht die simulierte Bildschirmausgabe unter QEMU.

```sh
LUMA_LANG=fr sh apple/build.sh
LUMA_LANG=fr python3 -B apple/test.py
LUMA_LANG=fr python3 -B apple/test_air.py
```

Das [Exportskript](package.py) schreibt vier reproduzierbare Quellarchive in den gewünschten Ordner, je eines für `zh`, `fr`, `it` und `fi`.

```sh
python3 -B locales/package.py --out build/language-packs
```

Jedes Archiv, etwa `LumaOS-zh.zip`, enthält die Kataloge von LumaOS und dem [Konsolenlabor](../../Labor/Konsole/README.de.md), Lizenz und Anleitung. Prüfe die entpackten Dateien, übernimm sie in einen Quellstand von LumaOS 0.10.13 mit Unterstützung für alle sechs Sprachen und baue das System neu. Für die Auswahl einer vorhandenen Sprache ist kein Download nötig.
