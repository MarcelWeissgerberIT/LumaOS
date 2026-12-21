# Texte in LumaOS bearbeiten

[English](README.md) · Deutsch

Die englischen und deutschen Texte liegen in den Ordnern `en/` und `de/`. Englisch legt die Schlüssel fest. Eine fehlende deutsche Übersetzung fällt auf den zugehörigen englischen Text zurück. Vor einer Veröffentlichung prüft der Katalogtest, dass beide Sprachen vollständig sind. In der [Shell](../linux/shell/main.rs) steht beispielsweise

```rust
say!(shell::SEARCH_FAILED.ptr());
```

Der Schlüssel verweist auf [en/shell.json](en/shell.json) und [de/shell.json](de/shell.json).

```json
{
  "SEARCH_FAILED": "Fehler beim Suchen.\n"
}
```

Ändere den Wert und behalte den Schlüssel bei. Für eine neue Meldung wähle einen englischen Namen in Großbuchstaben mit Unterstrichen. Stelle im Rust-Modul den Bezug mit `use crate::text::shell;` her. Bei mehrteiligen Ausgaben zählen Leerzeichen und Zeilenumbrüche zum Text.

## Welche Datei gehört dazu?

| Datei | Inhalt |
|---|---|
| [shell.json](de/shell.json) | Interaktive Projektshell, einzelne Befehle und Git-Meldungen |
| [console.json](de/console.json) | Terminal, App-Starter und App-Vorschläge |
| [desktop.json](de/desktop.json) | Fenster, Suche, Luma, Notizen, System und Hilfe |
| [files.json](de/files.json) | Dateiverwaltung und Dialoge |
| [web.json](de/web.json) | Browser, Meldungen, Tabs und vier lokale HTML-Seiten |
| [agent.json](de/agent.json) | Antworten des Systemagenten und Projektvorlagen |
| [phrases.json](de/phrases.json) | Sprachregeln für den Planer und die Prüfung durch den Kernel |
| [commands.json](de/commands.json) | Befehle für den App-Starter |
| [boot.json](de/boot.json) | Bildschirm des Apple-Startkerns |
| [summe.json](de/summe.json) | Fehlermeldungen des Beispielprogramms |

Die Eingaben in `phrases.json` und `commands.json` beeinflussen, welche Aktionen LumaOS erkennt. Änderungen daran erfordern auch Tests der Aufrufe, der Luma-Schnellaktionen und der zugehörigen Hilfe. [storage.json](storage.json) enthält feste Ordner- und Dateinamen für bestehende LumaFS-Laufwerke. [fixtures.json](fixtures.json) enthält reproduzierbare Testeingaben. Beide Dateien bleiben bei einer Übersetzung unverändert. Technische Kennungen wie URLs, Dateiendungen, Systemaufrufe und Git-Diff-Formate gehören zum jeweiligen Protokoll.

Die [Startmeldungen](de/launcher.json) des Entwicklungsrechners haben einen eigenen Katalog. Auch die [festen Protokollnamen](wire.json) bleiben beim Sprachwechsel unverändert.

## Bauen und prüfen

Im Verzeichnis `Kernel` ausführen.

```sh
sh build.sh
python3 -B test_locales.py
python3 -B test_languages.py
python3 -B test_agent_languages.py
python3 -B verify.py --boot
```

Für den separaten Apple-Startkern gilt `sh apple/build.sh`, für die Beispiele `sh linux/examples/build.sh`. Alle Skripte rufen [compile.py](compile.py) auf dem Entwicklungsrechner auf. Python benötigt dafür nur die Standardbibliothek. Die temporären Dateien unter `build/text/` erzeugt jedes Ziel selbst. Beim Ändern der Shell aktualisiert `sh build.sh` ihren Fingerabdruck zusammen mit dem Kernel. Hinweise zum Aktualisieren bereits installierter Shells stehen in [Codex.md](../linux/Codex.md).

Rust prüft jeden Verweis beim Kompilieren. `KEY.ptr()` liefert einen Zeiger auf die gewählte statische Bytefolge mit Nullabschluss. `KEY.len()` liefert ihre Länge in Bytes ohne Abschluss. Die Desktop-Schrift verwendet Latin-1, HTML und die Shell verwenden UTF-8. Die bestehenden Agenten- und Befehlsschnittstellen erwarten ASCII. Die Tests bauen unter anderem eine private Shell mit einem geänderten Katalog und prüfen beide Ausgaben.

Der Gast nutzt die eingebetteten Texte direkt. Er benötigt weder einen JSON-Parser noch eine geladene Sprachdatei. Beim ersten Start schlägt das Startprogramm die lokal erkannte Sprache vor. Die Auswahl wird neben dem Laufwerk in einer separaten `.language`-Datei gespeichert. Mit **F3 → Sprache** oder `lang de` und `lang en` in Lumas Terminal lässt sich die Sprache ohne Neustart ändern. `--language en`, `--language de` und `--language auto` wählen die Sprache für einen einzelnen Start.

Die eigenständige Apple-Startanzeige verwendet Englisch. Für Deutsch beim Bauen und Prüfen jeweils `LUMA_LANG=de` voranstellen. Die separate [Agentenkonsole im Labor](../../Labor/Konsole/README.de.md) hat eigene Sprachdateien.
