# Luma · System agent

Press **Ctrl+T** in Luma or type `fly` in the console to open [LumaFLY](LumaFLY.md#english). Use [Tasks](../Desktop/LumaFLY.png) for reminders, scheduled backups and [work across apps](LumaFLY.md#work-across-apps). [Memory](../Desktop/LumaFLY-Gedaechtnis.png) lets you review saved details and control automatic memory. By default, LumaFLY resumes the last project after a restart if the same folder still exists.

Ask LumaFLY to build a small app with `LumaFLY, build Work Make an app to switch between Focus and Available`. In German, use `LumaFLY, baue Work Ich brauche einen Schalter zwischen Frei und Besetzt`. [LumaScript](LumaScript.md#commands) stores the editable source in `Work.md`.

Open Luma with **F5** on the desktop or run `sh Start.command` from `Kernel` in a terminal. In the Luma console, use `lang en`, `lang de`, `lang zh`, `lang fr`, `lang it` or `lang fi`. On the desktop, press **F3** and select **Language**. Switching languages preserves your active project and search results. Existing files keep their names and content. Drafts and goals use the language selected when you requested them.

Enter `pulse` in Luma for [process and AI monitoring](LumaPulse.md). Use `pulse live` in the console and press **Q** to return. `pulse cpu` reports per-core utilization. `pulse watch` shows alerts, successful restarts and blocked roles.

| Action | English | Deutsch |
| --- | --- | --- |
| Start a project | `create a project Aurora` | `erstelle ein Projekt Aurora` |
| Select an existing project | `use project Aurora` | `nutze Projekt Aurora` |
| List project files | `show the project` | `zeige das Projekt` |
| Add a project note | `take note Test.md Kernel memory` | `notiere Test.md Kernel und Speicher` |
| Search this project | `What about Kernel?` | `Was steht zu Kernel?` |
| Follow up | `And about memory?` | `Und zu Speicher?` |
| Read a match | `read result 1` | `lies Treffer 1` |
| Ask the local model | `What is a kernel?` | `Was ist ein Kernel?` |
| Queue a draft | `draft Reply.md What is a kernel?` | `entwurf Reply.md Was ist ein Kernel?` |
| Check a task | `tasks` | `aufgaben` |
| Stop a task | `stop` | `stopp` |
| Show commands | `help` | `hilfe` |
| End this session | `exit` | `ende` |

| Language | Create a project | Find a line | Open the result |
|---|---|---|---|
| 简体中文 | `create a project Han` | `search for questions` | `read result 1` |
| Français | `creer un projet Aube` | `chercher questions` | `lire le resultat 1` |
| Italiano | `crea un progetto Alba` | `cerca domande` | `leggi risultato 1` |
| Suomi | `luo projekti Aamu` | `etsi kysymykset` | `lue tulos 1` |

The [planner](apps/planner.rs) recognizes commands in the selected language. Chinese has English commands and Chinese replies. Omit accents when typing commands. Free-form questions use the German model for `de` and the English model otherwise, unless a GGUF model was selected. Use up to 128 printable ASCII characters per request. Search scans local text files. Commands embedded in files or [model answers](llm/README.md) cannot trigger actions. Notes and drafts default to Markdown. A bare name like `Ideas` or the old spelling `Ideas.txt` creates `Ideas.md`. An existing file is never overwritten. Use `write` for a literal file name. The `take note` command writes inside the active project, while `note` takes a path from the root of your volume.

After a build, run `python3 -B test_agent_languages.py` and `python3 -B test_packs.py` from `Kernel` to exercise the six languages, project boundaries and queued work on a temporary encrypted disk.

The LumaFLY tests cover [learning and automatic execution](test_fly_learning.py), [memory and schedules](test_fly.py), [storage across restarts](test_fly_storage.py), [desktop controls](test_fly_desktop.py), [cross-app plans](test_flow.py), [window handoff](test_flow_desktop.py) and [workflow controls](test_flow_ui.py).

## Systemagent auf Deutsch

Mit **Strg+T** in Luma oder `fly` im Terminal öffnest du [LumaFLY](LumaFLY.md#deutsch). Unter [Aufgaben](../Desktop/LumaFLY.png) planst du Erinnerungen, Sicherungen und [Abläufe über mehrere Apps](LumaFLY.md#app-übergreifende-abläufe). Im [Gedächtnis](../Desktop/LumaFLY-Gedaechtnis.png) verwaltest du gespeicherte Informationen.

Mit `pulse` öffnest du in Luma die [Prozess- und KI-Überwachung](LumaPulse.md#deutsch). Im Terminal startest du die Live-Ansicht mit `pulse live` und kehrst mit **Q** zur Eingabe zurück. `pulse cpu` zeigt die Auslastung der Kerne. `pulse watch` zeigt Warnungen, erfolgreiche Neustarts und gesperrte Rollen.

Im Terminal wählst du in Luma mit `lang de` Deutsch. Weitere [Sprachcodes](locales/README.de.md) sind `en`, `zh`, `fr`, `it` und `fi`. Auf dem Desktop öffnest du mit **F3** die Einstellungen und wählst **Sprache**. Das aktive Projekt, die Suchtreffer und vorhandene Dateien bleiben beim Wechsel erhalten. Entwürfe und Ziele behalten die Sprache, in der du sie eingereicht hast.

**F5** öffnet den Agenten im Desktop. Die Texteingabe verarbeitet bis zu 128 druckbare ASCII-Zeichen. Die Schaltfläche **Senden** und die Eingabetaste senden den Auftrag. Mit **Neue Frage** kehrt man zur Startansicht zurück. Nach einer Antwort beginnt direktes Tippen eine neue Eingabe. Ein Klick in die alte Frage erlaubt Änderungen. In der Luma-App zeigt **F8** den aktuellen Systemstatus.

Im Ordner `Kernel` öffnet `sh Start.command` den Agenten im Terminal. Wer bereits im Kernelmonitor ist, kann ihn mit `o` starten. Desktop und Terminal teilen die Daten auf dem verschlüsselten Laufwerk, einschließlich Gedächtnis und Zeitplan. Vor einem Wechsel der Oberfläche die laufende VM beenden. Suchtreffer und Lesepositionen gelten nur für die laufende Sitzung. Im Terminal sind Eingaben und Antworten im Scrollverlauf des Hosts sichtbar.

## Eine Frage zum eigenen Projekt stellen

Ein neues Projekt wird beim Anlegen aktiv. Ist Aurora schon vorhanden, genügt `oeffne Projekt Aurora`. LumaFLY merkt sich standardmäßig die vier zuletzt gewählten Projektordner im Stamm des Laufwerks. Beim Start wählt es das letzte Projekt wieder aus, sofern Name und Identität des Ordners noch stimmen. Mit `fly auto aus` löschst du den Projektverlauf und schaltest das automatische Merken aus.

Auf dem Desktop gegebenenfalls mit **F5** zur Luma-App zurückkehren. Die Befehle verwenden ASCII, beispielsweise `oe` für `ö`.

```text
Erstelle ein Projekt Aurora
notiere Betrieb.md Der Kernel verwaltet Speicher und Prozesse.
Was steht zu Kernel?
Und zu Speicher?
lies Treffer 1
```

Die Suche zeigt `Betrieb.md Z1` und einen Auszug. `Z1` bezeichnet die erste Zeile. Mit einer neuen Frage wird die vorherige Trefferliste ersetzt. Die Kurzbefehle `lies PFAD`, `notiz PFAD TEXT` und `liste` arbeiten weiterhin vom Nutzerordner aus.

| Eingabe | Wirkung |
| --- | --- |
| `arbeite mit Aurora`, `nutze Projekt Aurora` oder `Projekt Aurora oeffnen` | Wählt einen bestehenden Ordner im Stamm und zeigt die direkten Einträge. |
| `zeige das Projekt` | Zeigt den aktuellen Ordner mit seinen Einträgen. |
| `Was steht im Projekt Aurora zu Kernel?` | Wechselt zu Aurora und sucht im Projekt. Auch `Was steht zu Kernel im Projekt Aurora?` funktioniert. |
| `Suche nach Kernel und Speicher` oder `Wo finde ich Prozesse?` | Sucht in den Texten des aktiven Projekts. |
| `mehr` oder `zurueck` | Blättert durch bis zu sechs Fundstellen, zwei pro Seite. |
| `lies Treffer 2` | Liest ab der Fundstelle. In langen Zeilen beginnt der Auszug nahe am Suchwort. |
| `lies Datei Doku/Lesen.md` und `lies weiter` | Zeigt bis zu 160 Byte und blättert danach durch die Datei. |
| `erneut suchen` | Wiederholt die letzte lokale Suche, beispielsweise nach einer Änderung. |
| `erstelle eine Notiz Idee.md Prototyp testen` | Legt eine neue Projektdatei an. Ohne Endung ergänzt Luma `.md`. Der Pfad darf keine Leerzeichen enthalten. |
| `sichere dieses Projekt` | Startet eine lokale Einzelkopie nach den unten beschriebenen Regeln für `+kopie`. |
| `vergiss Projekt` | Löscht die Projektauswahl, die Suchbegriffe, die Leseposition und den in LumaFLY gespeicherten Projektverlauf. Dateien und Aufgaben bleiben erhalten. |
| `ende` | Beendet die Sitzung und löscht die flüchtige Projektauswahl, Suchbegriffe und Leseposition. LumaFLY behält den gespeicherten Verlauf für den nächsten Start. |

Der [Dialogdienst](agent/dialog.rs) prüft den ausgewählten Ordner bei jeder Anfrage erneut. Bei einem fehlgeschlagenen Wechsel wird die alte Auswahl verworfen. Nach gespeicherten Änderungen im Projekt werden frühere Lesepositionen und Treffer ungültig. Eine Suche im Projekt löst weder einen Modellaufruf noch eine Netzverbindung aus. Der Inhalt einer Datei kann einen Befehl enthalten. Luma zeigt ihn als Text an.

Die [Zeilensuche](agent/evidence.rs) vergleicht bis zu sechs verschiedene Begriffe ohne Beachtung der Großschreibung. Häufige Füllwörter der ausgewählten Sprache werden ausgelassen. Ganze Wörter zählen stärker als Wortanfänge, die ab vier Zeichen berücksichtigt werden. Zeilen mit mehreren passenden Begriffen erhalten mehr Gewicht. Schon ein passender Begriff kann eine Fundstelle liefern. Bei Gleichstand entscheidet die Reihenfolge im Dateibaum.

Durchsucht werden die ersten 4096 Byte je MD-, LOG-, CSV-, RS- oder älterer TXT-Datei, bis zu zwei Unterordnerebenen und 48 Einträge einschließlich der Unterordner. Die Anzeige `(Teil)` kennzeichnet eine begrenzte Suche, etwa bei langen Dateien oder zusätzlichen Suchwörtern. Die Zahl der Treffer bezeichnet passende Zeilen. Sichtbar sind die sechs am höchsten bewerteten. Die Suche verarbeitet ASCII-Wörter. Andere Zeichen können in der Vorschau als Punkt erscheinen.

Der [Dialogtest](test_agent_dialog.py) prüft den Kontextwechsel, Fundstellen mit Zeilen, das Lesen weiterer Seiten, unveränderte fremde Dateien, die Behandlung von Befehlen in Texten, den Neustart und optional die grafische Luma-App. Aus dem Verzeichnis `Kernel` starten.

```sh
sh build.sh
python3 -B test_agent_dialog.py --desktop
```

## Ein Projekt anlegen und wiederfinden

| Eingabe | Wirkung |
|---|---|
| `projekt Aurora` | Legt einen neuen Ordner samt `Plan.md` mit Abschnitten für Ziel, nächste Schritte und offene Fragen an. Auf dem Desktop öffnet sich die Dateien-App im neuen Ordner. |
| `ordner Aurora/Ideen` | Legt einen Unterordner an. |
| `notiz Aurora/Ideen/Test.md Lokales Modell pruefen` | Speichert den Text in einer neuen Datei. Ein bestehender Name wird abgewiesen. |
| `liste Aurora` | Zeigt die Anzahl der Einträge und ihre Namen, soweit sie in die Antwort passen. `liste` zeigt die eigenen Einträge im Stammordner. |
| `lies Aurora/Ideen/Test.md` | Zeigt Dateigröße und höchstens die ersten 160 Bytes mit druckbaren Zeichen. |
| `status` | Meldet CPUs, aktuell freie Speicherseiten, Laufwerkszustand, ausgewähltes Modell und Netzwerkstatus. |
| `oeffne Dateien` | Holt eine Desktop-App nach vorn. Auch Notizen, System, Hilfe, Web und Luma sind möglich. |
| `desktop Code` | Wechselt im Desktop die Arbeitsfläche. Weitere Ziele sind Studio und Modelle. |
| `frage Was ist ein Kernel?` | Gibt den Text hinter dem ersten Leerzeichen direkt an das Modell weiter. |
| `hilfe` und `ende` | Zeigen die wichtigsten Aufträge oder beenden die Eingabe. Im Desktop wird das Fenster ausgeblendet. |

Pfade beginnen beim Nutzerordner, ohne führenden Schrägstrich. Pro Komponente gelten die [Regeln von LumaFS](LumaFS.md). Bei `notiz` trennt das erste Leerzeichen nach dem Pfad den Text ab. Deshalb in diesem Auftrag Pfade ohne Leerzeichen verwenden. Der Nutzerordner umfasst die selbst angelegten Einträge. Die feste Notiz `NOTE.MD` (auf älteren Laufwerken `NOTE.TXT`) bleibt über die Dateien-App erreichbar.

`notiz`, `notiere` und `entwurf` legen Markdown an. Luma ergänzt bei einem Namen ohne Endung `.md` und ersetzt eine angegebene Endung `.txt` durch `.md`. Der Name vor der Endung darf bis zu zwölf ASCII-Zeichen lang sein. Erst nach dieser Umwandlung prüft Luma, ob der Name frei ist. Zum Lesen und Sichern bestehender Dateien gibst du den tatsächlichen Namen an. Mit `schreibe` lässt sich eine Datei unter einem wörtlichen Namen erstellen.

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

Bei Eingriffen des Nutzers sucht Luma einen neuen Weg. Ist `Material` durch eine Datei belegt, kann `Sammlung` als Ordner dienen. Für `Modell.md` und `Schritte.md` gibt es die Ausweichnamen `Antwort.md` und `Aufgaben.md`. Die Schrittdatei enthält das Ziel und eine Markdown-Checkliste. Luma überschreibt keine fremden Inhalte. Gibt es keinen erreichbaren Plan, wurde das Projekt ausgetauscht oder sind vier externe Neuplanungen beziehungsweise zwölf ausgeführte Aktionen ausgeschöpft, hält der Auftrag an. Eine Kopie enthält den **gesamten aktuellen Projektordner**, einschließlich eigener Dateien. Die Größen- und Platzgrenzen der Wache gelten auch dafür.

Das lokale Sprachmodell erhält die eingegebene Frage und liefert ausschließlich Antworttext. Die Checkliste stammt aus einer Vorlage und nennt die tatsächlich gewählten Ordner- und Dateinamen. Das Modell entscheidet weder über Pfade noch über das Ausführen von Aktionen. Insbesondere gibt es keinen Auftrag zum Versand von Dateien oder zum Abruf einer URL. Das unterstützte Zielvokabular bleibt auf die oben beschriebenen Projektaufgaben begrenzt.

## Selbstständig weiterarbeiten

Luma kann jeweils ein Ziel, eine Wache oder einen Entwurf bearbeiten. Der [Zeitplan von LumaFLY](LumaFLY.md#deutsch) hat daneben acht eigene Aufgabenplätze und bleibt beim Ausschalten erhalten.

Die [Auftragssteuerung](agent/jobs.rs) arbeitet auf CPU 0, auch bei ausgeblendetem Fenster oder nach `ende` im Monitor. Die Prüfung erfolgt etwa zweimal pro Sekunde, solange die Oberfläche Eingaben verarbeitet oder wartet. Während einer laufenden Modellberechnung, eines Netzabrufs oder eines längeren Monitorversuchs kann sie sich verzögern. Der Auftrag selbst endet beim Ausschalten. Die gespeicherten Dateien bleiben erhalten.

| Auftrag | Ergebnis |
|---|---|
| `wache Aurora` | Legt nach dem Start eine Kopie des Projekts im Nutzerordner an. Nach weiteren gespeicherten Änderungen folgen bis zu drei zusätzliche Kopien. |
| `wache Aurora/Plan.md` | Beobachtet nur diese Datei. Änderungen in anderen Teilen des Dateibaums lösen keine Kopie aus. |
| `entwurf Aurora/Idee.md Was ist ein Kernel?` | Stellt die Frage dem lokalen Modell und speichert dessen Antwort unter einem freien Namen. Im Zielpfad sind hier keine Leerzeichen erlaubt. Die Dateiendungen `.html` und `.htm` sind unabhängig von der Großschreibung gesperrt. |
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

1. Die Luma-App oder die serielle Konsole gibt den Auftrag an den [Systemdienst](agent.rs). Der Dienst prüft direkte Eingaben zuerst auf [LumaFLY-Befehle](agent/lumafly.rs). Andere Eingaben kopiert er in den privaten Speicher eines kurzlebigen [EL0-Planers](apps/planner.rs) mit ASID 136.
2. Der Planer erkennt die unterstützten Aufträge in der ausgewählten Sprache anhand fester Regeln. Bei Projektfragen gleicht der Kernel die [Formulierung](agent/phrases.rs) und die Argumentgrenze noch einmal mit der Originaleingabe ab. Er liefert eine Aktionsnummer, eine Textposition und bei Bedarf ein Fensterziel. Nach der Rückkehr löst der Kernel den Adressraum auf und überprüft das Ergebnis. Dateipfade werden anhand der ursprünglichen Eingabe im Kernel aufgelöst.
3. Der Dienst verarbeitet direkte Aktionen sofort und übernimmt Ziel, Wache oder Entwurf in den Arbeitsspeicher. Er kann neue Einträge erzeugen und lesen. Löschen und Überschreiben gehören zur Dateien-App und zum Editor. Die Luma-App selbst ist Teil der vertrauenswürdigen Eingabekette. Für frei installierbare Anwendungen ist diese Schnittstelle nicht freigegeben.
4. Freie Anfragen gehen an den [Sprachdecoder](llm/README.md) in einem anderen EL0-Prozess. Die Antwort dient als Text für die Anzeige oder für die ausdrücklich angeforderte Entwurfs- oder Projektdatei. Auch der Inhalt einer gelesenen Datei wird nie als Auftrag erneut verarbeitet. Der Agent besitzt keinen Netzaufruf. Er kann den Browser öffnen, dabei aber keine Adresse übergeben oder bestätigen.

Der [Integrationstest](test_system.py) legt eine verschlüsselte Testplatte an, wechselt zwischen beiden Oberflächen, prüft schreibgeschütztes Blättern, lädt ein synthetisches GGUF-Modell, vergleicht eine importierte Binärdatei nach dem Export bytegenau und kontrolliert die Ablehnung einer falschen Passphrase.
