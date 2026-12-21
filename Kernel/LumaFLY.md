<img src="../Desktop/LumaFLY-Icon.png" width="96" height="96" alt="LumaFLY">

# LumaFLY

[English](#english) · [Deutsch](#deutsch)

## English

LumaFLY uses a local language model to recognize preferences and routines. It can reopen projects, schedule reminders and create local backups. Its memory and schedule travel with your unlocked, encrypted [LumaFS volume](LumaFS.md).

### Monitor programs

Open [Luma Pulse](LumaPulse.md) with **Ctrl+P** or enter `fly pulse watch` to see the highest-priority warning. LumaFLY learns typical call times locally for this session. It flags repeated slow calls, failures and timeouts. Review the warnings before using `fly pulse watch ack` to acknowledge them all. After a 500 ms user-mode timeout it can [restart a desktop window](LumaPulse.md#automatic-recovery) with its previous state. No more than two attempts per role are allowed in 60 seconds. Use `fly pulse watch off` to disable both warnings and restarts. Automatic recovery never repeats an external command.

### Create an app or automation

Open **Tasks → LumaScript** or enter `fly script` on the desktop. Choose **Create with AI** to describe a counter, countdown, status switch, reminder, report or handoff. The local model helps create editable Markdown. Apps resume at the last saved value. Use **My scripts** to open one again. Check the preview before scheduling an automation. [Build a reading tracker and a break reminder](LumaScript.md#english).

Use **Extend app** on an existing LumaScript app. For example, enter `Add a list`, review the proposed file name and choose **Create copy**. The [new window](LumaScript.md#open-a-window-and-extend-an-app) inherits the latest saved state. You can also add a form, a short note field or a counter.

### Try a reminder

- **Desktop** · Click the [hummingbird](../Desktop/LumaFLY-Icon.png) beside Luma in the dock, or press **Ctrl+T** inside Luma. In **Tasks**, select **+ Reminder**. Enter `Review Plan.md`, set the delay to `1m` and choose **Save**. When it comes due, open the row and choose **Done**.
- **Terminal** · From `Kernel`, run `sh Start.command`. At the `Luma >` prompt, type `fly in 1m Review Plan.md`. Use `fly agenda` to see the task number. If it is 1, acknowledge the reminder with `fly done 1`.

You can also type commands into Luma on the desktop. Enter `LumaFLY` or `fly` for the overview. Use `fly help` for examples. The assistant recognizes its name regardless of capitalization. The English `fly` commands work in [all six languages](locales/README.md). Requests accept up to 128 printable ASCII characters.

You can type a sentence, too. In English, try `LumaFLY, remind me in 20 minutes to call Sam`, `Remind me every day at 17:00 Review notes` or `Remind me on weekdays at 09:00 Plan the day`. Ask `What is on today?` or enter `fly today`. Open reminders and blocked backups come first, followed by today's remaining work in time order. The `fly` overview highlights a due item or the next item today. These are fixed phrases that run locally.

![Tasks in the German desktop](../Desktop/LumaFLY.png)

### Work across apps

Open **LumaFLY → Tasks → + Workflow**. Pick a project and a goal. To start from scratch, choose **Set up project**, enter `Aurora` and leave **Now** selected. LumaFLY opens Files and Notes together. In an empty plan the cursor is already under **Next steps**. Add a line such as `- [ ] Review the draft` to `Plan.md` and save it. Back under **+ Workflow**, choose **Handoff**. Use **Preview** to check the output names before running.

| Goal | What LumaFLY does |
|---|---|
| Set up project | Creates the project folder, `Material` and `Plan.md` if missing. Keeps an existing plan, including a legacy `Plan.txt` if there is no `Plan.md`. |
| Status report | Lists the current project contents, extracts open tasks with source names and line numbers and writes a new editable note. Web, a backup and a follow-up are optional. |
| Handoff | Creates the status note, turns it into a local page for Web and then copies the project with both documents. Nothing is published or sent. |

![A local handoff open in Web and Notes in the German ARM64 guest](../Desktop/LumaFLY-Uebergabe.png)

These commands work in Luma and at the terminal prompt.

```text
fly flow Aurora start
fly preview Aurora handoff
fly flow Aurora handoff ifopen 30m weekdays 09:00
fly agenda
fly open 1
```

The third command schedules a handoff for 09:00 Monday through Friday. After each run, **only if the report found open work**, LumaFLY schedules a reminder for 30 minutes later. Its text points to the new note. Use `remind 30m` for an unconditional reminder. Each reminder uses its own task slot. On the form, enable the 30-minute reminder, then choose **Only remind me if the report lists open tasks**.

- You can also say `LumaFLY, prepare a handoff for Aurora`. To select the outputs yourself, try `fly flow Aurora review web backup`. Use a root folder name of 1–15 ASCII letters, digits, hyphens or underscores. The application folder and names starting with `Fly-` or `Stand-` are reserved.
- For a report or handoff, append `in 5m`, `every 2h`, `daily 09:00` or `weekdays 09:00`. Without a time, `daily` and `weekdays` use the saved workday start at scheduling time if learning is enabled. Without a schedule, the workflow runs immediately. The preview is for immediate runs.
- Scheduled runs use the files saved at execution time. They leave the current windows and project alone. Choose **Open result** or `fly open N` to open the last result without repeating the work. On the desktop, Web uses a free tab. Busy windows with drafts stay intact. In the terminal you get the output names and the active project. Use `read Aurora/Fly-001.md` to inspect a note.
- Each schedule stops after **four successful runs**, including manual runs. `fly run N`, `fly pause N`, `fly resume N` and `fly cancel N` use the number from `fly agenda`. Removing a schedule leaves its outputs and separately listed reminders in place.

The [planner](apps/planner.rs) searches for a short path to the requested results in an isolated process. It only receives state bits and dependencies. The [kernel](agent/fly_flow.rs) checks every action and its result. File text and model replies cannot add actions. No shell, external service or network connection is involved.

The [report](agent/fly_report.rs) is a Markdown document with a checklist and source references. LumaFLY scans up to twelve files directly inside the project, with a 4 KiB limit per file. It checks `.md` first and uses remaining slots for older `.txt` files. It extracts up to six open tasks marked with `- [ ]`, `[ ]` or `TODO:`. Completed items, fenced Markdown code, subfolders and earlier generated reports are excluded. Existing scheduled results can still open their original text and HTML files. The next run creates a new Markdown report. Both output files are limited to 4 KiB. HTML treats input as text. A shortened page ends with an ellipsis. A handoff applies the [copy limits](#local-copies) to the entire project including the new documents.

LumaFLY checks for free space and uses new names. Each file has its own transaction. If a scheduled run stops with `!`, check for partial outputs before resuming it. A recreated folder with the same name needs a new schedule. If the note and web page no longer match, inspect them separately in Files.

### How LumaFLY learns

**AI learning is on by default.** If you turned off automatic memory on an older volume, it stays off. A first-person statement in Luma can save a preference or start a routine immediately. Try one line at a time in the English interface.

| What you tell Luma | What LumaFLY can do |
|---|---|
| `My favorite editor is Helix` | Save `Helix` under `editor`. Check with `fly memory editor`. |
| `I usually code in Rust` | Save `Rust` under `language`. |
| `My favorite drink is Tea` | Save `Tea` under `drink`. |
| `I start work at 08:30` | Save `08:30` under `start`. |
| `I review my inbox every day at 09:00` | Remind you daily at 09:00. Your inbox stays private. |
| `I check mail on weekdays` | Remind you Monday to Friday at your saved start time. |
| `I back up Aurora every day` | Schedule a daily local copy of the existing `Aurora` folder at your saved start time. |

Ask `What is my favorite editor?` or `When do I start work?` to recall a saved detail. These reads work with learning turned off.

A time in the sentence takes priority. If you omit it, LumaFLY looks up `start` when creating the routine. Without a valid time it asks you to provide one. For a learned backup, name one existing file or folder in the root directory. Use a single word of up to 15 characters without a dot or the reserved `Fly-` prefix. [Copy limits](#local-copies) apply.

**Reminders show text. Backups copy files.** LumaFLY can also discover a daily reminder from completed tasks.

1. Schedule three separate one-time reminders with the same text, such as `Review notes`. Keep it to 55 characters or fewer and use the same local hour and minute on three consecutive days.
2. Keep learning enabled. Mark each reminder done within an hour of its scheduled time, after it comes due and before midnight. Leave the first two completed reminders in the list.
3. When you mark the third one done, LumaFLY checks the pattern. If the model recognizes a daily routine, the third slot becomes a daily reminder. This can only create reminders. The text cannot trigger file operations or shell commands.

### Review and control learning

Open **Memory** to check **History** and **AI learning**. Look for **Learned** on automatically saved items. Type `fly learn` for the current setting or `fly why` to see the last learned entry, which model was involved and whether LumaFLY used the saved start time.

| Command | Result |
|---|---|
| `fly learn off` | Stop learning and pause learned routines. Saved facts, manual tasks and project history remain. |
| `fly learn on` | Enable learning, project history and automatic name capture. Paused routines stay paused. Resume one with `fly resume 1` using its task number. |
| `fly forget editor` | Delete the preference. If it was learned, exclude the key from future learning. |
| `fly cancel 1` | Remove task 1. If learned, exclude that routine from future learning. Existing copies remain. |
| `fly learn local` | Use only the small LumaFLY transformer for learning, even if a GGUF model handles chat. |
| `fly learn gguf` | Restore the default second opinion whenever a local GGUF model is loaded. |
| `fly learn reset` | Clear the exclusion list, which holds the eight most recent exclusions. LumaFLY can learn those items again. |

The four keys above are the same in all languages. A value you set explicitly with `fly remember` takes priority. You can always create manual entries and tasks with learning turned off.

### What gets remembered

**Automatic memory is on by default.** LumaFLY keeps the last four top-level projects you select in Luma. It resumes the last one at startup if its name and identity still match. Search results and reading positions belong to the current session. A direct introduction such as `my name is Alex` saves `Alex` under `name`. Ask `who am I?` to recall it. These examples use the English interface.

Check project history with `fly auto` or open **Memory → History**. The desktop asks for confirmation before clearing recent projects. Typed commands take effect immediately. To save a detail yourself, choose **Memory → + Remember** or use a command.

| Command | Result |
|---|---|
| `fly remember editor Notes` | Saves the value or updates the existing key. |
| `fly memory editor` | Shows the value. In English, `what is my editor?` also works. |
| `fly memory` and `fly memory 2` | Show the first and second pages of saved details. |
| `fly find Notes` | Searches keys and values. Use `fly find #2 Notes` for the next pair of matches. |
| `fly project` and `fly project 1` | List recent projects and select the project numbered 1. |
| `fly auto off` | Clears project history, stops automatic name and project capture, turns off AI learning and pauses learned routines. Existing facts remain. |
| `fly auto on` | Resumes project history and name capture. Use `fly learn on` to enable learning again. |
| `fly forget all` | Clears saved facts, recent projects and the active selection. Learned keys go on the exclusion list. Files, tasks and settings stay as they are. |

Each volume holds **up to 16 facts**. A key starts with a letter and accepts up to 16 letters, digits, hyphens or underscores. The word `all` and its translations are reserved. Values accept up to 80 characters.

Anyone using the unlocked volume can view saved details. Keep secrets out of the conversation. The host terminal may retain scrollback, and older encrypted disk images can still contain forgotten entries.

### What the model sees

The [recognizer](agent/fly_learn.rs) checks short, first-person statements against the selected language's [phrases](locales/en/fly.json). Chinese uses English input. Use one sentence of up to 72 printable ASCII characters. Preference values take one or two words. Times use `HH:MM`. Filters reject questions, quoted text and common negations or references to secrets. They cannot catch every mistake. Check entries before relying on them.

The small built-in LumaFLY transformer classifies each candidate. By default, when a [local GGUF model](llm/README.md) is loaded, it gets the candidate and a short yes/no question in a separate unprivileged process (EL0). This can be slow in QEMU. Without a clear positive answer, LumaFLY skips learning that item. The kernel checks the result and extracts values, labels and paths from your input. Files and model replies cannot issue commands.

Learning updates records on the encrypted volume. LumaFLY keeps no conversation log, sends no memories to an online service and never trains model weights on your input.

### Plan recurring work

Open **Tasks** and choose **+ Repeat** or **+ Backup**. In the console, use the following examples.

| Command | Schedule |
|---|---|
| `fly every 2h Take a break` | Remind me at two-hour intervals. |
| `fly daily 09:00 Read Plan.md` | Remind me every day at 09:00. |
| `fly weekdays 16:30 Review changes` | Remind me Monday through Friday at 16:30. |
| `fly backup 1d Aurora` | Copy the local project folder `Aurora` every 24 hours. Omit the path to use the current project. |

Use whole numbers with `s`, `m`, `h`, `d` or `w` for seconds, minutes, hours, days or weeks. One-time delays start at 5 seconds and repeating intervals at 1 minute. The maximum is 365 days. Keep reminder text and backup paths to 72 characters each. Use 24-hour `HH:MM` for daily and weekday reminders. The [clock](boot.py) uses the local UTC offset sampled at boot. After a change of time zone or daylight saving time, restart the guest and review the next deadline.

There are **eight task slots**. Use `fly agenda` to check the numbers. `+` means scheduled, `*` due, `-` paused, `x` completed and `!` a backup or workflow needs attention. Replace `1` below with the number shown.

| Command | Result |
|---|---|
| `fly agenda 1` | Shows the full description, schedule and run count. |
| `fly done 1` | Acknowledges a reminder. A repeating reminder advances to the next occurrence. Using this early skips the upcoming occurrence. |
| `fly pause 1` and `fly resume 1` | Suspend and continue a task. |
| `fly run 1` | Makes a scheduled reminder due now or starts a scheduled backup or workflow immediately. |
| `fly cancel 1` | Frees the slot, including for a completed task. Existing copies stay on disk. |

The [scheduler](agent/fly_plan.rs) runs while the guest desktop or console waits for input. A long-running operation can delay it. It cannot wake a powered-off machine. After a restart, several missed occurrences of the same task count as one. Reminders show text and never run shell commands.

### Local copies

For an existing file or folder such as `Aurora/Plan.md` or `Aurora`, schedule one backup at a time. The source can include at most 32 entries and 8 MiB in total. The applications folder `Programme` is excluded. Selecting a project several times can prompt a suggestion. The suggestion alone creates no backup.

Each task creates up to four copies with available names starting at `Fly-001`. They share the original disk and passphrase. Keep an independent backup elsewhere. If the task stops with `!`, check the original path, free space and existing copies before resuming. A file recreated under the same name needs a new schedule.

## Deutsch

LumaFLY erkennt Vorlieben und Routinen mit einem lokalen Sprachmodell. Es kann Projekte wieder öffnen, Erinnerungen planen und lokale Sicherungen erstellen. Gedächtnis und Zeitplan liegen auf dem entsperrten, verschlüsselten [LumaFS-Laufwerk](LumaFS.md).

### Programme überwachen

Öffne [Luma Pulse](LumaPulse.md#deutsch) mit **Strg+P** oder zeige die wichtigste Warnung mit `fly pulse watch` an. LumaFLY lernt während der Sitzung typische Laufzeiten und meldet wiederholt langsame Aufrufe, Fehler und Zeitüberschreitungen. Mit `fly pulse watch ack` bestätigst du alle offenen Warnungen. Überschreitet eine Desktop-App im Benutzermodus die Grenze von 500 ms, kann LumaFLY sie mit dem vorherigen Fensterzustand neu starten. In 60 Sekunden sind höchstens zwei Versuche pro Rolle erlaubt. Mit `fly pulse watch off` deaktivierst du Warnungen und automatische Neustarts. Externe Befehle werden nie automatisch wiederholt.

### Eine App oder Automatisierung erstellen

Öffne **Aufgaben → LumaScript** oder gib auf dem Desktop `fly script` ein. Wähle **Mit KI erstellen** und beschreibe eine App oder Automatisierung. Das lokale Modell hilft beim Erstellen des Markdown-Dokuments. Apps setzen beim letzten gespeicherten Stand fort. Unter **Meine Skripte** kannst du sie erneut öffnen. Bei Automatisierungen prüfst du vor dem Einplanen die Vorschau. [Einen Lesetracker und eine Pausenerinnerung erstellen](LumaScript.md#deutsch).

Wähle für eine vorhandene LumaScript-App **App erweitern**. Gib etwa `Ergaenze eine Liste` ein, prüfe die Vorschau und wähle **Kopie erstellen**. Das [neue Fenster](LumaScript.md#fenster-öffnen-und-apps-erweitern) übernimmt den gespeicherten Stand. Du kannst auch ein Formular, ein Textfeld oder einen Zähler hinzufügen.

### Eine Erinnerung ausprobieren

- **Desktop** · Klicke in der App-Leiste auf den [Kolibri](../Desktop/LumaFLY-Icon.png) neben Luma oder drücke in Luma **Strg+T**. Klicke unter **Aufgaben** auf **+ Erinnerung**. Gib `Plan.md lesen` ein, stelle `1m` ein und wähle **Speichern**. Sobald die Erinnerung fällig ist, öffne den Eintrag und klicke auf **Erledigt**.
- **Terminal** · Starte im Verzeichnis `Kernel` den Befehl `sh Start.command`. Gib bei `Luma >` zuerst `lang de` und dann `fly in 1m Plan.md lesen` ein. Mit `fly plan` siehst du die Nummer der Aufgabe. Für Nummer 1 bestätigst du die Erinnerung mit `fly erledigt 1`.

Du kannst die Befehle auch in der Luma-App eingeben. `LumaFLY` oder `fly` zeigt die Übersicht, `fly hilfe` einige Beispiele. Die Groß- und Kleinschreibung des Namens spielt keine Rolle. Die englischen `fly`-Befehle funktionieren in [allen sechs Sprachen](locales/README.de.md). Jede Eingabe darf bis zu 128 druckbare ASCII-Zeichen enthalten.

Auch ganze Sätze funktionieren. Die folgenden Formulierungen erkennt LumaFLY lokal anhand fester Satzmuster.

- `LumaFLY, erinnere mich in 20 Minuten an den Einkauf`
- `Erinnere mich jeden Tag um 17:00 an die Notizen`
- `Erinnere mich werktags um 09:00 an die Teamrunde`
- `Was steht heute an?`

Die Tagesübersicht erreichst du auch mit `fly heute`. Sie zeigt zuerst fällige Erinnerungen und angehaltene Sicherungen, die du prüfen solltest. Danach folgen die übrigen Termine des Tages in zeitlicher Reihenfolge. Die Kurzansicht `fly` nennt dir eine fällige Aufgabe oder den nächsten Termin des Tages.

![Aufgaben in LumaFLY](../Desktop/LumaFLY.png)

### App-übergreifende Abläufe

Öffne **LumaFLY → Aufgaben → + Ablauf**. Wähle **Projektstart**, gib `Aurora` ein und lass **Jetzt** ausgewählt. LumaFLY öffnet Dateien und Notizen nebeneinander. Im leeren Plan steht die Einfügemarke unter **Nächste Schritte**. Ergänze in `Plan.md` zum Beispiel die Zeile `- [ ] Entwurf lesen` und speichere sie. Öffne erneut **+ Ablauf** und wähle **Übergabe**. Mit **Vorschau** siehst du vor der Ausführung die geplanten Dateinamen.

![Projektstand mit Webansicht, Sicherung und Erinnerung im ARM64-Gast](../Desktop/LumaFLY-Ablauf.png)

| Ziel | Was LumaFLY erledigt |
|---|---|
| Projektstart | Legt den Projektordner, `Material` und `Plan.md` an, soweit sie fehlen. Ein vorhandener Plan bleibt erhalten. Fehlt `Plan.md`, nutzt LumaFLY auch einen früheren `Plan.txt`. |
| Projektstand | Listet den aktuellen Inhalt auf und schreibt offene Aufgaben mit Quelldatei und Zeilennummer in eine neue Notiz. Webansicht, Sicherung und Erinnerung sind optional. |
| Übergabe | Erstellt den Projektstand und daraus eine lokale Webseite. Danach kopiert LumaFLY das Projekt mit beiden Dokumenten auf dasselbe Laufwerk. Alles bleibt lokal. |

![Dieselbe Übergabe in Web und Notizen](../Desktop/LumaFLY-Uebergabe.png)

Die folgenden Befehle funktionieren in Luma und im Terminal bei `Luma >`.

```text
fly ablauf Aurora start
fly vorschau Aurora uebergabe
fly ablauf Aurora uebergabe fallsoffen 30m werktags 09:00
fly plan
fly oeffne 1
```

Der dritte Befehl plant die Übergabe montags bis freitags um 09:00 Uhr. **Nur wenn der Bericht offene Aufgaben enthält**, setzt LumaFLY eine Erinnerung für 30 Minuten nach dem Durchlauf. Sie verweist auf die neue Notiz. Mit `erinnere 30m` bekommst du die Erinnerung bei jedem Durchlauf. Jede Erinnerung belegt einen eigenen Aufgabenplatz. Im Formular schaltest du zuerst die Erinnerung ein. Dann kannst du **Nur bei offenen Aufgaben im Bericht erinnern** auswählen.

- Du kannst auch `LumaFLY, erstelle eine uebergabe fuer Aurora` eingeben. Mit `fly ablauf Aurora bericht web sichere` wählst du die Ergebnisse einzeln aus. Der Projektordner liegt im Stammverzeichnis. Erlaubt sind 1 bis 15 ASCII-Buchstaben, Ziffern, Bindestriche und Unterstriche. Der Programmordner und die Präfixe `Fly-` und `Stand-` sind reserviert.
- Für Bericht und Übergabe kannst du `in 5m`, `alle 2h`, `taeglich 09:00` oder `werktags 09:00` anhängen. Ohne Uhrzeit übernehmen `taeglich` und `werktags` beim Planen den gemerkten Arbeitsbeginn, wenn KI-Lernen eingeschaltet ist. Ohne Zeitplan läuft der Auftrag sofort. Die Vorschau gibt es für die sofortige Ausführung.
- Geplante Abläufe verwenden die zum Ausführungszeitpunkt gespeicherten Dateien. Fenster und aktives Projekt bleiben unverändert. **Ergebnis öffnen** oder `fly oeffne N` zeigt das letzte Ergebnis ohne erneuten Durchlauf. Auf dem Desktop nutzt Web einen freien Tab. Offene Entwürfe bleiben erhalten. Im Terminal siehst du die Dateinamen und wechselst ins Projekt. Mit `lies Aurora/Fly-001.md` kannst du die Notiz prüfen.
- Jeder Zeitplan endet nach **vier erfolgreichen Durchläufen**, einschließlich vorgezogener Ausführungen. Verwende die Nummer aus `fly plan` für `fly jetzt N`, `fly pause N`, `fly weiter N` oder `fly entferne N`. Beim Entfernen bleiben die Ergebnisse und bereits angelegte Erinnerungen erhalten.

Der [Planer](apps/planner.rs) sucht im eigenen Schutzraum einen kurzen Weg zum gewünschten Ergebnis. Er erhält nur Zustände und Abhängigkeiten. Der [Kernel](agent/fly_flow.rs) prüft jeden Schritt und sein Ergebnis. Dateitexte und Modellantworten können keine weiteren Aktionen auslösen. Der Ablauf benötigt weder Shell noch Internetzugang.

Der [Bericht](agent/fly_report.rs) ist ein Markdown-Dokument mit Checkliste und Quellenangaben. LumaFLY prüft bis zu zwölf Dateien direkt im Projekt mit jeweils höchstens 4 KiB. Zuerst kommen `.md`-Dateien zum Zug, danach ältere `.txt`-Dateien, soweit noch Platz ist. Bis zu sechs offene Aufgaben mit `- [ ]`, `[ ]` oder `TODO:` werden übernommen. Abgehakte Aufgaben, durch Backticks oder Tilden abgegrenzte Codeblöcke in Markdown, Unterordner und frühere Berichte bleiben außen vor. Gespeicherte Ergebnisse älterer Abläufe lassen sich weiterhin öffnen. Der nächste Lauf legt einen neuen Markdown-Bericht an. Notiz und Webseite fassen je 4 KiB. Web zeigt die übernommenen Inhalte als Text. Bei Platzmangel endet die Seite mit Auslassungspunkten. Für die Sicherung gelten die [Grenzen für lokale Kopien](#lokale-kopien) einschließlich beider neuer Dokumente.

LumaFLY prüft den Platzbedarf und wählt freie Namen. Das Dateisystem speichert jedes Ergebnis einzeln. Hält ein geplanter Ablauf mit `!` an, prüfe vor dem Fortsetzen, welche Ergebnisse bereits vorliegen. Für einen neu angelegten Ordner gleichen Namens brauchst du einen neuen Zeitplan. Wenn Notiz und Webseite nicht mehr zusammenpassen, kannst du sie in Dateien einzeln öffnen.

### Wie LumaFLY lernt

**KI-Lernen ist standardmäßig eingeschaltet.** Hattest du das automatische Merken auf einem älteren Laufwerk ausgeschaltet, bleibt es aus. Schon ein Satz über deine Gewohnheiten kann einen Eintrag speichern oder eine Routine starten. Probiere die Beispiele einzeln in der deutschen Oberfläche aus.

| Deine Eingabe in Luma | Was LumaFLY damit machen kann |
|---|---|
| `Mein Lieblingseditor ist Helix` | `Helix` unter `editor` speichern. Mit `fly wissen editor` prüfst du den Eintrag. |
| `Ich programmiere am liebsten in Rust` | `Rust` unter `language` speichern. |
| `Mein Lieblingsgetraenk ist Kaffee` | `Kaffee` unter `drink` speichern. |
| `Mein Arbeitstag beginnt um 08:30` | `08:30` unter `start` speichern. |
| `Ich lese jeden Tag um 09:00 meine Mails` | Dich täglich um 09:00 Uhr erinnern. Dein Postfach bleibt privat. |
| `Ich pruefe werktags die Tickets` | Dich montags bis freitags zu deinem gespeicherten Arbeitsbeginn erinnern. |
| `Ich sichere jeden Tag Aurora` | Den vorhandenen Ordner `Aurora` täglich zu deinem gespeicherten Arbeitsbeginn lokal kopieren. |

Mit `Welchen Editor benutze ich?` oder `Wann beginnt mein Arbeitstag?` fragst du gespeicherte Angaben ab. Das funktioniert auch bei ausgeschaltetem Lernen.

Eine ausdrücklich genannte Uhrzeit hat Vorrang. Fehlt sie, verwendet LumaFLY beim Planen den Wert von `start`. Ist dort keine gültige Uhrzeit hinterlegt, bittet es dich um eine Angabe. Für eine automatisch erkannte Sicherung musst du eine vorhandene Datei oder einen Ordner im Stammverzeichnis ausdrücklich nennen. Verwende ein Wort mit höchstens 15 Zeichen ohne Punkt und ohne das reservierte Präfix `Fly-`. Es gelten die [Grenzen für lokale Kopien](#lokale-kopien).

**Erinnerungen zeigen Text an. Sicherungen kopieren Dateien.** Auch aus erledigten Aufgaben kann LumaFLY eine tägliche Erinnerung ableiten.

1. Plane drei einzelne Erinnerungen mit demselben Text, etwa `Tickets pruefen`. Verwende höchstens 55 Zeichen. Wähle an drei aufeinanderfolgenden Tagen dieselbe Ortszeit, auf die Minute genau.
2. Lass das Lernen eingeschaltet. Bestätige jede Erinnerung nach ihrer Fälligkeit innerhalb einer Stunde und noch vor Mitternacht. Lass die ersten beiden erledigten Erinnerungen in der Liste stehen.
3. Sobald du die dritte Erinnerung bestätigst, prüft LumaFLY das Muster. Erkennt das Modell eine tägliche Routine, wird aus dem dritten Eintrag eine tägliche Erinnerung. Auf diesem Weg entstehen ausschließlich Erinnerungen. Der Text kann weder eine Dateioperation noch einen Shell-Befehl auslösen.

### Lernen prüfen und steuern

Unter **Gedächtnis** findest du die Schalter **Verlauf** und **KI-Lernen**. Automatisch gespeicherte Einträge tragen den Hinweis **Lokal erkannt**. `fly lernen` zeigt die Einstellung an. Mit `fly warum` siehst du den zuletzt erkannten Eintrag, die beteiligten Modelle und gegebenenfalls den Hinweis auf deinen gespeicherten Arbeitsbeginn.

| Eingabe | Wirkung |
|---|---|
| `fly lernen aus` | Beendet das Lernen und pausiert erkannte Routinen. Gespeicherte Fakten, selbst angelegte Aufgaben und Projektverlauf bleiben erhalten. |
| `fly lernen an` | Aktiviert das Lernen, den Projektverlauf und das Merken deines Namens. Pausierte Aufgaben bleiben angehalten. Mit `fly weiter 1` setzt du Aufgabe 1 fort. |
| `fly vergiss editor` | Löscht die Vorliebe. Bei einem automatisch erkannten Eintrag wird der Begriff künftig vom Lernen ausgenommen. |
| `fly entferne 1` | Entfernt Aufgabe 1. Hat LumaFLY die Routine erkannt, nimmt es sie künftig vom Lernen aus. Vorhandene Kopien bleiben erhalten. |
| `fly lernen local` | Schaltet beim Lernen auf das kleine LumaFLY-Modell um. Der Chat nutzt weiterhin das geladene GGUF-Modell. |
| `fly lernen gguf` | Holt beim Lernen wieder eine zweite Einschätzung ein, falls ein GGUF-Modell geladen ist. Das ist die Voreinstellung. |
| `fly lernen zuruecksetzen` | Leert die Liste, die bis zu acht der letzten Ausnahmen speichert. LumaFLY kann diese Einträge wieder lernen. |

Die vier Begriffe für Vorlieben und Arbeitsbeginn sind in allen Sprachen gleich. Ein Wert, den du mit `fly merke` selbst speicherst, hat Vorrang. Eigene Einträge und Aufgaben kannst du auch bei ausgeschaltetem Lernen anlegen.

### Was sich LumaFLY merkt

**Das automatische Gedächtnis ist anfangs eingeschaltet.** LumaFLY merkt sich die vier zuletzt in Luma ausgewählten Projekte im Stammverzeichnis. Beim Start wählt es das letzte Projekt wieder aus, sofern Name und Identität noch stimmen. Suchtreffer und Lesepositionen gelten nur für die laufende Sitzung. Mit `mein Name ist Alex` speicherst du `Alex` unter `name`. Mit `wer bin ich?` fragst du den Namen ab.

Prüfe den Projektverlauf mit `fly auto` oder öffne **Gedächtnis → Verlauf**. Auf dem Desktop bestätigst du das Löschen des Projektverlaufs. Eingegebene Befehle wirken sofort. Um selbst etwas zu speichern, wähle **Gedächtnis → + Merken** oder gib einen Befehl ein.

| Eingabe | Wirkung |
|---|---|
| `fly merke Editor Notizen` | Speichert den Wert oder aktualisiert den vorhandenen Eintrag. |
| `fly wissen Editor` | Zeigt den Wert. Auch `was ist mein Editor?` funktioniert. |
| `fly wissen` und `fly wissen 2` | Zeigen die erste und zweite Seite der Einträge. |
| `fly suche Notizen` | Durchsucht Begriffe und Werte. Mit `fly suche #2 Notizen` liest du die nächsten zwei Treffer. |
| `fly projekt` und `fly projekt 1` | Listen die letzten Projekte auf und wählen das Projekt mit Nummer 1 aus. |
| `fly auto aus` | Löscht den Projektverlauf, beendet das automatische Speichern von Projekten und Namen und schaltet das KI-Lernen aus. Erkannte Routinen pausieren. Gespeicherte Fakten bleiben erhalten. |
| `fly auto an` | Aktiviert den Projektverlauf und das Merken deines Namens. Das KI-Lernen schaltest du mit `fly lernen an` wieder ein. |
| `fly vergiss alles` | Löscht gespeicherte Fakten, Projektverlauf und aktive Projektauswahl. Erkannte Begriffe kommen auf die Ausnahmeliste. Dateien, Aufgaben und Einstellungen bleiben erhalten. |

![Gespeicherte Einträge in LumaFLY](../Desktop/LumaFLY-Gedaechtnis.png)

Pro Laufwerk gibt es **16 Speicherplätze für Fakten**. Ein Begriff beginnt mit einem Buchstaben und umfasst bis zu 16 Buchstaben, Ziffern, Bindestriche oder Unterstriche. `all` und seine Übersetzungen sind reserviert. Der Wert darf bis zu 80 Zeichen lang sein.

Jeder mit Zugriff auf das entsperrte Laufwerk kann die Einträge sehen. Gib keine Geheimnisse ein. Im Terminalverlauf des Hosts und in älteren verschlüsselten Abbildern können gelöschte Einträge weiterhin vorhanden sein.

### Was das Modell sieht

Die [Erkennung](agent/fly_learn.rs) prüft kurze Aussagen in der Ich-Form anhand der [Formulierungen](locales/de/fly.json) der gewählten Sprache. In der chinesischen Oberfläche erfolgt die Eingabe auf Englisch. Verwende einen Satz mit höchstens 72 druckbaren ASCII-Zeichen, für Umlaute etwa `ue` statt `ü`. Vorlieben dürfen aus einem oder zwei Wörtern bestehen. Für die Uhrzeit gilt `HH:MM`. Filter weisen Fragen, Zitate, verbreitete Verneinungen und bestimmte Hinweise auf Zugangsdaten zurück. Dabei sind Fehler möglich. Prüfe deshalb, was LumaFLY gespeichert hat.

Das kleine eingebaute Sprachmodell von LumaFLY ordnet die Eingabe einer Kategorie zu. Ein beim Start geladenes [lokales GGUF-Modell](llm/README.md) erhält standardmäßig die Angabe und eine kurze Ja-Nein-Frage in einem eigenen unprivilegierten Prozess (EL0). Das kann in QEMU dauern. Ohne eindeutige Zustimmung des GGUF-Modells speichert LumaFLY den erkannten Eintrag nicht. Der Kernel prüft das Ergebnis und entnimmt Werte, Aufgabentexte und Pfade deiner Eingabe. Dateien und Modellantworten können keine Befehle erteilen.

Beim Lernen aktualisiert LumaFLY Einträge auf dem verschlüsselten Laufwerk. Es protokolliert keine Gespräche, sendet keine Erinnerungen an einen Onlinedienst und trainiert die Modelle nicht mit deinen Eingaben.

### Wiederkehrende Aufgaben planen

Öffne **Aufgaben** und wähle **+ Routine** oder **+ Sicherung**. Im Terminal kannst du die folgenden Befehle verwenden.

| Eingabe | Zeitplan |
|---|---|
| `fly alle 2h Pause machen` | Alle zwei Stunden an eine Pause erinnern. |
| `fly taeglich 09:00 Plan.md lesen` | Jeden Tag um 09:00 Uhr ans Lesen erinnern. |
| `fly werktags 16:30 Bericht lesen` | Montag bis Freitag um 16:30 Uhr an den Bericht erinnern. |
| `fly sichere 1d Aurora` | Den lokalen Projektordner `Aurora` alle 24 Stunden kopieren. Ohne Pfad gilt das aktive Projekt. |

Verwende eine ganze Zahl und `s`, `m`, `h`, `d` oder `w` für Sekunden, Minuten, Stunden, Tage oder Wochen. Eine einmalige Erinnerung ist ab 5 Sekunden möglich, eine Wiederholung ab 1 Minute. Die Obergrenze liegt bei 365 Tagen. Erinnerungstext und Sicherungspfad dürfen jeweils bis zu 72 Zeichen umfassen. Für feste Uhrzeiten gilt das 24-Stunden-Format `HH:MM`. Die [Uhr](boot.py) übernimmt beim Start den örtlichen Zeitunterschied zu UTC. Starte die VM nach einem Zeitzonenwechsel oder der Umstellung auf Sommer- oder Winterzeit neu und prüfe den nächsten Termin.

Es gibt **acht Aufgabenplätze**. Mit `fly plan` siehst du die Nummern. `+` bedeutet geplant, `*` fällig, `-` pausiert, `x` abgeschlossen und `!` weist auf eine zu prüfende Sicherung oder einen angehaltenen Ablauf hin. Ersetze in den Beispielen `1` durch die angezeigte Nummer.

| Eingabe | Wirkung |
|---|---|
| `fly plan 1` | Zeigt die vollständige Beschreibung, den Zeitplan und die Zahl der Durchläufe. |
| `fly erledigt 1` | Bestätigt die Erinnerung. Bei wiederkehrenden Erinnerungen rückt der nächste Termin nach. Eine vorzeitige Bestätigung überspringt den anstehenden Termin. |
| `fly pause 1` und `fly weiter 1` | Pausieren die Aufgabe und setzen sie fort. |
| `fly jetzt 1` | Startet eine geplante Erinnerung, Sicherung oder einen Ablauf sofort. |
| `fly entferne 1` | Gibt den Platz frei, auch bei abgeschlossenen Aufgaben. Vorhandene Kopien bleiben erhalten. |

Die [Zeitplanung](agent/fly_plan.rs) läuft, während der Desktop oder die Konsole des Gasts auf Eingaben wartet. Längere Vorgänge können Termine verzögern. LumaFLY weckt keinen ausgeschalteten Rechner. Mehrere verpasste Termine derselben Aufgabe fasst LumaFLY beim nächsten Start zusammen. Erinnerungen zeigen Text an und führen keine Shell-Befehle aus.

### Lokale Kopien

Für eine vorhandene Datei oder einen Ordner wie `Aurora/Plan.md` oder `Aurora` kannst du jeweils eine Sicherung planen. Die Quelle darf bis zu 32 Einträge und insgesamt 8 MiB umfassen. Der Ordner `Programme` ist ausgenommen. Wenn du dasselbe Projekt mehrfach auswählst, kann LumaFLY eine tägliche Sicherung vorschlagen. Der Vorschlag allein löst keine Kopie aus.

Jede Aufgabe erstellt bis zu vier Kopien unter freien Namen ab `Fly-001`. Sie liegen auf demselben Laufwerk und verwenden dieselbe Passphrase wie die Originale. Sichere wichtige Dateien zusätzlich auf einem anderen Datenträger. Hält die Aufgabe mit `!` an, prüfe vor dem Fortsetzen den ursprünglichen Pfad, den freien Speicher und die vorhandenen Kopien. Für eine unter gleichem Namen neu angelegte Datei brauchst du einen neuen Zeitplan.
