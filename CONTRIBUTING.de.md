# Zu LumaOS beitragen

[English](CONTRIBUTING.md) · Deutsch

## Code und Weitergabe

Der selbst entwickelte Programmcode in diesem Repository einschließlich Kernel, Systemprogrammen, Labor und Prüfwerkzeugen steht unter der **GNU General Public License, Version 3** (`GPL-3.0-only`). Der vollständige Lizenztext liegt in [LICENSE](LICENSE). Beiträge zu diesen Komponenten sollen unter derselben Lizenz stehen. Der Code kommt ohne Gewährleistung im Umfang der Lizenzbedingungen.

Eigenständige LumaOS-Netzwerkdienste sollen künftig unter [GNU AGPL Version 3](https://www.gnu.org/licenses/agpl-3.0.html) (`AGPL-3.0-only`) veröffentlicht werden. Der jeweilige Dienst muss seine Lizenz, den dazugehörigen Quelltext und die nötigen Bauanweisungen mitliefern. Für eine geänderte Version, mit der Nutzer über ein Netzwerk interagieren, ist ihnen der zugehörige Quelltext gemäß Abschnitt 13 zugänglich zu machen. Die Netzwerkfunktionen von 0.7 sind ausgehende Clients im GPL-Kernel. Ein eigenständig betriebener Serverdienst ist noch nicht enthalten.

## Offizieller App-Katalog

Der geplante Katalog nimmt ausschließlich quelloffene Anwendungen auf. Für jede angebotene Version sind eine ausgewiesene Open-Source-Lizenz, der vollständige zugehörige Quelltext und eine überprüfbare Bauanleitung erforderlich. Der Eintrag muss das ausgelieferte Paket dem exakten Quellstand zuordnen. Diese Vorgabe betrifft die Aufnahme in den Katalog. Eine unabhängig geschriebene Anwendung fällt allein durch ihre Ausführung auf LumaOS nicht automatisch unter die Kernel-Lizenz.

## Markdown-Dokumente

Verwende Markdown (`.md`) für neue Notizen, Pläne, Berichte und Beispiele in der Dokumentation. LumaFLY erkennt offene Aufgaben wie `- [ ] Entwurf lesen`. Erhalte bestehende Dateien und ausdrücklich gewählte Formate beim Importieren, Kopieren und Umbenennen. Dateien und Luma verwenden [gemeinsame Namensregeln](Kernel/markdown_name.rs). Die Tests `test_markdown.py`, `test_markdown_desktop.py` und `test_markdown_storage.py` prüfen das Verhalten im Gast.

## Meldungen und Beschriftungen

Schreibe neue Kommentare und Bezeichner auf Englisch. Lege neue Texte in den [Sprachdateien](Kernel/locales/README.de.md) aller sechs Sprachen ab und verwende im Rust-Code benannte Schlüssel. Die drei Meldungen zum Suchen, Lesen und Öffnen einer Datei findest du beispielsweise im [Shell-Katalog](Kernel/locales/de/shell.json). Prüfe die Änderung im Verzeichnis `Kernel` mit `python3 -B test_locales.py`, `python3 -B test_packs.py` und dem Bedienablauf, der die Meldung auslöst.

## Änderungen prüfen

1. Beschreibe das beobachtbare Problem und den Testfall.
2. Halte den Zielkernel frei von fremden Bibliotheken. Dokumentiere Werkzeuge, die ausschließlich auf dem Entwicklungsrechner laufen.
3. Baue den Kernel neu und führe in `Kernel/` mindestens `python3 verify.py --boot` aus. Änderungen an LumaFS mit `python3 test_volume.py` und `python3 test_persistence.py` prüfen. Für den Desktop gibt es `python3 desktop.py --check`, für das Modell `python3 intent_check.py`.
4. Prüfe bei neuen Rechten, wie der Kernel einen unzulässigen Zugriff, den Widerruf und eine Wiederverwendung desselben Prozessplatzes behandelt.
5. Teile nur synthetische Testdaten und bereinigte Protokolle. Private Modellgewichte, Zugangsdaten und lokale Laufwerksabbilder gehören nicht ins Repository.
