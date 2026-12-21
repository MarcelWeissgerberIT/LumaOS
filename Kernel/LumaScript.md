[English](#english) · [Deutsch](#deutsch)

# LumaScript

## English

Describe a small app or local automation in English or German. LumaFLY uses a [local language model](llm/README.md) to plan it and saves editable Markdown on your unlocked LumaFS volume.

### Create with AI

1. Open **LumaFLY → Tasks → LumaScript → Create with AI**. You can also press **F7** in the studio.
2. Enter `I want to count up to 50 points in steps of 5`. Press Enter, name the file `Score` and choose **Create**. Press **+5** twice.
3. Reopen `Score` under **My scripts**. The app resumes at 10 even after a reboot. **Edit source** opens the Markdown in Notes. **Reset progress** asks before discarding the saved value.

The studio accepts up to 99 printable ASCII characters. Use digits for numbers, `HH:MM` for local time and `ae`, `oe`, `ue`, `ss` for German characters. Give a new file name for each creation. Try these descriptions in the studio or paste the commands at the Luma prompt.

| Command | Expected result |
|---|---|
| `fly script make Water I need a water tracker, 8 glasses per day` | Counter with a goal of 8 and daily reset |
| `fly script make Rounds Make a countdown starting from 30 in steps of 5` | Decrease by 5 with a message at zero |
| `fly script make Desk Give me a status app with "Deep work" and "Lunch break"` | Two named states |
| `fly script make Walk Remind me to take a break every 25 minutes` | Reminder preview |
| `fly script make Report On weekdays at 09:00 give me a report for project Aurora` | Weekday report for an existing folder |
| `fly script make Ship Prepare a handoff for project Aurora on weekdays at 16:00` | Report, local web page and project copy |

**Review the result.** The offline planner can misunderstand a request. It generates short typed plans such as `app int add` and `automation review`. [LumaFLY](agent/script_design.rs) takes the concrete values from the request and produces a bounded script. A separate [interpreter](apps/lumascript.rs) validates that script before saving it. The model sees only the description, with no files, history or access to commands. A schedule needs your explicit approval. Choose **Schedule** or enter `fly script start Walk` after previewing `Walk`.

The built-in model supports the six program types above. Each app has one value. A countdown advances by button press. Each automation has one timer and one local action. The model cannot create arbitrary native programs. For a precise result, edit the source or use a template.

### Local models and saved progress

`fly script make` and the studio use the bundled planner even when chat uses GGUF. With a supported [GGUF file loaded at boot](llm/README.md#externes-modell-starten), try `fly script gguf Water2 I need a water tracker, 8 glasses per day`. This asks the loaded model to choose a program type using bounded decoding. The call is synchronous and may take a minute or longer in emulation. No GGUF download is needed for the default path. Saved scripts work without the model that created them.

A successful button operation saves its integer or text selection in [encrypted LumaFS metadata](LumaFS.md#app-zustände-von-lumascript). The Markdown stays unchanged. A rename keeps the value. Changed file contents or a separate copy start at the declared initial value. Exporting Markdown shares only the source. A full volume image includes progress. The console command `fly script reset Score` immediately clears the saved value.

Add `reset daily` on its own line between `state` and `show` to start fresh each local day. The next open or button press applies the reset. A missing clock preserves progress. The generated tracker uses this for explicit daily goals such as “8 glasses per day”. Remove the line for an ongoing total. This uses no task slot.

### Start from a template

1. Open the hummingbird in the dock, then **Tasks → LumaScript**. Choose **Counter**, enter `Pages` and a step of `10`, then click **Create**. In English you can also type `LumaFLY, create a counter Pages 10` in Luma.
2. Choose **Edit source**. In Notes change `when n >= 100` to `when n >= 30`, keeping the message. Save with **Ctrl+S** and open `Pages` again in LumaScript. Press **+10** three times. The condition now displays your message.
3. For a reminder, choose **Reminder**, name it `Stretch`, enter `25` minutes and click **Create**. Check the [preview](../Desktop/LumaScript-Zeitplan.png) and choose **Schedule** to activate it. Manage it in **Tasks**.

[My scripts](../Desktop/LumaScript-Studio.png) lists valid scripts from the root of your unlocked LumaFS volume, six per page. Open a file by name to diagnose invalid source. The file persists across reboots. One app runs at a time inside LumaFLY. Opening another app or preview replaces the session. Reopening a saved app restores its own progress.

### Commands

Use the Luma prompt on the desktop or in the console. The `fly script` commands work in all six languages. Use a fresh name for each example.

| Input | Result |
|---|---|
| `fly script` | Open the studio on the desktop or show console help. |
| `fly script new Pages counter 10` | Save and run a counter. The step defaults to 1 and can be 1–999. |
| `fly script new Work status` | Save and run a text app. Also try `LumaFLY, create a status app Work`. |
| `fly script new Stretch reminder 25` | Save and preview a reminder. The interval defaults to 25 minutes and can be 1–1440. |
| `fly script new Morning review Aurora` | Preview a weekday report at 09:00 for an existing project. |
| `fly script new Ship handoff Aurora` | Preview a weekday handoff at 16:00 for an existing project. |
| `fly script list` or `fly script list 2` | List up to 42 valid documents in pages. |
| `fly script edit Pages` | Open the Markdown source in Notes on the desktop. |
| `fly script check Pages.md` | Validate the document. Project availability is checked when opening a preview. |
| `fly script run Pages` | Resume the app or show an automation preview. |
| `fly script reset Pages` | Clear the saved value and open the app at its initial state. |
| `fly script press Pages 1` | Press the first button in the current app. Desktop keys **1** to **3** work too. |
| `fly script run Stretch` then `fly script start Stretch` | Preview, then activate the reviewed task. |

### Writing a script

Save a UTF-8 Markdown document of at most 4,096 bytes in the root directory. Use 1–12 ASCII letters, digits, hyphens or underscores followed by `.md`. Include exactly one top-level block tagged `lumascript` with three backticks at each end. You can add prose around it. Inside, use one statement per line, blank lines and whole-line `//` comments. Keywords and type names have fixed spelling in every language.

~~~~markdown
# Reading goal

```lumascript
app "Reading goal"
state pages: Int = 0
show "Pages read" pages
when pages >= 30 "Goal reached!"
button "+10" add pages 10
button "Reset" set pages 0
```
~~~~

An app declares a title, one typed value, an optional `reset daily`, one display, an optional message condition and one to three uniquely named buttons, in that order. State names match `[A-Za-z_][A-Za-z0-9_]{0,11}`. Use double quotes for captions (1–32 UTF-8 bytes) and text values (1–24 bytes). Strings have no escape syntax. A button can only update the declared value.

| Type | Initial value | Condition | Button actions |
|---|---|---|---|
| `Int` | Decimal 0–999999 | `when pages >= 30 "Done"` or `when left <= 0 "Done"` | `add`, `sub`, `set`. Going out of range preserves the old value. |
| `Text` | `"Available"` | `when mode == "Focus" "Back later"` | `set mode "Focus"`. Equality compares the exact bytes. |

An automation has a title, one timer and one action. See [Pause.md](scripts/Pause.md) and [Standup.md](scripts/Standup.md).

~~~~markdown
```lumascript
automation "Team handoff"
weekdays 16:00
handoff Aurora
```
~~~~

- Use `in 5m` once or `every 25m` for an interval. Units are `s`, `m`, `h`, `d` and `w`. Durations use up to six digits, start at 5 seconds for a single run or 60 seconds for repeats and end at 365 days. `daily 09:00` and `weekdays 16:00` use the guest's local time at boot.
- `remind "Stretch"` displays up to 48 printable ASCII characters. `review Aurora` creates a Markdown project report. `handoff Aurora` also creates a local web page and a project copy on the same volume. [Project names and output limits](LumaFLY.md#work-across-apps) apply.
- Reading a note, checking, listing or previewing it schedules nothing. Activation requires a current preview of the same saved revision and target directory. A changed document, replaced project or reboot requires another preview.
- Once activated, the [scheduler](LumaFLY.md#plan-recurring-work) stores the selected action and timing. Editing or deleting the source leaves that task intact. Use `fly agenda`, then `fly pause N` or `fly cancel N` with the displayed number. The eight slots are shared with other tasks. Project workflows stop after four successful runs. The guest must be running to process deadlines. Missed intervals coalesce on restart.

### Runtime and errors

A fresh [EL0 interpreter](apps/lumascript.rs) receives the document and scalar inputs. The [kernel bridge](agent/fly_script.rs) validates the [result](script_abi.rs) before displaying it or passing an approved task to LumaFLY. No source interpreter runs on the timer. Scripts have no shell, network, arbitrary file operations or loops. This is a small interpreted language for the experimental ARM64 system.

Errors include a stable code and, where applicable, the one-based line and byte column in the whole Markdown document. For example, `L03` means the type does not match, `L06` indicates an unknown state name and `L10` reports a value outside the arithmetic range. Keep user-facing text in the [language packs](locales/README.md).

## Deutsch

### Eine App beschreiben

1. Klicke auf den Kolibri und öffne **Aufgaben → LumaScript → Mit KI erstellen**. Im Studio geht das auch mit **F7**.
2. Schreibe `Ich will heute 30 Seiten lesen und pro Klick jeweils 5 Seiten erfassen.` Drücke Enter, gib `Lesetag` als Dateinamen ein und wähle **Erstellen**.
3. Nach sechs Klicks auf **+5** erscheint die Zielmeldung. Öffne **Meine Skripte → Lesetag** nach einem Neustart. Die App zeigt wieder 30 an. **Quelltext** öffnet die Markdown-Datei in Notizen.

![Freie Beschreibung des Lesetrackers](../Desktop/LumaScript-AI.png)

![Quelltext und gespeicherter Lesestand nach einem Neustart](../Desktop/LumaScript-Restore.png)

Gib im Studio bis zu 99 druckbare ASCII-Zeichen ein. Das Modell versteht kurze Beschreibungen auf Deutsch und Englisch. Schreibe Zahlen als Ziffern, Uhrzeiten als `HH:MM` und Umlaute als `ae`, `oe`, `ue` sowie ß als `ss`. Die sechs Sprachpakete ändern die Bedienoberfläche. Vorhandene Skripte behalten ihre Beschriftungen.

| Eingabe in Luma | Erwartetes Ergebnis |
|---|---|
| `LumaFLY, baue Lesen Ich will 30 Seiten lesen und pro Klick 5 Seiten hinzufuegen` | Zähler mit Ziel und Schrittweite |
| `fly script make Wasser Ich moechte jeden Tag 8 Glaeser Wasser trinken` | Tagesziel mit täglichem Neustart des Zählers |
| `fly script make Runden Zaehle von 20 herunter` | Countdown per Tastendruck |
| `fly script make Arbeit Ich brauche einen Schalter zwischen Frei und Besetzt` | Zwei wählbare Textzustände |
| `fly script make Pause Erinnere mich alle 25 Minuten ans Trinken` | Vorschau für eine wiederkehrende Erinnerung |
| `fly script make Stand Erstelle einen Bericht fuer Projekt Aurora werktags um 09:00` | Bericht für das vorhandene Projekt Aurora |

**Prüfe den Entwurf.** Das eingebettete [Sprachmodell](llm/README.md) kann die Absicht verwechseln. Es sieht nur die Beschreibung und erzeugt einen kurzen Plan. LumaFLY setzt die konkreten Werte aus deiner Eingabe ein und lässt den Entwurf vor dem Speichern in einem eigenen Prozess prüfen. Bei einer Übergabe kommt zum Bericht eine lokale Webseite und eine Projektkopie hinzu. Prüfe deshalb auch das Ziel und die Aktion vor dem Einplanen.

Das Studio und `fly script make` funktionieren offline ohne zusätzlichen Download. Mit einem [beim Start geladenen GGUF-Modell](llm/README.md#externes-modell-starten) kannst du alternativ `fly script gguf Wasser2 I need a water tracker, 8 glasses per day` verwenden. Der Aufruf kann im Emulator eine Minute oder länger dauern. Gespeicherte Skripte laufen anschließend auch ohne das GGUF-Modell.

### Den Stand behalten oder zurücksetzen

LumaScript speichert nach jeder erfolgreichen Änderung den Zahlenwert oder die ausgewählte Textoption in [LumaFS](LumaFS.md#app-zustände-von-lumascript). Das funktioniert auch für handgeschriebene Apps und Vorlagen. Beim Umbenennen bleibt der Wert erhalten. Eine Kopie oder ein geänderter Quelltext beginnt mit dem Anfangswert. Ein Markdown-Export enthält nur den Quelltext. Ein vollständiges Laufwerksabbild enthält auch die gespeicherten Zustände.

**Stand zurücksetzen** verlangt im Studio eine Bestätigung. In der Konsole setzt `fly script reset Lesetag` die App sofort zurück. Mit der optionalen Anweisung `reset daily` zwischen `state` und `show` beginnt der Zähler beim nächsten Öffnen oder Tastendruck nach Mitternacht wieder am Anfang. Dafür ist kein Aufgabenplatz nötig. Ohne gültige Uhrzeit bleibt der bisherige Stand erhalten.

Unter **Meine Skripte** findest du gültige Skripte im Stammverzeichnis des entsperrten Laufwerks. Über den Dateinamen und **Quelltext** kannst du auch einen fehlerhaften Entwurf öffnen. LumaFLY hält jeweils eine App oder Vorschau offen. In **Notizen** speicherst du Änderungen mit **Strg+S**. Als Beispiele dienen der [Lesetracker mit Zehnerschritten](scripts/Lesetag.md) und die [Statusanzeige](scripts/Desk.md).

### Eine Aufgabe einplanen

Gib `LumaFLY, erstelle eine Erinnerung Trinkpause 25` ein. Prüfe in der [Vorschau](../Desktop/LumaScript-Zeitplan.png) das Intervall und den Text. Erst **Einplanen** aktiviert die Erinnerung. Im Terminal kannst du dieselben Schritte einzeln ausführen.

```text
fly script new Trinkpause reminder 25
fly script check Trinkpause
fly script run Trinkpause
fly script start Trinkpause
fly plan
```

Zum Pausieren verwende `fly pause N`, zum Entfernen `fly entferne N` mit der Nummer aus dem Plan. Eine spätere Änderung oder Löschung der Datei lässt die eingeplante Aufgabe unverändert. Für einen neuen Zeitplan entfernst du den alten Auftrag und prüfst die neue Vorschau. Nach einer Änderung am gespeicherten Skript, dem Austausch des Projektordners oder einem Neustart ist eine neue Vorschau erforderlich.

### Sprachregeln

Die [Befehle](#commands) funktionieren in allen sechs Sprachen. Die [Syntaxbeispiele](#writing-a-script) zeigen die feste Reihenfolge. Schreibe genau einen Block mit der Kennzeichnung `lumascript` zwischen je drei Backticks in ein UTF-8-Dokument bis 4.096 Byte. Der Dateiname besteht aus 1–12 ASCII-Buchstaben, Ziffern, Bindestrichen oder Unterstrichen und der Endung `.md`. Schreibe pro Zeile eine Anweisung. Leerzeilen und eigene Kommentarzeilen mit `//` sind erlaubt.

- Eine App hat einen Titel, eine Zustandsvariable mit sichtbarem Typ, eine Anzeige, optional eine Bedingung sowie ein bis drei Schaltflächen. Für `Int` sind 0 bis 999999, die Vergleiche `>=` und `<=` sowie die Aktionen `add`, `sub`, `set` erlaubt. Für `Text` gelten bis zu 24 UTF-8-Byte in doppelten Anführungszeichen, der Vergleich `==` und die Aktion `set`. Beschriftungen dürfen bis zu 32 UTF-8-Byte lang sein.
- Eine Automatisierung enthält genau eine Zeitangabe und eine Aktion. `in 5m` gilt einmal, `every 25m` wiederholt sich. Erlaubt sind Sekunden, Minuten, Stunden, Tage oder Wochen mit `s`, `m`, `h`, `d`, `w`. Die Mindestdauer beträgt einmalig 5 Sekunden, bei Wiederholung eine Minute. Die Höchstdauer beträgt 365 Tage. `daily 09:00` gilt täglich, `weekdays 16:00` montags bis freitags nach der beim Start ermittelten Ortszeit.
- `remind "Pause"` zeigt bis zu 48 druckbare ASCII-Zeichen an. Für ein bestehendes Projekt schreibt `review Aurora` einen Markdown-Bericht. `handoff Aurora` erstellt zusätzlich eine lokale Webseite und eine Kopie auf demselben Laufwerk. Es gelten die [Grenzen für Projektabläufe](LumaFLY.md#app-übergreifende-abläufe) einschließlich vier erfolgreicher Durchläufe. Der [Zeitplaner](LumaFLY.md#wiederkehrende-aufgaben-planen) teilt acht Plätze mit anderen Aufgaben und fasst nach dem Neustart verpasste Termine zusammen.
- LumaOS prüft den Quelltext in einem eigenen kurzlebigen Prozess. Skripte haben keinen direkten Zugriff auf Shell, Netzwerk oder beliebige Dateien. Der Zeitplaner speichert nur die bestätigte Aktion mit ihrem Zeitpunkt. Bei Fehlern nennt LumaFLY einen Code und, soweit zuordenbar, Zeile und Byteposition im Markdown-Dokument. `L03` steht für einen Typfehler, `L06` für einen unbekannten Variablennamen und `L10` für eine Bereichsüberschreitung.

### Examples and tests · Beispiele und Tests

With the guest closed, run these commands from `Kernel`. Bei geschlossener VM kannst du das Beispiel aus dem Ordner `Kernel` importieren und die Konsole starten.

```sh
python3 -B launch.py --import-file scripts/Lesetag.md
python3 -B launch.py
```

At the Luma prompt · In der Luma-Konsole

```text
fly script run Lesetag
fly script press Lesetag 1
fly script press Lesetag 1
fly script press Lesetag 1
```

ARM64 guest tests · Tests im ARM64-Gast

```sh
sh build.sh
python3 -B test_lumascript.py
python3 -B test_script_desktop.py
python3 -B test_script_ai.py
python3 -B test_script_ai_desktop.py
python3 -B test_script_state.py
```
