# Texte in LumaOS bearbeiten

Die deutschen Meldungen und Beschriftungen stehen als UTF-8 im Ordner `de/`. In der [Shell](../linux/shell/main.rs) steht beispielsweise

```rust
say!(shell::SEARCH_FAILED);
```

Der Schlüssel verweist auf einen Eintrag in [de/shell.json](de/shell.json).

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

## Bauen und prüfen

Im Verzeichnis `Kernel` ausführen.

```sh
sh build.sh
python3 -B test_locales.py
python3 -B verify.py --boot
```

Für den separaten Apple-Startkern gilt `sh apple/build.sh`, für die Beispiele `sh linux/examples/build.sh`. Alle Skripte rufen [compile.py](compile.py) auf dem Entwicklungsrechner auf. Python benötigt dafür nur die Standardbibliothek. Die temporären Dateien unter `build/text/` erzeugt jedes Ziel selbst. Beim Ändern der Shell aktualisiert `sh build.sh` ihren Fingerabdruck zusammen mit dem Kernel. Hinweise zum Aktualisieren bereits installierter Shells stehen in [Codex.md](../linux/Codex.md).

Rust prüft jeden Verweis beim Kompilieren. `KEY` liefert eine statische Bytefolge mit Nullabschluss. `KEY_RAW` liefert die Folge ohne Abschluss und `KEY_LEN` deren Länge in Bytes. Die Desktop-Schrift verwendet Latin-1, HTML und die Shell verwenden UTF-8. Die bestehenden Agenten- und Befehlsschnittstellen erwarten ASCII. Die Tests bauen unter anderem eine private Shell mit einem geänderten Katalog und prüfen beide Ausgaben.

Die aktuelle Sprachwahl ist Deutsch und gilt für den gesamten Build. Der Gast nutzt die eingebetteten Texte direkt. Er benötigt weder einen JSON-Parser noch eine geladene Sprachdatei. Die separate [Agentenkonsole im Labor](../../Labor/Konsole/README.md) nutzt für ihre Rust-Formatvorlagen einen eigenen Katalog.
