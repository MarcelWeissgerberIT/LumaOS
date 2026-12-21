# Lumafly

[English](#english) · [Deutsch](#deutsch)

## English

Lumafly remembers details you choose to save, reopens recent projects and manages reminders and local backups. Its memory and schedule travel with your unlocked, encrypted [LumaFS volume](LumaFS.md).

### Try a reminder

- **Desktop** · Press **F5** to open Luma, then select **Lumafly** or press **Ctrl+T**. In **Tasks**, select **+ Reminder**. Enter `Review Plan.txt`, set the delay to `1m` and choose **Save**. When it comes due, open the row and choose **Done**.
- **Terminal** · From `Kernel`, run `sh Start.command`. At the `Luma >` prompt, type `fly in 1m Review Plan.txt`. Use `fly agenda` to see the task number. If it is 1, acknowledge the reminder with `fly done 1`.

You can also type commands into Luma on the desktop. Enter `fly` for the overview or `fly help` for examples. The English `fly` commands work in [all six languages](locales/README.md). Requests accept up to 128 printable ASCII characters.

You can type a sentence, too. In English, try `Remind me in 20 minutes to call Sam`, `Remind me every day at 17:00 Review notes` or `Remind me on weekdays at 09:00 Plan the day`. Ask `What is on today?` or enter `fly today`. Open reminders and blocked backups come first, followed by today's remaining work in time order. The `fly` overview highlights a due item or the next item today. These are fixed phrases that run locally.

![Tasks in the German desktop](../Desktop/Lumafly.png)

### What gets remembered

**Automatic memory is on by default.** Lumafly keeps the last four top-level projects you select in Luma. It resumes the last one at startup if its name and identity still match. Search results and reading positions belong to the current session. A direct introduction such as `my name is Alex` saves `Alex` under `name`. Ask `who am I?` to recall it. These examples use the English interface.

Check the setting with `fly auto` or open **Memory → Automatic memory**. The desktop asks for confirmation before clearing recent projects. Typed commands take effect immediately. To save a detail yourself, choose **Memory → + Remember** or use a command.

| Command | Result |
|---|---|
| `fly remember editor Notes` | Saves the value or updates the existing key. |
| `fly memory editor` | Shows the value. In English, `what is my editor?` also works. |
| `fly memory` and `fly memory 2` | Show the first and second pages of saved details. |
| `fly find Notes` | Searches keys and values. Use `fly find #2 Notes` for the next pair of matches. |
| `fly project` and `fly project 1` | List recent projects and select the project numbered 1. |
| `fly forget editor` | Removes one saved detail. |
| `fly auto off` | Clears project history and stops automatic project and name capture. Existing facts remain. You can still add facts manually. |
| `fly auto on` | Resumes automatic memory for future input. |
| `fly forget all` | Clears saved facts, recent projects and the active selection. Files, tasks and the automatic memory setting stay as they are. |

Each volume holds **up to 16 facts**. A key starts with a letter and accepts up to 16 letters, digits, hyphens or underscores. The word `all` and its translations are reserved. Values accept up to 80 characters.

Anyone using the unlocked volume can view saved details. Keep secrets out of the conversation. The host terminal may retain scrollback, and older encrypted disk images can still contain forgotten entries.

Lumafly reads direct requests. It does not collect incidental chat text, train a model or send memories to a network service. The [memory service](agent/lumafly.rs) treats saved values and file contents as data.

### Plan recurring work

Open **Tasks** and choose **+ Repeat** or **+ Backup**. In the console, use the following examples.

| Command | Schedule |
|---|---|
| `fly every 2h Take a break` | Remind me at two-hour intervals. |
| `fly daily 09:00 Read Plan.txt` | Remind me every day at 09:00. |
| `fly weekdays 16:30 Review changes` | Remind me Monday through Friday at 16:30. |
| `fly backup 1d Aurora` | Copy the local project folder `Aurora` every 24 hours. Omit the path to use the current project. |

Use whole numbers with `s`, `m`, `h`, `d` or `w` for seconds, minutes, hours, days or weeks. One-time delays start at 5 seconds and repeating intervals at 1 minute. The maximum is 365 days. Keep reminder text and backup paths to 72 characters each. Use 24-hour `HH:MM` for daily and weekday reminders. The [clock](boot.py) uses the local UTC offset sampled at boot. After a change of time zone or daylight saving time, restart the guest and review the next deadline.

There are **eight task slots**. Use `fly agenda` to check the numbers. `+` means scheduled, `*` due, `-` paused, `x` completed and `!` a backup needs attention. Replace `1` below with the number shown.

| Command | Result |
|---|---|
| `fly agenda 1` | Shows the full description, schedule and run count. |
| `fly done 1` | Acknowledges a reminder. A repeating reminder advances to the next occurrence. Using this early skips the upcoming occurrence. |
| `fly pause 1` and `fly resume 1` | Suspend and continue a task. |
| `fly run 1` | Makes a scheduled reminder due now or starts a scheduled backup immediately. |
| `fly cancel 1` | Frees the slot, including for a completed task. Existing copies stay on disk. |

The [scheduler](agent/fly_plan.rs) runs while the guest desktop or console waits for input. A long-running operation can delay it. It cannot wake a powered-off machine. After a restart, several missed occurrences of the same task count as one. Reminders show text and never run shell commands.

### Local copies

For an existing file or folder such as `Aurora/Plan.txt` or `Aurora`, schedule one backup at a time. The source can include at most 32 entries and 8 MiB in total. The applications folder `Programme` is excluded. If you select a project several times, Lumafly may suggest a daily backup. You decide whether to schedule it.

Each task creates up to four copies with available names starting at `Fly-001`. They share the original disk and passphrase. Keep an independent backup elsewhere. If the task stops with `!`, check the original path, free space and existing copies before resuming. A file recreated under the same name needs a new schedule.

## Deutsch

Lumafly merkt sich ausgewählte Informationen, öffnet zuletzt verwendete Projekte und verwaltet Erinnerungen und lokale Sicherungen. Gedächtnis und Zeitplan liegen auf dem entsperrten, verschlüsselten [LumaFS-Laufwerk](LumaFS.md).

### Eine Erinnerung ausprobieren

- **Desktop** · Öffne mit **F5** die Luma-App. Wähle **Lumafly** oder drücke **Strg+T**. Klicke unter **Aufgaben** auf **+ Erinnerung**. Gib `Plan.txt lesen` ein, stelle `1m` ein und wähle **Speichern**. Sobald die Erinnerung fällig ist, öffne den Eintrag und klicke auf **Erledigt**.
- **Terminal** · Starte im Verzeichnis `Kernel` den Befehl `sh Start.command`. Gib bei `Luma >` zuerst `lang de` und dann `fly in 1m Plan.txt lesen` ein. Mit `fly plan` siehst du die Nummer der Aufgabe. Für Nummer 1 bestätigst du die Erinnerung mit `fly erledigt 1`.

Du kannst die Befehle auch in der Luma-App eingeben. `fly` zeigt die Übersicht, `fly hilfe` einige Beispiele. Die englischen `fly`-Befehle funktionieren in [allen sechs Sprachen](locales/README.de.md). Jede Eingabe darf bis zu 128 druckbare ASCII-Zeichen enthalten.

Auch ganze Sätze funktionieren. Die folgenden Formulierungen erkennt Lumafly lokal anhand fester Satzmuster.

- `Lumafly, erinnere mich in 20 Minuten an den Einkauf`
- `Erinnere mich jeden Tag um 17:00 an die Notizen`
- `Erinnere mich werktags um 09:00 an die Teamrunde`
- `Was steht heute an?`

Die Tagesübersicht erreichst du auch mit `fly heute`. Sie zeigt zuerst fällige Erinnerungen und angehaltene Sicherungen, die du prüfen solltest. Danach folgen die übrigen Termine des Tages in zeitlicher Reihenfolge. Die Kurzansicht `fly` nennt dir eine fällige Aufgabe oder den nächsten Termin des Tages.

![Aufgaben in Lumafly](../Desktop/Lumafly.png)

### Was sich Lumafly merkt

**Das automatische Gedächtnis ist anfangs eingeschaltet.** Lumafly merkt sich die vier zuletzt in Luma ausgewählten Projekte im Stammverzeichnis. Beim Start wählt es das letzte Projekt wieder aus, sofern Name und Identität noch stimmen. Suchtreffer und Lesepositionen gelten nur für die laufende Sitzung. Mit `mein Name ist Alex` speicherst du `Alex` unter `name`. Mit `wer bin ich?` fragst du den Namen ab.

Prüfe die Einstellung mit `fly auto` oder öffne **Gedächtnis → Automatisch merken**. Auf dem Desktop bestätigst du das Löschen des Projektverlaufs. Eingegebene Befehle wirken sofort. Um selbst etwas zu speichern, wähle **Gedächtnis → + Merken** oder gib einen Befehl ein.

| Eingabe | Wirkung |
|---|---|
| `fly merke Editor Notizen` | Speichert den Wert oder aktualisiert den vorhandenen Eintrag. |
| `fly wissen Editor` | Zeigt den Wert. Auch `was ist mein Editor?` funktioniert. |
| `fly wissen` und `fly wissen 2` | Zeigen die erste und zweite Seite der Einträge. |
| `fly suche Notizen` | Durchsucht Begriffe und Werte. Mit `fly suche #2 Notizen` liest du die nächsten zwei Treffer. |
| `fly projekt` und `fly projekt 1` | Listen die letzten Projekte auf und wählen das Projekt mit Nummer 1 aus. |
| `fly vergiss Editor` | Entfernt einen einzelnen Eintrag. |
| `fly auto aus` | Löscht den Projektverlauf und beendet das automatische Speichern von Projekten und Namen. Vorhandene Fakten bleiben erhalten. Du kannst weiterhin selbst Einträge anlegen. |
| `fly auto an` | Schaltet das automatische Gedächtnis für künftige Eingaben wieder ein. |
| `fly vergiss alles` | Löscht gespeicherte Fakten, Projektverlauf und aktive Projektauswahl. Dateien, Aufgaben und die Einstellung für das automatische Gedächtnis bleiben erhalten. |

![Gespeicherte Einträge in Lumafly](../Desktop/Lumafly-Gedaechtnis.png)

Pro Laufwerk gibt es **16 Speicherplätze für Fakten**. Ein Begriff beginnt mit einem Buchstaben und umfasst bis zu 16 Buchstaben, Ziffern, Bindestriche oder Unterstriche. `all` und seine Übersetzungen sind reserviert. Der Wert darf bis zu 80 Zeichen lang sein.

Jeder mit Zugriff auf das entsperrte Laufwerk kann die Einträge sehen. Gib keine Geheimnisse ein. Im Terminalverlauf des Hosts und in älteren verschlüsselten Abbildern können gelöschte Einträge weiterhin vorhanden sein.

Lumafly verarbeitet direkte Eingaben. Es speichert keine beiläufigen Gesprächsinhalte und trainiert kein Modell. Das Gedächtnis bleibt auf dem Gerät. Der [Gedächtnisdienst](agent/lumafly.rs) behandelt gespeicherte Werte und Dateiinhalte ausschließlich als Daten.

### Wiederkehrende Aufgaben planen

Öffne **Aufgaben** und wähle **+ Routine** oder **+ Sicherung**. Im Terminal kannst du die folgenden Befehle verwenden.

| Eingabe | Zeitplan |
|---|---|
| `fly alle 2h Pause machen` | Alle zwei Stunden an eine Pause erinnern. |
| `fly taeglich 09:00 Plan.txt lesen` | Jeden Tag um 09:00 Uhr ans Lesen erinnern. |
| `fly werktags 16:30 Bericht lesen` | Montag bis Freitag um 16:30 Uhr an den Bericht erinnern. |
| `fly sichere 1d Aurora` | Den lokalen Projektordner `Aurora` alle 24 Stunden kopieren. Ohne Pfad gilt das aktive Projekt. |

Verwende eine ganze Zahl und `s`, `m`, `h`, `d` oder `w` für Sekunden, Minuten, Stunden, Tage oder Wochen. Eine einmalige Erinnerung ist ab 5 Sekunden möglich, eine Wiederholung ab 1 Minute. Die Obergrenze liegt bei 365 Tagen. Erinnerungstext und Sicherungspfad dürfen jeweils bis zu 72 Zeichen umfassen. Für feste Uhrzeiten gilt das 24-Stunden-Format `HH:MM`. Die [Uhr](boot.py) übernimmt beim Start den örtlichen Zeitunterschied zu UTC. Starte die VM nach einem Zeitzonenwechsel oder der Umstellung auf Sommer- oder Winterzeit neu und prüfe den nächsten Termin.

Es gibt **acht Aufgabenplätze**. Mit `fly plan` siehst du die Nummern. `+` bedeutet geplant, `*` fällig, `-` pausiert, `x` abgeschlossen und `!` weist auf eine zu prüfende Sicherung hin. Ersetze in den Beispielen `1` durch die angezeigte Nummer.

| Eingabe | Wirkung |
|---|---|
| `fly plan 1` | Zeigt die vollständige Beschreibung, den Zeitplan und die Zahl der Durchläufe. |
| `fly erledigt 1` | Bestätigt die Erinnerung. Bei wiederkehrenden Erinnerungen rückt der nächste Termin nach. Eine vorzeitige Bestätigung überspringt den anstehenden Termin. |
| `fly pause 1` und `fly weiter 1` | Pausieren die Aufgabe und setzen sie fort. |
| `fly jetzt 1` | Löst eine geplante Erinnerung oder Sicherung sofort aus. |
| `fly entferne 1` | Gibt den Platz frei, auch bei abgeschlossenen Aufgaben. Vorhandene Kopien bleiben erhalten. |

Die [Zeitplanung](agent/fly_plan.rs) läuft, während der Desktop oder die Konsole des Gasts auf Eingaben wartet. Längere Vorgänge können Termine verzögern. Lumafly weckt keinen ausgeschalteten Rechner. Mehrere verpasste Termine derselben Aufgabe fasst Lumafly beim nächsten Start zusammen. Erinnerungen zeigen Text an und führen keine Shell-Befehle aus.

### Lokale Kopien

Für eine vorhandene Datei oder einen Ordner wie `Aurora/Plan.txt` oder `Aurora` kannst du jeweils eine Sicherung planen. Die Quelle darf bis zu 32 Einträge und insgesamt 8 MiB umfassen. Der Ordner `Programme` ist ausgenommen. Wenn du dasselbe Projekt mehrfach auswählst, kann Lumafly eine tägliche Sicherung vorschlagen. Du entscheidest, ob du sie einplanst.

Jede Aufgabe erstellt bis zu vier Kopien unter freien Namen ab `Fly-001`. Sie liegen auf demselben Laufwerk und verwenden dieselbe Passphrase wie die Originale. Sichere wichtige Dateien zusätzlich auf einem anderen Datenträger. Hält die Aufgabe mit `!` an, prüfe vor dem Fortsetzen den ursprünglichen Pfad, den freien Speicher und die vorhandenen Kopien. Für eine unter gleichem Namen neu angelegte Datei brauchst du einen neuen Zeitplan.
