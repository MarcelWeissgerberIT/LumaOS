# Luma Pulse

[Deutsch](#deutsch) · [Commands](#commands) · [What the numbers mean](#what-the-numbers-mean) · [Tests](#tests)

Press **Ctrl+P** anywhere on the desktop, or open **F3 → Luma Pulse**. The System window shows programs, local AI activity and LumaFLY alerts. Switch pages with **↑** and **↓** or the arrow buttons. Widen the window or press **F11** for thread counts and the most recent elapsed time. The visible tab refreshes about once a second. Hiding it stops the timed redraws.

![Luma Pulse in the ARM64 guest after a local model request](../Desktop/LumaPulse.png)

## Commands

Type these at the **Luma >** prompt. On the desktop, type `pulse` in Luma to bring the System tab forward. Both interfaces also accept `fly pulse` or `lumafly pulse` as the prefix.

| Command | Result |
|---|---|
| `pulse` | Overview of the frame pool, resident programs, AI runs and watcher |
| `pulse live` | Refresh the terminal once a second. Leave with **Q**, **Esc** or **Ctrl+C** if forwarded by the host. |
| `pulse processes` | List observed program roles, including recently ended instances |
| `pulse process 9` | Show the last planner instance and cumulative counters for role 9 |
| `pulse memory` | Check allocated private frames and available frame pool space |
| `pulse ai` | Inspect the most recent decoder run and session totals |
| `pulse watch` | Inspect the highest-priority outstanding LumaFLY warning |
| `pulse watch ack` | Acknowledge all pending warnings |
| `pulse watch off` | Disable warnings and clear baselines and pending incidents |
| `pulse watch on` | Resume monitoring with fresh baselines after disabling |
| `pulse help` | List commands |

For a quick check, enter `status`, then `ask Kernel`, then `pulse live`. The console initially has no desktop programs. It lists the planner and decoder once they have run. The terminal also reports due reminders and the LumaDB maintenance phase and scan progress when the database is mounted. Jobs and compaction keep receiving turns in the live view. A command in a document, generated answer or remembered value cannot change the watcher.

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

- **Calls, elapsed time, launches and errors** accumulate by role since startup. Elapsed time spans each dispatch, including worker synchronization or blocking operations. It is measured with the ARM counter. Pulse does not estimate CPU utilization percentages. A desktop redraw itself causes visible apps to run.
- **Activity** means a resident program ran within the last two seconds. A hidden app can stay loaded. Completed roles remain visible with zero current private frames. Failure describes the last dispatch or unsuccessful external exit. Thread count refers to the latest instance and includes the peak number of simultaneous threads for external programs.
- **Memory** counts private 4 KiB frames including stacks, translation tables and decoder scratch. `alloc_KiB` preserves the most recent allocation after release. Shared images, model weights, the external ELF backing area and separate LumaDB arenas are outside these counters. The free pool is the kernel frame allocator, only part of guest RAM.
- **AI** reports the latest embedded model, local GGUF, LumaFLY classifier or LumaScript decoder. Before the first request the display shows the configured model. The [decoder](llm/main.rs) supplies a bounded token count. [Pulse](pulse_ai.rs) measures elapsed inference time including prompt processing and reports generated tokens per second, effective worker count and matrix rows per worker. `runs`, `total`, `errors` and `empty` are session totals. An empty answer can be a normal abstention.
- **Scope** covers the interactive ARM64 kernel. The independent Apple boot image, host processes and scheduler self-tests are outside this view. The current kernel runs requests synchronously. A long inference, an external CLI or blocked device can delay both refresh and notifications. Dispatch statistics appear when execution returns. There is no independent interrupt-time hang detector.

## LumaFLY watcher

The [watcher](pulse_watch.rs) evaluates local timing and error counters without running a model. After eight successful samples it compares elapsed time with an exponentially weighted average. A normal sample contributes one eighth of the difference from the previous estimate. Three consecutive samples of at least four times the baseline trigger a warning, with a minimum duration of 50 ms for apps or 2 s for decoder calls. External CLI sessions can include user input and are excluded from slow-call detection. Changing the decoder profile, external package or script instance resets its baseline and streaks.

Three consecutive failures trigger an alert. A deadline or trapped dispatch is reported immediately on return. The highest severity takes precedence. Repeated reports for one incident are suppressed until recovery or escalation. Acknowledging an incident keeps that suppression in place.

Look for the LumaFLY badge, open its highlighted Pulse button or enter `fly pulse watch`. In System, click the warning card or press **Enter** to acknowledge all pending warnings. Pulse never restarts or terminates a program. Existing kernel deadlines and isolation checks still apply with warnings turned off.

Three dedicated EL1 pages starting at `0xce010000` contain session counters and monitoring state. System receives a bounded [projection](app_abi.rs). LumaFLY receives the pending count. No command lines, prompts, model output, file names or addresses are included. There is no telemetry upload or persistent Pulse log. Restarting clears readings and enables the watcher.

## Deutsch

**Strg+P** öffnet Luma Pulse direkt. Alternativ wählst du **F3 → Luma Pulse** oder tippst `pulse` in Luma. Mit den Pfeiltasten **↑ / ↓** wechselst du die Seite. **F11** zeigt die zusätzlichen Spalten für Threads und die letzte Laufzeit. Das sichtbare Fenster aktualisiert sich etwa einmal pro Sekunde.

Im Terminal kannst du zuerst `status` und `Was ist ein Kernel?` eingeben. Starte dann `pulse live`. Mit **Q** kehrst du zur Eingabe zurück. `pulse processes` zeigt alle bisher erfassten Programmrollen. `pulse process 9` zeigt die Details des Planers, `pulse memory` die Speicherbelegung und `pulse ai` den letzten Modellaufruf mit Tokenrate und Arbeit pro Kern.

Die Nummern stehen für wiederverwendbare Programmrollen. Aufrufe, Fehler und Gesamtzeit zählen seit dem Start. **Aktiv** bedeutet, dass ein geladenes Programm in den letzten zwei Sekunden gelaufen ist. Die Zeitwerte messen die verstrichene Dauer der Aufrufe. Die Speicheranzeige zählt private Seiten aus dem Kernel-Speicherpool. Modellgewichte und die separaten Datenbankbereiche werden dabei nicht mitgezählt. Während langer synchroner Aufrufe kann sich die Anzeige verzögern.

Der lokale LumaFLY-Wächter meldet Abstürze, Zeitüberschreitungen, drei aufeinanderfolgende Fehler oder wiederholt ungewöhnlich langsame Aufrufe. Er beendet keine Apps. `pulse watch` zeigt die wichtigste Warnung. Ein Klick auf die Warnung, **Enter** in Pulse oder `pulse watch ack` bestätigt alle offenen Meldungen. Mit `pulse watch off` und `pulse watch on` steuerst du den Wächter unabhängig von der Lernfunktion. Die Messdaten bleiben im Arbeitsspeicher. Nach einem Neustart beginnt die Messung von vorn.

## Tests

From `Kernel`, use the normal build toolchain and offline ARM64 QEMU guests. The runtime is freestanding Rust. The host checks use the repository's existing Python standard library tools.

```sh
sh build.sh
python3 -Bu verify.py --boot
python3 -Bu test_pulse.py
python3 -Bu test_pulse_ai.py
python3 -Bu test_locales.py -v
```

[Integration checks](test_pulse.py) exercise the terminal, live refresh, reminders, real external exit statuses, deadlines, traps, acknowledgment, recovery, local model counters and the graphical view. [GGUF checks](test_pulse_ai.py) compare the console with the existing raw timer and per-worker row report using synthetic weights on one and four cores. The kernel also tests watcher thresholds and discards all test data before the user session.
