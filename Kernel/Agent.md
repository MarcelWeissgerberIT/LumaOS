# Luma · Systemagent in 0.8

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

## Ein Ziel verfolgen

Mit `ziel Aurora Was ist ein Kernel?` erhält Luma den Auftrag, ein Projekt **im Nutzerordner des verschlüsselten Laufwerks** einzurichten, die Frage lokal zu beantworten, nächste Schritte festzuhalten und eine Kopie des Projekts anzulegen. Luma verwendet einen vorhandenen Projektordner oder legt ihn an. Für den Projektnamen sind 1 bis 15 ASCII-Buchstaben, Ziffern, Bindestriche und Unterstriche erlaubt. Die gesamte Eingabe darf höchstens 128 Zeichen lang sein.

| Auftrag | Gewünschtes Ergebnis |
| --- | --- |
| `ziel Aurora Was ist ein Kernel?` | Projekt, Materialordner, Modellantwort, Schritte und eine lokale Kopie |
| `ziel Aurora +text Was ist ein Thread?` | Nur Projekt und Modellantwort |
| `ziel Aurora +struktur Messung planen` | Projekt, Materialordner und eine Checkliste mit dem angegebenen Ziel. Kein Modellaufruf. |
| `ziel Aurora +kopie` | Eine lokale Kopie eines bestehenden Projektordners. Kein Modellaufruf. |

`aufgaben` zeigt den Fortschritt, die Anzahl der durch Änderungen ausgelösten Neuplanungen sowie die gefundenen oder erzeugten Ergebnisse. Das Fenster darf geschlossen werden. `stopp` oder F10 im Desktop beendet die Aufgabe zwischen zwei Aktionen. Ein gerade laufender Modellaufruf kann bis zur nächsten Eingabe Zeit beanspruchen. Bereits gespeicherte Dateien bleiben auch bei einem Abbruch oder Fehler erhalten.

### Wie der Plan entsteht

Der [Systemdienst](agent/goal.rs) erhebt sechs Fakten. Er prüft, ob Projekt und Materialordner existieren, ob eine Antwort im Speicher vorliegt, ob Antwort und Schritte gespeichert sind und ob eine neue Kopie bestätigt wurde. Für die Zieldateien zählt eine vorhandene Datei nur bei exakt passendem Inhalt. Der Dienst erzeugt daraus die erlaubten Aktionen, ihre Voraussetzungen und ihre Wirkung.

Der [Planer](apps/planner.rs) durchsucht in einem eigenen EL0-Adressraum per Breitensuche bis zu 64 Kombinationen dieser Fakten. Er liefert den ersten Schritt eines kürzesten erreichbaren Plans. Die Suche erhält ausschließlich Fakten, Zielmaske und Aktionsregeln. Der Systemdienst prüft die Aktion und das Ziel erneut, führt höchstens eine Aktion je Intervall aus und liest den erreichten Zustand wieder ein. Vor dem nächsten Schritt wird erneut gesucht. Für eine Kopie prüft er den Zielordner, die Anzahl der direkten Einträge und die für das Ziel benötigten Dateien. Fremde Bestandsdateien werden dabei nicht einzeln byteweise verglichen.

Bei Eingriffen des Nutzers sucht Luma einen neuen Weg. Ist `Material` durch eine Datei belegt, kann `Sammlung` als Ordner dienen. Für `Modell.txt` und `Schritte.txt` gibt es die Ausweichnamen `Antwort.txt` und `Aufgaben.txt`. Luma überschreibt keine fremden Inhalte. Gibt es keinen erreichbaren Plan, wurde das Projekt ausgetauscht oder sind vier externe Neuplanungen beziehungsweise zwölf ausgeführte Aktionen ausgeschöpft, hält der Auftrag an. Eine Kopie enthält den **gesamten aktuellen Projektordner**, einschließlich eigener Dateien. Die Größen- und Platzgrenzen der Wache gelten auch dafür.

Das lokale Sprachmodell erhält die eingegebene Frage und liefert ausschließlich Antworttext. Die Checkliste stammt aus einer Vorlage und nennt die tatsächlich gewählten Ordner- und Dateinamen. Das Modell entscheidet weder über Pfade noch über das Ausführen von Aktionen. Insbesondere gibt es keinen Auftrag zum Versand von Dateien oder zum Abruf einer URL. Das unterstützte Zielvokabular bleibt auf die oben beschriebenen Projektaufgaben begrenzt.

## Selbstständig weiterarbeiten

Luma führt pro Sitzung einen laufenden Auftrag aus. Die [Auftragssteuerung](agent/jobs.rs) arbeitet auf CPU 0, auch bei ausgeblendetem Fenster oder nach `ende` im Monitor. Die Prüfung erfolgt etwa zweimal pro Sekunde, solange die Oberfläche Eingaben verarbeitet oder wartet. Während einer laufenden Modellberechnung, eines Netzabrufs oder eines längeren Monitorversuchs kann sie sich verzögern. Der Auftrag selbst endet beim Ausschalten. Die gespeicherten Dateien bleiben erhalten.

