# Schutzräume und Agentenkonsole

Der [Kernel 0.7](Kernel/README.md) von LumaOS prüft bereits einen Nachrichtenkanal zwischen Prozessen. Der [Test](Kernel/Pruefprotokoll.txt) überträgt 1.024 Nachrichten bei 16 Plätzen und prüft Reihenfolge, Ablehnung und Widerruf. Der [Systemagent](Kernel/Agent.md) ist nativ über Desktop und Terminal erreichbar. Sein Planer und der Textdecoder arbeiten in getrennten EL0-Adressräumen. Die hier beschriebenen Agentenrollen gehören zur [separaten Simulation](Agentenkonsole.html). Ihre Anbindung an die Kernelkanäle ist geplant.

## Ein Sicherheitsmodell für unterschiedliche Geräte

**Welcher Agent darf mit welchem Modell und welchem Werkzeug auf welche Daten zugreifen?** Wer mehrere Agenten parallel betreibt, soll die Antwort vor einer Freigabe prüfen und später im Protokoll nachvollziehen können. Das gilt auf einem Entwicklungsrechner ebenso wie auf einem Notebook oder einem Server ohne Bildschirm.

Der Entwurf sieht gemeinsame Regeln für alle Geräte vor. Der lokale Kernel setzt die Grenzen auf dem jeweiligen Gerät durch. Arbeitsspeicher, Kernzahl und verfügbare Beschleuniger bestimmen, wie viele Aufgaben gleichzeitig laufen können. Fehlt einem Gerät die erforderliche Isolation für einen Beschleuniger, bleibt dieser gesperrt. Der Nutzer kann die lokale CPU wählen. Ein Wechsel auf ein anderes Gerät erfordert eine eigene Freigabe für die Datenübertragung.

## Fünf getrennte Schutzräume für eine Codeänderung

Jeder Agent, jede Modellinstanz pro Sitzung und jedes Werkzeug erhält einen eigenen geschützten Adressraum. Die folgende Aufgabe benötigt fünf Schutzräume.

| Schutzraum | Erlaubte Aufgabe |
| --- | --- |
| Agent Atlas | Freigegebenen Quelltext lesen und eine Änderung an `src/cache.rs` vorschlagen |
| Modell Coder | Für Atlas aus dem übergebenen Text einen Änderungsvorschlag erzeugen |
| Agent Iris | Nach Freigabe 17 die festgelegte Änderung prüfen lassen und das Ergebnis zurückgeben |
| Modell Reviewer | Den von Iris übergebenen Änderungstext mit dem freigegebenen Kontext beurteilen |
| Werkzeug `patch.apply` | Nach Freigabe 18 genau die geprüfte Änderung auf die geprüfte Dateiversion anwenden |

Wenn mehrere Instanzen dieselben freigegebenen Modellgewichte benötigen, können sie unveränderliche Speicherseiten gemeinsam lesen. Prompts, Antworten, Arbeitsbereiche und der Zwischenspeicher für den bisherigen Text (KV-Cache) bleiben je Sitzung getrennt. Vor der Weitergabe privater Speicherseiten an einen anderen Schutzraum löscht das System ihren Inhalt. Das gilt auch nach einem Absturz.

## Native Schnittstelle für Werkzeuge

Werkzeuge laufen als eigenständige Prozesse im Benutzermodus. Der Rust-Kernel lädt keinen Erweiterungscode. Seine binäre Schnittstelle (ABI) beschränkt sich für diese Prozesse auf geschützte Objektreferenzen (Handles), Nachrichten zwischen Prozessen (IPC), Speicherverwaltung, Ressourcenbudgets und Abbruch. Ein Handle bezeichnet ein konkretes Objekt und die darauf erlaubten Operationen. Als Vorbild dient das [Berechtigungsmodell von seL4](https://docs.sel4.systems/projects/sel4/frequently-asked-questions.html).

Ein Vermittlungsdienst (Broker) prüft jede Anfrage über ein typisiertes Protokoll. Die Identität des Absenders ergibt sich aus dem geschützten Kanal. Ein Agent kann durch Angaben im Nachrichtentext keine fremden Rechte erhalten. Der Broker prüft Operation, Ziel, Eingabedaten und Gültigkeit. Ein Werkzeug bekommt nur die dafür benötigten Handles. So kann eine Projektregel die Vorschau einer Änderung in einem privaten Arbeitsbereich automatisch erlauben. Die Weitergabe an Iris und der Schreibzugriff auf das Projekt bleiben separat freigabepflichtig. Eine allgemeine Shell bleibt gesperrt. Diese Aufteilung folgt den [OWASP-Empfehlungen für begrenzte Werkzeugrechte](https://genai.owasp.org/agentic-applications-2026/asi02-tool-misuse-and-exploitation/).

## Eine Konsole mit drei Zugängen

Grafische Oberfläche, interaktive Terminalansicht und Kommandozeile greifen auf denselben Dienst zu. Alle zeigen das betroffene Gerät, die Sitzung und den aktuellen Freigabestatus. Nur ein vertrauenswürdiger, vom System kontrollierter Bedienpfad darf Entscheidungen übermitteln. Text aus Modellen, Werkzeugen oder Protokollen wird als Ausgabe dargestellt. Eingebettete Steuerzeichen dürfen weder Eingaben auslösen noch den geschützten Bestätigungsbereich verändern.

1. Mit `inspect 17` prüfst du, welche Änderungen und Kontextzeilen Atlas an Iris und Reviewer weitergeben möchte. `allow 17` erlaubt genau diese Übergabe. `deny 17` lehnt sie ab. Iris erhält keinen weiteren Projektzugriff.
2. Nach der Prüfung zeigt die Konsole das Ergebnis und die separate Anfrage 18 an. Eine Zustimmung ist einmalig an Gerät, Sitzung, Werkzeug, Zielobjekt, Ausgangsversion und exakten Änderungstext gebunden. Hat sich die Datei inzwischen geändert, muss der Schreibvorgang scheitern. Prüfung der Version und Übernahme müssen atomar erfolgen.
3. `stop atlas` stoppt Atlas und seine zugehörige Modellinstanz und entzieht offenen Aufträgen von Atlas die Freigabe. Bereits übermittelte Daten lassen sich dadurch nicht zurückholen. `audit` zeigt Entscheidungen und Ergebnisse mit Zeit, Beteiligten und Auftragskennung. Private Eingaben und Schlüssel bleiben aus dem Protokoll heraus.

## Negativtests vor der Freigabe

- **Datenfluss.** Eine Testmarkierung außerhalb des freigegebenen Ausschnitts darf Iris weder über den Verlauf noch über den Modellcache oder einen Werkzeugaufruf erreichen.
- **Identität.** Coder fordert unter dem Namen Atlas einen Schreibzugriff an. Der Broker weist den Aufruf zurück. Auch ein direkter Zugriff auf die Datei scheitert.
- **Parallelität.** Zwei Oberflächen bestätigen Anfrage 18 gleichzeitig. Höchstens ein Schreibvorgang gelingt. Nach Widerruf oder Austausch der Zieldatei gelingt keiner.
- **Bedienung und Protokoll.** Eine Werkzeugausgabe enthält eine gefälschte Freigabe, Terminalsteuerzeichen und einen Testschlüssel. Die Zwischenablage bleibt unverändert. Im [geschützten Protokoll](https://cheatsheetseries.owasp.org/cheatsheets/Logging_Cheat_Sheet.html) erscheint weder eine erfundene Entscheidung noch der Schlüssel.
