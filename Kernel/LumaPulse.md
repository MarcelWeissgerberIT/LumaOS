# Luma Pulse

[Deutsch](#deutsch) · [Commands](#commands) · [What the numbers mean](#what-the-numbers-mean) · [Tests](#tests)

Press **Ctrl+P** on the desktop or open **F3 → Luma Pulse**. The first direct launch opens a wide, centered view. Resize it or press **F11** for more room. **↑ / ↓** and the arrow buttons change pages. A visible tab updates about once a second. Hiding it stops the timed redraws.

![Luma Pulse in the ARM64 guest after a local model request](../Desktop/LumaPulse.png)

## History and details

**History** (**H**) draws the [last 60 complete intervals](pulse_history.rs) in memory, oldest first. The first point appears after one sample. The [renderer](pulse_plot.rs) spaces points by elapsed guest time. Each chart has its own vertical scale. Read the percentages to compare workloads across charts. The top right value is the latest interval. Wide windows also show the highest value in view. **Details** (**D**) switches to four core meters, decoder statistics and the LumaFLY watcher.

| Chart | Measurement per interval |
|---|---|
| CPU | Busy time across all four guest cores divided by their combined capacity. One fully busy core contributes 25%. |
| RAM pool | Highest simultaneous occupancy of the 126 MiB kernel frame pool. A short allocation still counts after it is freed. The graph zooms in on the observed range, at least 0.1 percentage points above its lower bound when the peak permits. |
| AI | CPU time charged to the local decoder and intent classifier divided by total four-core capacity. This is part of the CPU curve. It excludes GPU, NPU and remote services. |

## Managing a desktop app

1. Select a row by clicking it or pressing **1–8** on the current page. Notes, Help, Files, Luma, Web and the two LumaScript windows support manual control. System hosts Pulse and stays protected. Short-lived workers and completed commands are read-only.
2. Choose **End process** (**S**) or **Restart** (**R**). Check the app name and instance number in the [confirmation dialog](../Desktop/LumaPulse-Action.png). Press **Enter** within ten seconds to confirm, or **C** to cancel. Losing focus or leaving the tab cancels the request. The [window manager](desktop/control.rs) checks the selected role, serial and current permissions again before acting.
3. Ending releases private pages and discards temporary window contents. Save or finish pending edits first. Pulse blocks ending a window with a reported draft or an open Files or Luma dialog. Stopping Luma closes its conversation and Studio session. Background schedules and saved memories survive.
4. Restarting a running app creates a fresh address space, restores the window state and requests a redraw. To reopen a stopped app, select its row and choose **Start** (**R**). A stopped script can return while its slot and saved source revision still match. Manual actions remain available with the watcher off and do not spend automatic recovery attempts.

## Commands

Type these at the **Luma >** prompt. On the desktop, type `pulse` in Luma to bring the System tab forward. Both interfaces also accept `fly pulse` or `lumafly pulse` as the prefix.

| Command | Result |
|---|---|
| `pulse` | Overview of the frame pool, resident programs, AI runs and watcher |
| `pulse live` | Refresh the terminal once a second. Leave with **Q**, **Esc** or **Ctrl+C** if forwarded by the host. |
| `pulse history` | Print CPU, RAM pool and AI traces, one character per interval, plus current and peak values |
| `pulse run APP [args]` | Start an installed ARM64 program under direct terminal control |
| `pulse processes` | List observed program roles, including recently ended instances |
| `pulse process 9` | Show the last planner instance and cumulative counters for role 9 |
| `pulse cpu` | Busy percentage for each of the four guest cores, sample duration and recovery totals |
| `pulse memory` | Check allocated private frames and available frame pool space |
| `pulse ai` | Inspect the most recent decoder run and session totals |
| `pulse watch` | Inspect the highest-priority outstanding LumaFLY warning |
| `pulse watch ack` | Acknowledge all pending warnings |
| `pulse watch off` | Disable alerts and automatic recovery, clear baselines and pending incidents |
| `pulse watch on` | Resume monitoring and automatic recovery with fresh timing baselines |
| `pulse help` | List commands |

For a quick check, enter `status`, then `ask Kernel`, then `pulse live`. The console initially has no desktop programs. It lists the planner and decoder once they have run. The terminal also reports due reminders and the LumaDB maintenance phase and scan progress when the database is mounted. Jobs and compaction keep receiving turns in the live view. A command in a document, generated answer or remembered value cannot change the watcher.

### Terminal controls

From the Luma terminal, try `pulse run summe 17 25` after installing the example. For a running foreground program, **Ctrl+X** ends it. **Ctrl+R** ends it and asks to run the same command again. Press **R** within ten seconds to confirm. Any other key or a timeout leaves it stopped. A new run reloads the package with fresh private memory and the existing time limit. Previously completed side effects can occur again.

These keys apply only during `pulse run` and require the host to forward them. Batch runs, interactive Codex sessions, the normal Apps prompt and model output cannot trigger a supervised restart. A manual interruption counts as a call without generating a fault. An actual relaunch increments the restart counter.

## CPU measurements

[CPU accounting](pulse_cpu.rs) uses the ARM generic counter. It takes a snapshot about once a second when CPU 0 has joined the other workers. The terminal prints the actual interval as `window_us`. A dash means the first interval is incomplete. A slow synchronous call can lengthen the sample. Percentages are rounded to tenths.

- **CPU 0** measures elapsed ticks minus the kernel's timed idle and worker-wait intervals. **CPU 1–3** measure the time between taking a job and publishing completion. This includes kernel work such as database replay. Active polling consumes CPU time.
- **Process CPU** counts each entry into user mode up to the return to the kernel, including the cost of switching context. The kernel measures worker time separately for each decoder thread. Time in kernel services, waiting for terminal input or sleeping between slices is excluded from process CPU. Core totals also include kernel work, so they can be higher than the sum of the rows.
- **100% is one core**. A four-thread decoder can reach 400%. An ended role can still have a nonzero reading in its final sample. Each row sums instances of the same role in the interval. Use `pulse process 6` for the latest serial, its own `instance_cpu` share, lifetime `instance_us` and the role's cumulative CPU microseconds on cores 0–3 in `core_us`.
- **Scheduler diagnostics** are separate. At the kernel monitor enter `l` (lowercase L), then `u` for the two running PIDs' individual shares on CPU 0 since the last read. Press `p` to pause A. Press `u` twice to see A at 0% over a full paused interval. Press `c` to resume and `x` to exit.

## What the numbers mean

The [kernel recorder](pulse.rs) runs on CPU 0. [Built-in apps](program.rs), the [intent classifier](tasks/intent.rs) and [external ELF runtime](linux/runtime.rs) record actual launches, execution and release. A row is a stable **role**. The serial changes on each new instance. A role number is not a PID and cannot be used to signal a process.

| ID | Role |
|---|---|
| 1–5 | Notes, System, Help, Files, Luma including LumaFLY |
| 6 | Local language model runtime |
| 7 | Intent classifier for app suggestions |
| 9 | Agent planner |
| 10 | Web |
| 11 | External Linux-compatible ARM64 program |
| 12–13 | LumaScript windows A and B |

- **Calls, elapsed time, launches and errors** accumulate by role since startup. Elapsed time spans each dispatch, including worker synchronization or blocking operations. It is measured with the ARM counter. Use the CPU column for execution time as a share of the sample. A desktop redraw itself causes visible apps to run.
- **Activity** means a resident program ran within the last two seconds. A hidden app can stay loaded. Completed roles remain visible with zero current private frames. Failure describes the last dispatch or unsuccessful external exit. Thread count refers to the latest instance and includes the peak number of simultaneous threads for external programs.
- **Memory** counts private 4 KiB frames including stacks, translation tables and decoder scratch. `alloc_KiB` preserves the most recent allocation after release. Shared images, model weights, the external ELF backing area and separate LumaDB arenas are outside these counters. The free pool is the kernel frame allocator, only part of guest RAM.
- **AI** reports the latest embedded model, local GGUF, LumaFLY classifier or LumaScript decoder. Before the first request the display shows the configured model. The [decoder](llm/main.rs) supplies a bounded token count. [Pulse](pulse_ai.rs) measures elapsed inference time including prompt processing and reports generated tokens per second, effective worker count and matrix rows per worker. `runs`, `total`, `errors` and `empty` are session totals. An empty answer can be a normal abstention.
- **Scope** covers the interactive ARM64 kernel. The independent Apple boot image, host processes and scheduler self-tests are outside this view. The current kernel runs requests synchronously. A long inference, an external CLI or blocked device can delay both refresh and notifications. Dispatch statistics appear when execution returns. These are guest scheduling measurements. They cannot reveal the host scheduler’s physical CPU load or recover a stalled kernel or device.

## LumaFLY watcher

The [watcher](pulse_watch.rs) evaluates local timing and error counters without running a model. After eight successful samples it compares elapsed time with an exponentially weighted average. A normal sample contributes one eighth of the difference from the previous estimate. Three consecutive samples of at least four times the baseline trigger a warning, with a minimum duration of 50 ms for apps or 2 s for decoder calls. External CLI sessions can include user input and are excluded from slow-call detection. Changing the decoder profile, external package or script instance resets its baseline and streaks.

Three consecutive failures trigger an alert. A deadline or trapped dispatch is reported immediately on return. The highest severity takes precedence. Repeated reports for one incident are suppressed until recovery or escalation. Acknowledging an incident keeps that suppression in place.

Look for the LumaFLY badge, open its highlighted Pulse button or enter `fly pulse watch`. In **Details**, click the warning card or press **Enter** with no confirmation open to acknowledge all pending warnings. `pulse watch off` disables automatic recovery and warnings. Kernel deadlines and isolation checks remain active.

### Automatic recovery

A **500 ms hardware timer deadline per desktop dispatch** bounds work in user mode. When a Notes, Files, System, Help, Web, Luma or LumaScript window exceeds this deadline, the [window manager](desktop/recovery.rs) asks the LumaFLY watcher whether it may restart the program. High CPU usage, a slow sample, a normal error and a trapped instruction do not authorize a restart.

1. Before delivery, EL1 copies the window's private state to a single temporary area at `0xce100000` (up to 128 KiB). The app cannot access that area. The copy is scrubbed when the event finishes.
2. On timeout, the kernel discards any pending action, invalidates the old translations, scrubs and reuses the process's own frames, and builds a fresh address space, stack and register set. The process receives a new serial. It recovers the previous window state, including edits made before the failed event.
3. Only a passive load, reply or view notification can be redelivered. The interrupted keystroke or click is dropped. A redraw under the normal deadline must succeed. The kernel ignores any action requested by the recovery calls.
4. Two attempts are allowed per role in a rolling 60-second window. A third timeout in that window or a failed recovery blocks further automatic restarts for the role until reboot. Acknowledgment and toggling the watcher do not reset this limit. Pulse counts successful restarts, including manual restarts, as **+N** by the row when space permits. **Details** reports session totals.

The watcher never automatically repeats an external command, an inference, a planner job or a filesystem operation. A restart is local to the desktop process. It cannot undo completed writes or recover data after a power loss.

Five dedicated EL1 pages starting at `0xce010000` contain session counters and monitoring state. System receives a bounded [projection](app_abi.rs). LumaFLY receives the pending count. No command lines, prompts, model output, file names or addresses are included. There is no telemetry upload or persistent Pulse log. Restarting clears readings and enables the watcher.

## Deutsch

**Strg+P** öffnet Luma Pulse als große Übersicht. Alternativ wählst du **F3 → Luma Pulse** oder tippst `pulse` in Luma. **↑ / ↓** wechselt die Seite, **F11** die Fenstergröße. Die sichtbare Ansicht aktualisiert sich etwa einmal pro Sekunde.

### Verlauf lesen

**H** zeigt die letzten 60 abgeschlossenen Messintervalle, links das älteste. Der Abstand der Punkte folgt der verstrichenen Zeit. Die rechte Zahl zeigt den jüngsten Wert. In breiten Fenstern steht daneben der Höchstwert im sichtbaren Zeitraum. Jede Kurve passt ihre Höhe unabhängig an. Vergleiche die Prozentwerte, wenn du Kurven miteinander vergleichen möchtest.

- **CPU** zählt die Auslastung aller vier Gastkerne zusammen. Ein durchgehend beschäftigter Kern entspricht hier 25 %. In der Prozessliste zählt derselbe Kern als 100 %.
- **RAM-Pool** zeigt die höchste gleichzeitige Belegung des 126 MiB großen Seitenpools im Kernel je Intervall. So bleiben auch kurzzeitige Spitzen sichtbar. Die Kurve vergrößert den beobachteten Bereich.
- **KI** zeigt den Anteil der gesamten CPU-Kapazität, den das lokale Sprachmodell und der Klassifikator für Nutzerabsichten verwenden. Dieser Anteil steckt bereits in der CPU-Kurve. GPU, NPU und externe Dienste werden nicht erfasst.

**D** öffnet die Details mit vier Kernanzeigen, Modellgeschwindigkeit und Meldungen von LumaFLY.

### Apps beenden und neu starten

1. Klicke eine Zeile an oder wähle sie mit **1–8** auf der aktuellen Seite. Du kannst Notizen, Hilfe, Dateien, Luma, Web und beide LumaScript-Fenster steuern. System, kurzlebige Rechenaufträge und abgeschlossene Befehle sind schreibgeschützt.
2. Wähle **Beenden** (**S**) oder **Neu starten** (**R**). Prüfe App und Instanznummer im [Dialog](../Desktop/LumaPulse-Action.png). Bestätige innerhalb von zehn Sekunden mit **Enter** oder brich mit **C** ab. Ein Fokus- oder Tabwechsel verwirft die Anfrage. Der Kernel prüft die Instanz vor der Ausführung erneut.
3. **Beenden** gibt den privaten Speicher frei. Temporäre Fensterinhalte gehen verloren. Bei gemeldeten Entwürfen und offenen Dialogen von Dateien oder Luma sperrt Pulse diese Aktion. Beim Beenden von Luma schließen sich Gespräch und Studio. Gespeicherte Erinnerungen und geplante Aufgaben bleiben erhalten.
4. **Neu starten** stellt den bisherigen Fensterinhalt in einem neuen Prozess wieder her. Für eine bereits beendete App gibt es **Starten** (**R**). Ein gestopptes Skript lässt sich so lange laden, wie der Fensterplatz und die gespeicherte Fassung noch zu ihm gehören. Manuelle Neustarts funktionieren auch ohne aktiven Wächter und verbrauchen keine automatischen Versuche.

### Terminal

`pulse history` gibt den Verlauf einmalig aus. Jedes Zeichen steht für ein Messintervall. Mit `pulse run APP` startest du ein installiertes ARM64-Programm unter direkter Kontrolle. **Strg+X** beendet es. **Strg+R** beendet es ebenfalls und fragt nach einem neuen Lauf mit denselben Argumenten. Bestätige innerhalb von zehn Sekunden mit **R**. Jede andere Taste bricht ab. Bereits ausgeführte Aktionen können sich beim neuen Lauf wiederholen. Die Steuerung gilt nur für diesen Startmodus und greift nicht in Codex-Sitzungen oder Stapelaufträge ein.

Im Terminal kannst du zuerst `status` und `Was ist ein Kernel?` eingeben. Starte dann `pulse live`. Mit **Q** kehrst du zur Eingabe zurück. `pulse processes` zeigt alle bisher erfassten Programmrollen. `pulse process 9` zeigt die Details des Planers, `pulse memory` die Speicherbelegung und `pulse ai` den letzten Modellaufruf mit Tokenrate und Arbeit pro Kern.

**CPU-Werte.** `pulse cpu` zeigt die vier virtuellen Kerne und die Messdauer. Der Kernel zieht beim Hauptkern die Wartephasen im Leerlauf ab. Die weiteren Kerne messen ihre Aufträge selbst. In der Prozessspalte steht die Summe der Ausführungszeiten aller Threads im Benutzermodus, geteilt durch die Dauer des Messintervalls. 100 % entsprechen einem Kern, 400 % allen vier Kernen. Kernelarbeit kann die Kernanzeige über die Summe der Prozesswerte heben. Ein beendetes Programm bleibt für sein letztes Messintervall sichtbar.

Die Nummern in Pulse bezeichnen Programmrollen. `pulse process 6` zeigt unter `instance_cpu` und `instance_us` den Anteil und die CPU-Zeit der jüngsten Instanz. `core_us` summiert die CPU-Zeit pro Kern seit dem Start für die gesamte Rolle. Im separaten Kernelmonitor zeigen **l** und anschließend **u** die Auslastung zweier gleichzeitig laufender Prozesse mit ihren Prozessnummern. **p** pausiert den ersten, **c** setzt ihn fort und **x** beendet den Test.

Die Zeitspalten zeigen die verstrichene Aufrufdauer. **Aktiv** bedeutet, dass ein geladenes Programm in den letzten zwei Sekunden gelaufen ist. Die Speicheranzeige zählt private Seiten aus dem Kernel-Speicherpool. Modellgewichte und die separaten Datenbankbereiche sind ausgenommen. Lange synchrone Aufrufe verzögern die Aktualisierung. Die Werte beziehen sich auf den ARM64-Gast. Das eigenständige Apple-Startimage und die Auslastung des Macs liegen außerhalb dieser Messung.

**Automatischer Neustart.** Überschreitet ein Aufruf einer Desktop-App die Grenze von 500 ms, unterbricht der ARM-Timer die App. LumaFLY startet die betroffene App in einem frischen Adressraum und stellt den Zustand vor dem Hänger wieder her. Das gilt auch für beide LumaScript-Fenster. Bereits eingegebene Entwürfe bleiben erhalten. Die unterbrochene Eingabe wird verworfen. Ein Neuzeichnen prüft die neue Instanz. Ein temporäres Abbild im geschützten Arbeitsspeicher wird nach jedem Aufruf gelöscht.

LumaFLY erlaubt pro Rolle zwei Versuche innerhalb von 60 Sekunden. Ein weiterer Hänger in diesem Zeitraum oder eine fehlgeschlagene Wiederherstellung sperrt weitere automatische Versuche bis zum Systemneustart. **+N** zeigt erfolgreiche Neustarts. Hohe Auslastung allein löst keinen Neustart aus. Terminalbefehle, Modellanfragen und Schreibvorgänge werden nie automatisch wiederholt.

`pulse watch` zeigt die wichtigste Warnung und die Anzahl der Neustarts und Sperren. Ein Klick auf die Warnung, **Enter** unter **Details** ohne offenen Dialog oder `pulse watch ack` bestätigt alle offenen Meldungen. `pulse watch off` deaktiviert Warnungen und automatische Neustarts, `pulse watch on` aktiviert beides wieder. Die Zähler und Sperren bleiben dabei erhalten. Messdaten werden weder hochgeladen noch dauerhaft gespeichert.

## Tests

From `Kernel`, use the normal build toolchain and offline ARM64 QEMU guests. The runtime is freestanding Rust. The host checks use the repository's existing Python standard library tools.

```sh
sh build.sh
python3 -Bu verify.py --boot
python3 -Bu test_pulse.py
python3 -Bu test_pulse_ai.py
python3 -Bu test_pulse_control.py
python3 -Bu test_pulse_restart.py
python3 -Bu test_locales.py -v
```

[Integration checks](test_pulse.py) exercise the terminal, live refresh, reminders, real external exit statuses, deadlines, traps, acknowledgment, recovery, local model counters and the graphical view. [GGUF checks](test_pulse_ai.py) compare the console with the existing raw timer and per-worker row report using synthetic weights on one and four cores. [Manual control tests](test_pulse_control.py) check protected roles, drafts, cancellation, process replacement, released frames, script reload and reboot. [Recovery tests](test_pulse_restart.py) compile a temporary image with blocked apps and verify serial changes, preserved edits, single writes, the restart limit and checkpoint erasure. The kernel also tests CPU arithmetic and watcher thresholds and discards all test data before the user session.
