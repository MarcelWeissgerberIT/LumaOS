[English](#english) · [Deutsch](#deutsch)

# LumaScript

## English

Use a Markdown note to build a small interactive app or schedule a local task. LumaFLY generates editable source from templates and a few sentence patterns. This works offline without model weights. Free-form code generation is outside this version.

### Try it

1. Open the hummingbird in the dock, then **Tasks → LumaScript**. Choose **Counter**, enter `Pages` and a step of `10`, then click **Create**. In English you can also type `LumaFLY, create a counter Pages 10` in Luma.
2. Choose **Edit source**. In Notes change `when n >= 100` to `when n >= 30`, keeping the message. Save with **Ctrl+S** and open `Pages` again in LumaScript. Press **+10** three times. The condition now displays your message.
3. For a reminder, choose **Reminder**, name it `Stretch`, enter `25` minutes and click **Create**. Check the [preview](../Desktop/LumaScript-Zeitplan.png) and choose **Schedule** to activate it. Manage it in **Tasks**.

[My scripts](../Desktop/LumaScript-Studio.png) lists valid scripts from the root of your unlocked LumaFS volume, six per page. Open a file by name to diagnose invalid source. The file persists across reboots. One app runs at a time inside LumaFLY. Opening another app or preview replaces the session. Reloading or restarting resets the app value.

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
| `fly script run Pages` | Start the app from its initial value or show an automation preview. |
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

An app declares a title, one typed value, one display, an optional message condition and one to three uniquely named buttons, in that order. State names match `[A-Za-z_][A-Za-z0-9_]{0,11}`. Use double quotes for captions (1–32 UTF-8 bytes) and text values (1–24 bytes). Strings have no escape syntax. A button can only update the declared value.

| Type | Initial value | Condition | Button actions |
|---|---|---|---|
| `Int` | Decimal 0–999999 | `when pages >= 30 "Done"` | `add`, `sub`, `set`. Going out of range preserves the old value. |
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

### Einen Lesetracker bauen

1. Klicke auf den Kolibri und öffne **Aufgaben → LumaScript**. Wähle im [Studio](../Desktop/LumaScript-Studio.png) **Zähler**, gib `Seiten` als Dateinamen und `10` als Schrittweite ein. Klicke auf **Erstellen**. Im deutschen Luma-Chat geht auch `LumaFLY, erstelle einen Zaehler Seiten 10`.
2. Öffne **Quelltext**. Ändere in Notizen die Schwelle von `when n >= 100` auf `when n >= 30`. Passe die Meldung in Anführungszeichen an. Speichere mit **Strg+S** und öffne `Seiten` wieder in LumaScript.
3. Klicke dreimal auf **+10**. Bei 30 erscheint die Meldung. Mit **1** bis **3** kannst du die Schaltflächen auch über die Tastatur bedienen.

![Lesetracker und Markdown-Quelltext nebeneinander](../Desktop/LumaScript.png)

Das fertige Beispiel [Lesetag.md](scripts/Lesetag.md) enthält zusätzlich einen Knopf zum Zurücksetzen. Für eine Statusanzeige probiere `LumaFLY, erstelle eine Statusanzeige Arbeit` oder öffne das Beispiel [Desk.md](scripts/Desk.md). LumaFLY nutzt feste Satzmuster und Vorlagen. Das funktioniert lokal und ohne geladenes Modell. Eine freie Beschreibung beliebiger Apps kann es bisher nicht in Code übersetzen.

Unter **Meine Skripte** findest du gültige Skripte im Stammverzeichnis des entsperrten LumaFS-Laufwerks. Du kannst einen fehlerhaften Entwurf über den Dateinamen und **Quelltext** öffnen. Die Markdown-Datei bleibt gespeichert. LumaFLY hält jeweils eine App oder Vorschau offen. Beim erneuten Laden oder Neustart beginnt die App wieder mit ihrem Anfangswert.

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

- Eine App hat einen Titel, eine Zustandsvariable mit sichtbarem Typ, eine Anzeige, optional eine Bedingung sowie ein bis drei Schaltflächen. Für `Int` sind 0 bis 999999, der Vergleich `>=` und die Aktionen `add`, `sub`, `set` erlaubt. Für `Text` gelten bis zu 24 UTF-8-Byte in doppelten Anführungszeichen, der Vergleich `==` und die Aktion `set`. Beschriftungen dürfen bis zu 32 UTF-8-Byte lang sein.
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
```
