# Luma · Systemagent in 0.7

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
| `oeffne Dateien` | Holt eine Desktop-App nach vorn. Auch Notizen, System, Hilfe, Web und Luma sind möglich. |
| `desktop Code` | Wechselt im Desktop die Arbeitsfläche. Weitere Ziele sind Studio und Modelle. |
| `frage Was ist ein Kernel?` | Gibt den Text hinter dem ersten Leerzeichen direkt an das Modell weiter. |
| `hilfe` und `ende` | Zeigen die wichtigsten Aufträge oder beenden die Eingabe. Im Desktop wird das Fenster ausgeblendet. |

Pfade beginnen beim Nutzerordner, ohne führenden Schrägstrich. Pro Komponente gelten die [Regeln von LumaFS](LumaFS.md). Bei `notiz` trennt das erste Leerzeichen nach dem Pfad den Text ab. Deshalb in diesem Auftrag Pfade ohne Leerzeichen verwenden. Der Nutzerordner umfasst die selbst angelegten Einträge. Die feste ältere Notiz `NOTE.TXT` bleibt über die Dateien-App erreichbar.

Der Projektauftrag besteht aus zwei Speichervorgängen. Falls das Anlegen der Arbeitsnotiz scheitert, kann ein leerer Projektordner zurückbleiben. Die Meldung weist darauf hin.

## Selbstständig weiterarbeiten

Luma führt pro Sitzung einen laufenden Auftrag aus. Die [Auftragssteuerung](agent/jobs.rs) arbeitet auf CPU 0, auch bei ausgeblendetem Fenster oder nach `ende` im Monitor. Die Prüfung erfolgt etwa zweimal pro Sekunde, solange die Oberfläche Eingaben verarbeitet oder wartet. Während einer laufenden Modellberechnung, eines Netzabrufs oder eines längeren Monitorversuchs kann sie sich verzögern. Der Auftrag selbst endet beim Ausschalten. Die gespeicherten Dateien bleiben erhalten.

| Auftrag | Ergebnis |
|---|---|
| `wache Aurora` | Legt nach dem Start eine Kopie des Projekts im Nutzerordner an. Nach weiteren gespeicherten Änderungen folgen bis zu drei zusätzliche Kopien. |
| `wache Aurora/Plan.txt` | Beobachtet nur diese Datei. Änderungen in anderen Teilen des Dateibaums lösen keine Kopie aus. |
| `entwurf Aurora/Idee.txt Was ist ein Kernel?` | Stellt die Frage dem lokalen Modell und speichert dessen Antwort unter einem freien Namen. Im Zielpfad sind hier keine Leerzeichen erlaubt. |
| `aufgaben` | Zeigt Status, Quell- oder Zielpfad, Anzahl der Sicherungen und den Namen der jüngsten Version an. |
| `stopp` oder F10 im Desktop | Beendet die weitere Ausführung. Bereits geschriebene Dateien bleiben erhalten. Die Tastatur wird zwischen den einzelnen Arbeitsschritten ausgewertet. |

Die Wache erfordert ein entsperrtes, verschlüsseltes LumaFS und eine Quelle mit höchstens 32 Einträgen einschließlich des gewählten Knotens und insgesamt 8 MiB Inhalt. Sie reagiert auf bestätigte Speichervorgänge. Mehrere Änderungen innerhalb eines Prüfintervalls können in einer Kopie zusammenfallen. Der [Dateibaum](fs/tree.rs) zählt die Änderungen für jeden betroffenen Vorfahren. Ein zweiter Zähler unterscheidet gelöschte und wiederverwendete Einträge. Vor jeder Kopie prüft Luma erneut Name, Pfad, Identität und Umfang. Ein gelöschtes Ziel, fehlender Platz oder eine gesperrte Quelle halten den Auftrag an.

Die Namen `Stand-001` bis `Stand-999` werden im Nutzerordner der Reihe nach auf freie Plätze geprüft. Die Kopien liegen auf demselben Laufwerk. Bei Verlust des Laufwerks oder der Passphrase gehen auch die Kopien verloren. Für eine unabhängige Sicherung ist ein separater Datenträger nötig.

Der [Auftragstest](test_agent.py) prüft neue und unveränderte Teilbäume, Namenskollisionen, die Obergrenze, einen Abbruch und einen Entwurf nach dem Schließen des Agenten. Nach dem Neustart liest er die Ergebnisse und prüft optional einen weiteren Entwurf über ein synthetisches GGUF-Modell.

## Wer führt was aus?

1. Die Luma-App oder die serielle Konsole gibt den Auftrag an den [Systemdienst](agent.rs). Der Dienst prüft die Eingabe und kopiert sie in den privaten Speicher eines kurzlebigen [EL0-Planers](apps/planner.rs) mit ASID 136.
2. Der Planer erkennt die unterstützten deutschen Aufträge anhand fester Regeln. Er liefert eine Aktionsnummer, eine Textposition und bei Bedarf ein Fensterziel. Nach der Rückkehr löst der Kernel den Adressraum auf und überprüft das Ergebnis. Dateipfade werden anhand der ursprünglichen Eingabe im Kernel aufgelöst.
3. Der Dienst verarbeitet direkte Aktionen sofort und übernimmt Wache oder Entwurf in den Arbeitsspeicher. Er kann neue Einträge erzeugen und lesen. Löschen und Überschreiben gehören zur Dateien-App und zum Editor. Die Luma-App selbst ist Teil der vertrauenswürdigen Eingabekette. Für frei installierbare Anwendungen ist diese Schnittstelle nicht freigegeben.
4. Freie Anfragen gehen an den [Sprachdecoder](llm/README.md) in einem anderen EL0-Prozess. Die Antwort dient als Text für die Anzeige oder für die ausdrücklich angeforderte Entwurfsdatei. Auch der Inhalt einer gelesenen Datei wird nie als Auftrag erneut verarbeitet. Der Agent besitzt keinen Netzaufruf. Er kann den Browser öffnen, dabei aber keine Adresse übergeben oder bestätigen.

Der [Integrationstest](test_system.py) legt eine verschlüsselte Testplatte an, wechselt zwischen beiden Oberflächen, prüft schreibgeschütztes Blättern, lädt ein synthetisches GGUF-Modell, vergleicht eine importierte Binärdatei nach dem Export bytegenau und kontrolliert die Ablehnung einer falschen Passphrase.
