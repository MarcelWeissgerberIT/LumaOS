# Luma · Systemagent in 0.6

**F5** öffnet den Agenten im Desktop. Die Texteingabe verarbeitet bis zu 128 druckbare ASCII-Zeichen. Die Schaltfläche **Ausfuehren** und die Eingabetaste senden den Auftrag. **Leeren** beginnt eine neue Eingabe. In der Luma-App zeigt **F8** den aktuellen Systemstatus.

Im Ordner `Kernel` öffnet `sh Start.command` den Agenten im Terminal. Wer bereits im Kernelmonitor ist, kann ihn mit `o` starten. Desktop und Terminal teilen die Daten auf dem verschlüsselten Laufwerk. Vor einem Wechsel der Oberfläche die laufende VM beenden. Die Sitzung selbst bleibt nur im Arbeitsspeicher. Im Terminal sind Eingaben und Antworten im Scrollverlauf des Hosts sichtbar.

## Ein Projekt anlegen und wiederfinden

| Eingabe | Wirkung |
|---|---|
| `projekt Aurora` | Legt einen neuen Ordner samt `Plan.txt` mit Abschnitten für Ziel, nächste Schritte und offene Fragen an. Auf dem Desktop öffnet sich die Dateien-App im neuen Ordner. |
| `ordner Aurora/Ideen` | Legt einen Unterordner an. |
| `notiz Aurora/Ideen/Test.txt Lokales Modell pruefen` | Speichert den Text in einer neuen Datei. Ein bestehender Name wird abgewiesen. |
| `liste Aurora` | Zeigt die Anzahl der Einträge und ihre Namen, soweit sie in die Antwort passen. `liste` zeigt die eigenen Einträge im Stammordner. |
| `lies Aurora/Ideen/Test.txt` | Zeigt Dateigröße und höchstens die ersten 160 Bytes mit druckbaren Zeichen. |
| `status` | Meldet CPUs, aktuell freie Speicherseiten, Laufwerkszustand, ausgewähltes Modell und Netzwerkstatus. |
| `oeffne Dateien` | Holt eine Desktop-App nach vorn. Auch Notizen, System, Hilfe und Luma sind möglich. |
| `desktop Code` | Wechselt im Desktop die Arbeitsfläche. Weitere Ziele sind Studio und Modelle. |
| `frage Was ist ein Kernel?` | Gibt den Text hinter dem ersten Leerzeichen direkt an das Modell weiter. |
| `hilfe` und `ende` | Zeigen die wichtigsten Aufträge oder beenden die Eingabe. Im Desktop wird das Fenster ausgeblendet. |

Pfade beginnen beim Nutzerordner, ohne führenden Schrägstrich. Pro Komponente gelten die [Regeln von LumaFS](LumaFS.md). Bei `notiz` trennt das erste Leerzeichen nach dem Pfad den Text ab. Deshalb in diesem Auftrag Pfade ohne Leerzeichen verwenden. Der Nutzerordner umfasst die selbst angelegten Einträge. Die feste ältere Notiz `NOTE.TXT` bleibt über die Dateien-App erreichbar.

Der Projektauftrag besteht aus zwei Speichervorgängen. Falls das Anlegen der Arbeitsnotiz scheitert, kann ein leerer Projektordner zurückbleiben. Die Meldung weist darauf hin.

## Wer führt was aus?

1. Die Luma-App oder die serielle Konsole gibt den Auftrag an den [Systemdienst](agent.rs). Der Dienst prüft die Eingabe und kopiert sie in den privaten Speicher eines kurzlebigen [EL0-Planers](apps/planner.rs) mit ASID 136.
2. Der Planer erkennt die unterstützten deutschen Aufträge anhand fester Regeln. Er liefert eine Aktionsnummer, eine Textposition und bei Bedarf ein Fensterziel. Nach der Rückkehr löst der Kernel den Adressraum auf und überprüft das Ergebnis. Dateipfade werden anhand der ursprünglichen Eingabe im Kernel aufgelöst.
3. Der Dienst verarbeitet die vorgesehenen Aktionen sofort. Er kann neue Einträge erzeugen und lesen. Löschen und Überschreiben gehören zur Dateien-App und zum Editor. Die Luma-App selbst ist Teil der vertrauenswürdigen Eingabekette. Für frei installierbare Anwendungen ist diese Schnittstelle nicht freigegeben.
4. Freie Anfragen gehen an den [Sprachdecoder](llm/README.md) in einem anderen EL0-Prozess. Seine Ausgabe wird nur als Text dargestellt. Auch der Inhalt einer gelesenen Datei wird nie als Auftrag erneut verarbeitet. Es gibt keinen Netzwerkzugang und keinen Hintergrunddienst, der eigenständig weiterarbeitet.

Der [Integrationstest](test_system.py) legt eine verschlüsselte Testplatte an, wechselt zwischen beiden Oberflächen, prüft schreibgeschütztes Blättern, lädt ein synthetisches GGUF-Modell, vergleicht eine importierte Binärdatei nach dem Export bytegenau und kontrolliert die Ablehnung einer falschen Passphrase.