| Auftrag | Ergebnis |
|---|---|
| `wache Aurora` | Legt nach dem Start eine Kopie des Projekts im Nutzerordner an. Nach weiteren gespeicherten Änderungen folgen bis zu drei zusätzliche Kopien. |
| `wache Aurora/Plan.txt` | Beobachtet nur diese Datei. Änderungen in anderen Teilen des Dateibaums lösen keine Kopie aus. |
| `entwurf Aurora/Idee.txt Was ist ein Kernel?` | Stellt die Frage dem lokalen Modell und speichert dessen Antwort unter einem freien Namen. Im Zielpfad sind hier keine Leerzeichen erlaubt. Die Dateiendungen `.html` und `.htm` sind unabhängig von der Großschreibung gesperrt. |
| `aufgaben` | Zeigt Status, Quell- oder Zielpfad, Anzahl der Sicherungen und den Namen der jüngsten Version an. |
| `stopp` oder F10 im Desktop | Beendet die weitere Ausführung. Bereits geschriebene Dateien bleiben erhalten. Die Tastatur wird zwischen den einzelnen Arbeitsschritten ausgewertet. |

Die Wache erfordert ein entsperrtes, verschlüsseltes LumaFS und eine Quelle mit höchstens 32 Einträgen einschließlich des gewählten Knotens und insgesamt 8 MiB Inhalt. Sie reagiert auf bestätigte Speichervorgänge. Mehrere Änderungen innerhalb eines Prüfintervalls können in einer Kopie zusammenfallen. Der [Dateibaum](fs/tree.rs) zählt die Änderungen für jeden betroffenen Vorfahren. Ein zweiter Zähler unterscheidet gelöschte und wiederverwendete Einträge. Vor jeder Kopie prüft Luma erneut Name, Pfad, Identität und Umfang. Ein gelöschtes Ziel, fehlender Platz oder eine gesperrte Quelle halten den Auftrag an.

Die Namen `Stand-001` bis `Stand-999` werden im Nutzerordner der Reihe nach auf freie Plätze geprüft. Die Kopien liegen auf demselben Laufwerk. Bei Verlust des Laufwerks oder der Passphrase gehen auch die Kopien verloren. Für eine unabhängige Sicherung ist ein separater Datenträger nötig.

Der [Zieltest](test_agent_plan.py) startet den ARM64-Gast mit einer temporären verschlüsselten Platte und abgeschaltetem Netzwerk. Er belegt während der Arbeit zwei vorgesehene Namen, kontrolliert die neue Aktionsfolge, prüft reine Struktur- und Kopieraufträge ohne Modell, einen Textauftrag mit lokalem Modell, blockierte HTML-Ziele, Abbrüche sowie die gespeicherten Ergebnisse nach einem Neustart. Im Verzeichnis `Kernel` ausführen.

```sh
sh build.sh
python3 -B test_agent_plan.py --desktop
python3 -B test_agent.py
```

Mit `--desktop` öffnet der Zieltest zusätzlich die grafische Luma-App über F5, bricht ein laufendes Ziel per F10 ab und lässt ein weiteres Ziel im Hintergrund fertigstellen. Der nächste Terminalstart kontrolliert beide Ergebnisse. Beide Tests akzeptieren optional `--fixture PFAD` für das synthetische GGUF-Testmodell mit der erwarteten Ausgabe `gelb gelb`.

Der [Auftragstest](test_agent.py) prüft neue und unveränderte Teilbäume, Namenskollisionen, die Obergrenze, einen Abbruch und einen Entwurf nach dem Schließen des Agenten. Nach dem Neustart liest er die Ergebnisse und prüft optional einen weiteren Entwurf über ein synthetisches GGUF-Modell.

## Wer führt was aus?

1. Die Luma-App oder die serielle Konsole gibt den Auftrag an den [Systemdienst](agent.rs). Der Dienst prüft die Eingabe und kopiert sie in den privaten Speicher eines kurzlebigen [EL0-Planers](apps/planner.rs) mit ASID 136.
2. Der Planer erkennt die unterstützten deutschen Aufträge anhand fester Regeln. Er liefert eine Aktionsnummer, eine Textposition und bei Bedarf ein Fensterziel. Nach der Rückkehr löst der Kernel den Adressraum auf und überprüft das Ergebnis. Dateipfade werden anhand der ursprünglichen Eingabe im Kernel aufgelöst.
3. Der Dienst verarbeitet direkte Aktionen sofort und übernimmt Ziel, Wache oder Entwurf in den Arbeitsspeicher. Er kann neue Einträge erzeugen und lesen. Löschen und Überschreiben gehören zur Dateien-App und zum Editor. Die Luma-App selbst ist Teil der vertrauenswürdigen Eingabekette. Für frei installierbare Anwendungen ist diese Schnittstelle nicht freigegeben.
4. Freie Anfragen gehen an den [Sprachdecoder](llm/README.md) in einem anderen EL0-Prozess. Die Antwort dient als Text für die Anzeige oder für die ausdrücklich angeforderte Entwurfs- oder Projektdatei. Auch der Inhalt einer gelesenen Datei wird nie als Auftrag erneut verarbeitet. Der Agent besitzt keinen Netzaufruf. Er kann den Browser öffnen, dabei aber keine Adresse übergeben oder bestätigen.

Der [Integrationstest](test_system.py) legt eine verschlüsselte Testplatte an, wechselt zwischen beiden Oberflächen, prüft schreibgeschütztes Blättern, lädt ein synthetisches GGUF-Modell, vergleicht eine importierte Binärdatei nach dem Export bytegenau und kontrolliert die Ablehnung einer falschen Passphrase.
