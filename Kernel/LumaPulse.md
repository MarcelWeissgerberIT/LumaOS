# Luma Pulse

[Deutsch](#deutsch) · [Commands](#commands) · [What the numbers mean](#what-the-numbers-mean) · [Tests](#tests)

Press **Ctrl+P** on the desktop or open **F3 → Luma Pulse**. The first direct launch opens a wide, centered view. Resize it or press **F11** for more room. **↑ / ↓** and the arrow buttons change pages. A visible tab updates about once a second. Hiding it stops the timed redraws.

![Luma Pulse in the ARM64 guest after a local model request](../Desktop/LumaPulse.png)

## Resources by process

Press **P** inside Pulse or enter `pulse resources` in Luma. **T** switches between rates and byte totals since each process started. The left card shows LumaFLY's current policy, cause and adjustment count. The right card sums private RAM across every page. The two counts show resident processes and tracked roles, including recently ended programs.

![Luma Pulse showing per-process RAM, network and drive totals in the ARM64 guest](../Desktop/LumaPulse-Resources.png)

- **Identify an instance.** In `Zunder #5`, 5 is the process serial. Use `pulse process #5` to look up that exact instance. A bare number selects a stable role, so `pulse process 10` always selects the latest Web instance. Replacing a role resets its current counters. An old serial cannot select its successor.
- **RAM and Max.** [The kernel](pulse_resources.rs) counts unique private pages, including stacks, translation tables and runtime data. External programs also own ELF segments, mapped anonymous pages, thread state and their private RAM files. A shared file slot counts once across aliases. On exit, current RAM falls to zero and the peak stays visible until replacement. Shared code, model weights, transfer buffers, caches and LumaDB belong to the system total. The separate scheduler monitor reports its running PIDs' private mapped pages and context with **l** then **m**.
- **RX, TX, Read, Write.** Rates use completed driver bytes divided by the last full sampling window. A dash in the desktop rate column means no device or no complete interval. The terminal prints raw counters and `window_us`. A short-lived task can finish before the first rate appears. Use totals for exact byte counts.
- **Attribution.** The kernel records the caller across [desktop service calls](desktop/service.rs), [script actions](desktop/script.rs) and [browser requests](browser.rs). Successful package loads include their drive reads. Failed launches without an instance remain system activity. Network frames and storage blocks can include protocol, metadata and encryption overhead. A cache hit or in-memory file operation produces no device I/O.
- **Reconcile totals.** `pulse ledger` aggregates all instances of each role since boot. Its serial identifies the latest instance and its RAM is current. Peak RAM is the largest individual peak for that role. Role 0 includes system RAM outside process allocations, boot transfers, direct kernel console work and background maintenance, even when a foreground request collects an asynchronous completion. The system row has a sampled RAM peak. Sum the four byte columns separately and compare each sum with `pulse io` at the same instant. Rounding can affect rates. All counters reset at reboot.

### How LumaFLY adjusts background work

[The optimizer](pulse_opt.rs) evaluates completed intervals locally on CPU 0. It uses counters and rules without a model call or network request. It starts balanced. Three consecutive high readings for one cause enter pressure mode. Four clear intervals return it to balanced operation. Lower thresholds during recovery prevent rapid switching.

| Signal | Trigger | Threshold while recovering from this signal |
|---|---|---|
| RAM | At most 16 MiB free in the general pool or at least 90% guest usage | 24 MiB or 80% |
| Drive | Process reads plus writes ≥32 MiB/s under contention | 16 MiB/s |
| Network | Process RX plus TX ≥8 MiB/s under contention | 4 MiB/s |
| CPU | CPU 0 busy ≥85% and combined user execution ≥85% of one core, or user execution ≥300% | 60% and 60%, or 220% |

I/O requires concurrent database copy or verification, or a busy main core (65%, falling to 45% during recovery). System-only transfers do not trigger the I/O thresholds. A role is shown only when its latest serial contributed. The reported role is diagnostic.

During pressure, [LumaDB](vault/lumadb/maintenance.rs) limits initial copy and verification turns to 32 records instead of 128 and scans up to 256 records per copy turn. Smaller requests can increase the request count. Final write catch-up, durability barriers and cleanup retain their normal limits. Pulse can skip every second passive redraw. Input, alarms, window changes and completed jobs still request immediate redraws. The adjustment counter tracks shortened work turns and suppressed redraws. The optimizer never kills programs, discards documents or changes process privileges. `pulse optimize off` immediately restores normal limits. The [watcher](#lumafly-watcher) has separate controls.

## Devices

Press **G** or enter `pulse hardware` in the desktop Luma app. This read-only view replaces the process list. Return to **H** or **D** to manage an app.

![Memory and device activity during local browser requests and Notes saves](../Desktop/LumaPulse-Devices.png)

### Guest RAM

`pulse memory` reports [committed guest pages](pulse_ram.rs) and their owners. The kernel reads the [virt board's device tree](https://www.qemu.org/docs/master/system/arm/virt.html#hardware-configuration-information) [before enabling translation](pulse_dtb.rs). If it cannot read the single supported RAM range, the [launcher](boot.py) passes the same size it gives QEMU with `-m` in the privileged boot word at `0xc300d068`. If both sources are missing, capacity and percentage remain unknown.

| Field in KiB | Meaning |
|---|---|
| `RAM_KiB` | Kernel image and service state, allocated frames, desktop surfaces, model data, files and caches, LumaDB, drivers and external program memory |
| `pool_free_KiB` | Pages still available in the 126 MiB general frame pool |
| `reserved_KiB` | Remaining capacity outside that pool, including unused space in dedicated regions. It cannot all be handed to the frame allocator. |
| `total_KiB` | Sum of the three rows above, normally 12 GiB. Large GGUF configurations can increase it. |

The eight owner fields are `kernel`, `frames`, `graphics`, `models`, `files`, `db`, `drivers` and `external`. The 32 MiB exFAT RAM volume stays mounted alongside a persistent drive. [LumaDB](vault/lumadb/ram.rs) tracks populated index pages, the log, read-ahead and banks being copied or reclaimed. Empty capacity in the two 2 GiB arenas stays reserved. Shared mappings count once. The figures describe LumaOS allocations in the guest. Host resident memory, temporary scratch space released between readings and untracked workspace can differ.

### Network and drives

The four charts show receive, send, read and write rates over the last 60 completed intervals. Each has an independent scale, a current rate, a session byte count and a peak rate over the visible window. The [driver counters](pulse_io.rs) divide completed bytes by actual elapsed time. Startup transfers count towards totals and are excluded from the first rate.

- `pulse io` reports bytes, operations, B/s and peak B/s. `network` is a bit mask with 1 for VirtIO Ethernet, 2 for ESP-AT and 3 for both. `disks` counts the online data drive plus a successfully loaded read-only GGUF drive. A zero device count means that source is offline. Missing traces show `--` in `pulse history`.
- Ethernet counts complete frames including padding, excluding the VirtIO header. ESP-AT counts acknowledged send payloads and received `+IPD` payloads. These are different protocol layers. Their sum describes guest traffic, including any loopback test server reached through the adapter.
- Drives count completed block requests, including asynchronous database work, encrypted volume traffic and whole GGUF sectors. A cache hit, flush, failed request or partial final sector passed by the boot loader contributes no transfer.

### GPU and NPU

The current ARM64 guest renders with the CPU and runs local inference on the CPU. Neither accelerator supplies utilization counters here. **Unavailable** means Pulse has no valid measurement. A detected VirtIO GPU without counters also reports **No readings**. This guest cannot report the Mac's physical GPU or NPU usage.

The [Rust driver interface](pulse_accel.rs) runs on CPU 0 in EL1. Call `attach(id, generation)` with `GPU` or `NPU` and a nonzero generation. Publish cumulative `counters(id, generation, busy, clock)` before each sampling boundary with both ticks in the same clock domain. Two consecutive samples with `0 ≤ Δbusy ≤ Δclock` and `Δclock > 0` yield a percentage, including a real 0% when idle. Gaps, resets and invalid deltas invalidate that interval. Old generations are ignored. Attach a new generation after a reset and call `detach(id)` on removal. Boot checks clear their test readings before discovery.

## History and details

**History** (**H**) draws the [last 60 complete intervals](pulse_history.rs) in memory, oldest first. The first point appears after one sample. The [renderer](pulse_plot.rs) spaces points by elapsed guest time. Each chart has its own vertical scale. Read the percentages to compare workloads across charts. The top right value is the latest interval. Wide windows also show the highest value in view. **Details** (**D**) switches to four core meters, decoder statistics and the LumaFLY watcher.

| Chart | Measurement per interval |
|---|---|
| CPU | Busy time across all four guest cores divided by their combined capacity. One fully busy core contributes 25%. |
| RAM | Estimated share of all guest RAM. The sample combines the latest owner counts with separate frame and external allocation peaks during the interval. These peaks can occur at different times. The chart zooms into the observed range with a minimum span of 0.01 percentage points when possible. |
| AI | CPU time charged to the local decoder and intent classifier divided by total four-core capacity. This is part of the CPU curve. It excludes GPU, NPU and remote services. |

## Managing a desktop app

1. Select a row by clicking it or pressing **1–8** on the current page. Notes, Help, Files, Luma, Zunder and the two LumaScript windows support manual control. System hosts Pulse and stays protected. Short-lived workers and completed commands are read-only.
2. Choose **End process** (**S**) or **Restart** (**R**). Check the app name and instance number in the [confirmation dialog](../Desktop/LumaPulse-Action.png). Press **Enter** within ten seconds to confirm, or **C** to cancel. Losing focus or leaving the tab cancels the request. The [window manager](desktop/control.rs) checks the selected role, serial and current permissions again before acting.
3. Ending releases private pages and discards temporary window contents. Save or finish pending edits first. Pulse blocks ending a window with a reported draft or an open Files or Luma dialog. Stopping Luma closes its conversation and Studio session. Background schedules and saved memories survive.
4. Restarting a running app creates a fresh address space, restores the window state and requests a redraw. To reopen a stopped app, select its row and choose **Start** (**R**). A stopped script can return while its slot and saved source revision still match. Manual actions remain available with the watcher off and do not spend automatic recovery attempts.

## Commands

Type these at the **Luma >** prompt. On the desktop, type `pulse` in Luma to bring the System tab forward. Both interfaces also accept `fly pulse` or `lumafly pulse` as the prefix.

| Command | Result |
|---|---|
| `pulse` | Overview of guest RAM, the frame pool, resident programs, AI runs and watcher |
| `pulse live` | Refresh the terminal once a second. Leave with **Q**, **Esc** or **Ctrl+C** if forwarded by the host. |
| `pulse history` | Print CPU, guest RAM, AI and four I/O traces, one character per interval, plus current and peak values |
| `pulse run APP [args]` | Start an installed ARM64 program under direct terminal control |
| `pulse processes` | List observed program roles, including recently ended instances |
| `pulse process 9` | Show the latest planner instance and cumulative counters for role 9 |
| `pulse process #5` | Look up the exact serial from the desktop |
| `pulse resources` | Private RAM, peak, four device totals and four rates by latest instance |
| `pulse resources live` | Refresh the process resource report. Exit with **Q** or **Esc**. |
| `pulse ledger` | Session totals by role, including system activity and earlier instances |
| `pulse optimize [on / off]` | Inspect LumaFLY's mode, cause, target and action count, or enable or disable optimization |
| `pulse cpu` | Busy percentage for each of the four guest cores, sample duration and recovery totals |
| `pulse memory` | Inspect RAM by owner, reserved capacity, private frames and free pool space |
| `pulse hardware` | Display memory, accelerator availability and transfers together |
| `pulse io` | Show network and drive totals, operations and rates |
| `pulse gpu` or `pulse npu` | Check both accelerator readings and availability |
| `pulse ai` | Inspect the most recent decoder run and session totals |
| `pulse watch` | Inspect the highest-priority outstanding LumaFLY warning |
| `pulse watch ack` | Acknowledge all pending warnings |
| `pulse watch off` | Disable alerts and automatic recovery, clear baselines and pending incidents |
| `pulse watch on` | Resume monitoring and automatic recovery with fresh timing baselines |
| `pulse help` | List commands |

For a quick check, enter `status`, then `ask Kernel`, then `pulse live`. The console initially has no desktop programs. It lists the planner and decoder once they have run. The terminal also reports due reminders and the LumaDB maintenance phase and scan progress when the database is mounted. Jobs and compaction keep receiving turns in the live view. A command in a document, generated answer or remembered value cannot change the watcher.

### Terminal controls

From the Luma terminal, try `pulse run summe 17 25` after installing the example. While the foreground program runs, **Ctrl+P** prints a live memory and I/O snapshot. **Ctrl+X** ends it. **Ctrl+R** ends it and asks to run the same command again. Press **R** within ten seconds to confirm. Any other key or a timeout leaves it stopped. A new run reloads the package with fresh private memory and the existing time limit. Previously completed side effects can occur again.

These keys apply only during `pulse run` and require the host to forward them. Batch runs, interactive Codex sessions, the normal Apps prompt and model output cannot trigger a supervised restart. A manual interruption counts as a call without generating a fault. An actual relaunch increments the restart counter.

## CPU measurements

On QEMU with GICv3, the [worker cores](smp.rs) sleep between jobs. CPU 0 notifies them with a software-generated interrupt after publishing all three requests. GICv2 retains its event-based wait. To measure idle usage on the Mac separately from the guest counters, run `python3 -B test_accel.py --require-hvf --runs 5 --idle-seconds 10`. The [test](test_accel.py) measures the headless QEMU process, checks that a four-core model still responds after the idle interval and then opens Pulse. It uses no model download, user drive or external service. The numbers include emulator overhead and vary with the host.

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
| 10 | Zunder |
| 11 | External Linux-compatible ARM64 program |
| 12–13 | LumaScript windows A and B |

- **Calls, elapsed time, launches and errors** accumulate by role since startup. Elapsed time spans each dispatch, including worker synchronization or blocking operations. It is measured with the ARM counter. Use the CPU column for execution time as a share of the sample. A desktop redraw itself causes visible apps to run.
- **Activity** means a resident program ran within the last two seconds. A hidden app can stay loaded. Completed roles remain visible with zero current private frames. Failure describes the last dispatch or unsuccessful external exit. Thread count refers to the latest instance and includes the peak number of simultaneous threads for external programs.
- **Per-process memory** includes the private pages described under [Resources](#resources-by-process). `alloc_KiB` preserves the original frame-pool allocation while `peak_KiB` includes dynamic backing.
- **AI** reports the latest embedded model, local GGUF, LumaFLY classifier or LumaScript decoder. Before the first request the display shows the configured model. The [decoder](llm/main.rs) supplies a bounded token count. [Pulse](pulse_ai.rs) measures elapsed inference time including prompt processing and reports generated tokens per second, effective worker count and matrix rows per worker. `runs`, `total`, `errors` and `empty` are session totals. An empty answer can be a normal abstention.
- **Scope** covers the interactive ARM64 kernel. The independent Apple boot image, host processes and scheduler self-tests are outside this view. The current kernel runs requests synchronously. A long inference, an external CLI or blocked device can delay both refresh and notifications. Dispatch statistics appear when execution returns. These are guest scheduling measurements. They cannot reveal the host scheduler’s physical CPU load or recover a stalled kernel or device.

## LumaFLY watcher

The [watcher](pulse_watch.rs) evaluates local timing and error counters without running a model. After eight successful samples it compares elapsed time with an exponentially weighted average. A normal sample contributes one eighth of the difference from the previous estimate. Three consecutive samples of at least four times the baseline trigger a warning, with a minimum duration of 50 ms for apps or 2 s for decoder calls. External CLI sessions can include user input and are excluded from slow-call detection. Changing the decoder profile, external package or script instance resets its baseline and streaks.

Three consecutive failures trigger an alert. A deadline or trapped dispatch is reported immediately on return. The highest severity takes precedence. Repeated reports for one incident are suppressed until recovery or escalation. Acknowledging an incident keeps that suppression in place.

Look for the LumaFLY badge, open its highlighted Pulse button or enter `fly pulse watch`. In **Details**, click the warning card or press **Enter** with no confirmation open to acknowledge all pending warnings. `pulse watch off` disables automatic recovery and warnings. Kernel deadlines and isolation checks remain active.

### Automatic recovery

A **500 ms hardware timer deadline per desktop dispatch** bounds work in user mode. When a Notes, Files, System, Help, Zunder, Luma or LumaScript window exceeds this deadline, the [window manager](desktop/recovery.rs) asks the LumaFLY watcher whether it may restart the program. High CPU usage, a slow sample, a normal error and a trapped instruction do not authorize a restart.

1. Before delivery, EL1 copies the window's private state to a single temporary area at `0xcd200000` (5,372 KiB reserved for Zunder, with up to 5,360 KiB copied). The checkpoint preserves tab contents, form fields, stylesheets, scripts and displayed pixels. It skips disposable network and decoder buffers. The app cannot access that area. The copy is scrubbed when the event finishes.
2. On timeout, the kernel discards any pending action, invalidates the old translations, scrubs and reuses the process's own frames, and builds a fresh address space, stack and register set. The process receives a new serial. It recovers the previous window state, including edits made before the failed event.
3. Only a passive load, reply or view notification can be redelivered. The interrupted keystroke or click is dropped. A redraw under the normal deadline must succeed. The kernel ignores any action requested by the recovery calls.
4. Two attempts are allowed per role in a rolling 60-second window. A third timeout in that window or a failed recovery blocks further automatic restarts for the role until reboot. Acknowledgment and toggling the watcher do not reset this limit. Pulse counts successful restarts, including manual restarts, as **+N** by the row when space permits. **Details** reports session totals.

The watcher never automatically repeats an external command, an inference, a planner job or a filesystem operation. A restart is local to the desktop process. It cannot undo completed writes or recover data after a power loss.

Ten dedicated EL1 pages starting at `0xce010000` contain session counters and monitoring state. System receives a bounded [projection](app_abi.rs). LumaFLY receives the pending count. No command lines, prompts, model output, file names or addresses are included. There is no telemetry upload or persistent Pulse log. Restarting clears readings and enables the watcher.

## Deutsch

**Strg+P** öffnet Luma Pulse als große Übersicht. Alternativ wählst du **F3 → Luma Pulse** oder tippst `pulse` in Luma. **↑ / ↓** wechselt die Seite, **F11** die Fenstergröße. Die sichtbare Ansicht aktualisiert sich etwa einmal pro Sekunde.

### Leerlauf unter QEMU

Bei GICv3 warten die drei [Nebenkerne](smp.rs) im Ruhezustand auf einen gemeinsamen Interrupt von CPU 0. Bei GICv2 bleibt das bisherige Warten auf ein Ereignis bestehen. Der [Leerlauftest](test_accel.py) misst die CPU-Zeit des QEMU-Prozesses auf macOS. Die Messung läuft ohne sichtbares Fenster, Benutzerlaufwerk oder Netzwerk. Sie erfasst auch Aufwand des Emulators. Pulse selbst misst die Arbeit im Gast.

```sh
python3 -B test_accel.py --require-hvf --runs 5 --idle-seconds 10
```

Nach jedem Messintervall erzeugt das Testmodell mit vier Kernen eine Antwort. Anschließend öffnet der Test Pulse und wechselt die Arbeitsfläche. Ein Wert von 100 Prozent entspricht einem ausgelasteten CPU-Kern des Macs.

### Ressourcen pro Prozess

Drücke in Pulse **P** oder gib in Luma `pulse resources` ein. In der [Ressourcenansicht](../Desktop/LumaPulse-Resources.png) wechselst du mit **T** zwischen **Pro Sekunde** und **Seit Start**. Die beiden Prozesszahlen zeigen, wie viele Programme noch Speicher belegen und wie viele Rollen Pulse insgesamt erfasst hat.

| Anzeige oder Befehl | Bedeutung |
|---|---|
| `Web #5` | Die Zahl hinter dem Namen ist die Instanznummer. `pulse process #5` findet genau diese Instanz. `pulse process 10` zeigt immer den zuletzt gestarteten Browser. |
| RAM und Max | Aktueller privater Speicher und Höchstwert seit dem Start der Instanz. Nach ihrem Ende bleibt bis zum nächsten Start nur der Höchstwert erhalten. |
| RX und TX | Über das Gerät empfangene und gesendete Bytes. |
| Lesen und Schreiben | Erfolgreiche Blockübertragungen einschließlich Dateisystemaufwand. Ein Zugriff aus dem Cache erzeugt keinen Laufwerksverkehr. |
| `pulse resources live` | Laufend aktualisierte Messwerte. Mit **Q** oder **Esc** kehrst du zur Eingabe zurück. |
| `pulse ledger` | Summen über alle Instanzen jeder Rolle seit dem Systemstart. Vergleiche die vier Byte-Spalten mit `pulse io`. |

Zum privaten RAM gehören Seiten für Stapel, Seitentabellen, Arbeitsdaten und bei externen Programmen auch ELF-Segmente, dynamische Speicherbereiche und private RAM-Dateien. Gemeinsame Abbilder und Modellgewichte zählen einmal beim System. Die Systemzeile `role=0` enthält auch Startvorgänge, direkte Kernelbefehle und die Hintergrundarbeit der Datenbank. Die gleichnamige Desktop-App **System** hat die eigene Rolle 2.

Bei einem erfolgreichen Programmstart zählen die Lesezugriffe für das Paket zur neuen Instanz. Schlägt das Laden vor dem Start fehl, bleiben die Bytes beim System. Pulse ordnet abgeschlossene Übertragungen dem jeweiligen Auftraggeber zu. Die Datenraten beziehen sich auf das letzte abgeschlossene Messintervall. Für sehr kurze Läufe sind die Summen seit dem Start aussagekräftiger. Im separaten Kernelmonitor zeigen **l** und anschließend **m** die privaten Seiten der laufenden Testprozesse.

### LumaFLY und die Systemlast

`pulse optimize` zeigt Modus, Ursache, betroffene Rolle und die Zahl der Anpassungen. `pulse optimize off` schaltet die Optimierung sofort ab, `pulse optimize on` wieder ein. Die Einstellung gilt für die laufende Sitzung. Der Prozesswächter bleibt unabhängig bedienbar.

LumaFLY wertet die Zähler lokal mit festen [Regeln](pulse_opt.rs) aus. Nach drei belasteten Intervallen mit derselben Ursache verkleinert es die Arbeitsschritte der LumaDB-Hintergrundverdichtung und zeichnet Pulse bei unverändertem Fenster seltener neu. Vier entlastete Intervalle führen zum Normalbetrieb zurück. Bei knappem Seitenpool oder hoher RAM-Belegung hat der Speicherdruck Vorrang. Hohe Übertragungsraten zählen nur bei gleichzeitiger Belastung des Hauptkerns oder laufender Datenbankkopie beziehungsweise Prüfung. Die [Schwellenwerte](#how-lumafly-adjusts-background-work) sind für jede Messgröße angegeben.

LumaDB verarbeitet dabei bis zu 32 statt 128 Datensätze pro Kopier- oder Prüfschritt. Das kann mehr einzelne Laufwerkszugriffe erfordern. Die abschließende Übernahme neuer Schreibvorgänge und das dauerhafte Speichern bleiben unverändert. Eingaben und Warnungen werden weiterhin direkt angezeigt. Die Optimierung beendet keine App und verwirft keine Arbeit.

### Geräte und Arbeitsspeicher

Mit **G** oder `pulse hardware` in der Luma-App öffnest du die [Geräteansicht](../Desktop/LumaPulse-Devices.png). Hier kannst du keine Prozesse beenden. **H** und **D** führen zurück zur Prozessliste.

**RAM** zeigt die aktuell belegten Seiten im gesamten ARM64-Gast. `pulse memory` schlüsselt sie nach Kernel, Seitenpool, Grafik, Modellen, Dateien, LumaDB, Treibern und externen Programmen auf. Auch das 32 MiB große RAM-Laufwerk und beim Verdichten die zusätzlich belegten Datenbankseiten zählen mit. Mehrfach eingebundene Seiten zählen einmal. Die Gesamtgröße stammt aus dem Gerätebaum oder dem Startparameter. Fehlen beide Angaben, bleibt der Anteil unbekannt.

**Pool frei** bezeichnet die verfügbaren Seiten im 126 MiB großen allgemeinen Speicherpool. **Reserviert** umfasst den Rest außerhalb dieses Pools, etwa noch ungenutzte Bereiche für Modelle und die beiden Datenbankbänke. Belegt, reserviert und im Pool frei ergeben zusammen den Gast-RAM. Der Speicherbedarf des Mac-Prozesses kann davon abweichen. Kurzlebige Arbeitspuffer zwischen zwei Messungen können unberücksichtigt bleiben.

**Netzwerk und Laufwerk** zeigen Empfang, Versand, Lese- und Schreibvorgänge für bis zu 60 Intervalle. Die Zahlen geben die aktuelle Datenrate, die gesamte Datenmenge seit dem Start und die höchste Rate im sichtbaren Zeitraum an. Die Startvorgänge zählen zur Gesamtmenge. `pulse io` zeigt zusätzlich die Anzahl der abgeschlossenen Vorgänge. VirtIO zählt Ethernet-Frames, der ESP-AT-Treiber bestätigte Sendedaten und empfangene Nutzdaten. Beim Laufwerk zählen erfolgreiche Blockübertragungen einschließlich der Hintergrundarbeit von LumaDB. Cachetreffer und reine Flush-Befehle erzeugen keine übertragenen Bytes.

**GPU und NPU** zeigen ohne gültige Zähler **Nicht verfügbar**. Bei einem erkannten Gerät ohne Messwerte erscheint zusätzlich **Keine Messung**. Die [Rust-Schnittstelle](pulse_accel.rs) berechnet die Auslastung aus zwei aufeinanderfolgenden Zählerständen eines Treibers. Nur eine gültige Messung kann 0 % ergeben. Im aktuellen Gast übernehmen die CPU-Kerne Grafik und lokale KI. Auf die GPU- und NPU-Zähler des Macs hat LumaOS hier keinen Zugriff. `pulse gpu` und `pulse npu` zeigen den Status beider Geräte.

### Verlauf lesen

**H** zeigt die letzten 60 abgeschlossenen Messintervalle, links das älteste. Der Abstand der Punkte folgt der verstrichenen Zeit. Die rechte Zahl zeigt den jüngsten Wert. In breiten Fenstern steht daneben der Höchstwert im sichtbaren Zeitraum. Jede Kurve passt ihre Höhe unabhängig an. Vergleiche die Prozentwerte, wenn du Kurven miteinander vergleichen möchtest.

- **CPU** zählt die Auslastung aller vier Gastkerne zusammen. Ein durchgehend beschäftigter Kern entspricht hier 25 %. In der Prozessliste zählt derselbe Kern als 100 %.
- **RAM** zeigt den geschätzten Anteil am gesamten Gast-RAM. Für den Seitenpool und externe Programme fließt jeweils der höchste Wert des Intervalls ein. Die beiden Spitzen können zeitversetzt auftreten. Für den aktuellen Stand öffne **Geräte**.
- **KI** zeigt den Anteil der gesamten CPU-Kapazität, den das lokale Sprachmodell und der Klassifikator für Nutzerabsichten verwenden. Dieser Anteil steckt bereits in der CPU-Kurve. GPU, NPU und externe Dienste werden nicht erfasst.

**D** öffnet die Details mit vier Kernanzeigen, Modellgeschwindigkeit und Meldungen von LumaFLY.

### Apps beenden und neu starten

1. Klicke eine Zeile an oder wähle sie mit **1–8** auf der aktuellen Seite. Du kannst Notizen, Hilfe, Dateien, Luma, Web und beide LumaScript-Fenster steuern. System, kurzlebige Rechenaufträge und abgeschlossene Befehle sind schreibgeschützt.
2. Wähle **Beenden** (**S**) oder **Neu starten** (**R**). Prüfe App und Instanznummer im [Dialog](../Desktop/LumaPulse-Action.png). Bestätige innerhalb von zehn Sekunden mit **Enter** oder brich mit **C** ab. Ein Fokus- oder Tabwechsel verwirft die Anfrage. Der Kernel prüft die Instanz vor der Ausführung erneut.
3. **Beenden** gibt den privaten Speicher frei. Temporäre Fensterinhalte gehen verloren. Bei gemeldeten Entwürfen und offenen Dialogen von Dateien oder Luma sperrt Pulse diese Aktion. Beim Beenden von Luma schließen sich Gespräch und Studio. Gespeicherte Erinnerungen und geplante Aufgaben bleiben erhalten.
4. **Neu starten** stellt den bisherigen Fensterinhalt in einem neuen Prozess wieder her. Für eine bereits beendete App gibt es **Starten** (**R**). Ein gestopptes Skript lässt sich so lange laden, wie der Fensterplatz und die gespeicherte Fassung noch zu ihm gehören. Manuelle Neustarts funktionieren auch ohne aktiven Wächter und verbrauchen keine automatischen Versuche.

### Terminal

`pulse history` gibt den Verlauf einmalig aus. Jedes Zeichen steht für ein Messintervall. Mit `pulse run APP` startest du ein installiertes ARM64-Programm unter direkter Kontrolle. **Strg+P** zeigt während der Ausführung RAM und Übertragungen. **Strg+X** beendet es. **Strg+R** beendet es ebenfalls und fragt nach einem neuen Lauf mit denselben Argumenten. Bestätige innerhalb von zehn Sekunden mit **R**. Jede andere Taste bricht ab. Bereits ausgeführte Aktionen können sich beim neuen Lauf wiederholen. Die Steuerung gilt nur für diesen Startmodus und greift nicht in Codex-Sitzungen oder Stapelaufträge ein.

Im Terminal kannst du zuerst `status` und `Was ist ein Kernel?` eingeben. Starte dann `pulse live`. Mit **Q** kehrst du zur Eingabe zurück. `pulse processes` zeigt alle bisher erfassten Programmrollen. `pulse process 9` zeigt die Details des Planers, `pulse memory` die Speicherbelegung und `pulse ai` den letzten Modellaufruf mit Tokenrate und Arbeit pro Kern.

**CPU-Werte.** `pulse cpu` zeigt die vier virtuellen Kerne und die Messdauer. Der Kernel zieht beim Hauptkern die Wartephasen im Leerlauf ab. Die weiteren Kerne messen ihre Aufträge selbst. In der Prozessspalte steht die Summe der Ausführungszeiten aller Threads im Benutzermodus, geteilt durch die Dauer des Messintervalls. 100 % entsprechen einem Kern, 400 % allen vier Kernen. Kernelarbeit kann die Kernanzeige über die Summe der Prozesswerte heben. Ein beendetes Programm bleibt für sein letztes Messintervall sichtbar.

Eine Zahl ohne `#` bezeichnet eine Programmrolle. Die Zahl nach `#` identifiziert eine einzelne Instanz. `pulse process 6` zeigt unter `instance_cpu` und `instance_us` den Anteil und die CPU-Zeit der jüngsten Instanz. `core_us` summiert die CPU-Zeit pro Kern seit dem Start für die gesamte Rolle. Im separaten Kernelmonitor zeigen **l** und anschließend **u** die Auslastung zweier gleichzeitig laufender Prozesse mit ihren Prozessnummern. **p** pausiert den ersten, **c** setzt ihn fort und **x** beendet den Test.

Die Zeitspalten zeigen die verstrichene Aufrufdauer. **Aktiv** bedeutet, dass ein geladenes Programm in den letzten zwei Sekunden gelaufen ist. Die RAM-Spalte der Prozessliste zählt die privaten Seiten der jeweiligen Instanz. Modellgewichte und die separaten Datenbankbereiche sind ausgenommen. Lange synchrone Aufrufe verzögern die Aktualisierung. Die Werte beziehen sich auf den ARM64-Gast. Das eigenständige Apple-Startimage und die Auslastung des Macs liegen außerhalb dieser Messung.

**Automatischer Neustart.** Überschreitet ein Aufruf einer Desktop-App die Grenze von 500 ms, unterbricht der ARM-Timer die App. LumaFLY startet die betroffene App in einem frischen Adressraum und stellt den Zustand vor dem Hänger wieder her. Das gilt auch für beide LumaScript-Fenster. Bereits eingegebene Entwürfe bleiben erhalten. Die unterbrochene Eingabe wird verworfen. Ein Neuzeichnen prüft die neue Instanz. Ein temporäres Abbild im geschützten Arbeitsspeicher wird nach jedem Aufruf gelöscht.

LumaFLY erlaubt pro Rolle zwei Versuche innerhalb von 60 Sekunden. Ein weiterer Hänger in diesem Zeitraum oder eine fehlgeschlagene Wiederherstellung sperrt weitere automatische Versuche bis zum Systemneustart. **+N** zeigt erfolgreiche Neustarts. Hohe Auslastung allein löst keinen Neustart aus. Terminalbefehle, Modellanfragen und Schreibvorgänge werden nie automatisch wiederholt.

`pulse watch` zeigt die wichtigste Warnung und die Anzahl der Neustarts und Sperren. Ein Klick auf die Warnung, **Enter** unter **Details** ohne offenen Dialog oder `pulse watch ack` bestätigt alle offenen Meldungen. `pulse watch off` deaktiviert Warnungen und automatische Neustarts, `pulse watch on` aktiviert beides wieder. Die Zähler und Sperren bleiben dabei erhalten. Messdaten werden weder hochgeladen noch dauerhaft gespeichert.

## Tests

From `Kernel`, use the normal build toolchain and offline ARM64 QEMU guests. The runtime is freestanding Rust. The host checks use the repository's existing Python standard library tools.

```sh
sh build.sh
python3 -Bu verify.py --boot
python3 -Bu test_pulse.py
python3 -Bu test_pulse_resources.py
python3 -Bu test_pulse_resources_desktop.py
python3 -Bu test_pulse_attribution.py
python3 -Bu test_pulse_services.py
python3 -Bu test_pulse_opt.py
python3 -Bu test_pulse_hardware.py
python3 -Bu test_pulse_accel.py
python3 -Bu test_pulse_devices.py
python3 -Bu test_pulse_io.py
python3 -Bu test_pulse_db.py
python3 -Bu test_pulse_ai.py
python3 -Bu test_pulse_control.py
python3 -Bu test_pulse_restart.py
python3 -Bu test_locales.py -v
```

[Integration checks](test_pulse.py) exercise the terminal, live refresh, reminders, real external exit statuses, deadlines, traps, acknowledgment, recovery, local model counters and the graphical view. [GGUF checks](test_pulse_ai.py) compare the console with the existing raw timer and per-worker row report using synthetic weights on one and four cores. [Manual control tests](test_pulse_control.py) check protected roles, drafts, cancellation, process replacement, released frames, script reload and reboot. [Recovery tests](test_pulse_restart.py) compile a temporary image with blocked apps and verify serial changes, preserved edits, single writes, the restart limit and checkpoint erasure. The kernel also tests CPU arithmetic and watcher thresholds and discards all test data before the user session.

[Hardware checks](test_pulse_hardware.py) cover two RAM sizes, missing or malformed capacity metadata, GGUF and accelerator availability. [Counter checks](test_pulse_accel.py) feed known tick deltas to a disposable kernel and check terminal percentages and graphical gauges. Only this test build has the extra source. [Desktop checks](test_pulse_devices.py) verify resizing, direct navigation and read-only controls. [I/O checks](test_pulse_io.py) compare the counters with a local Ethernet peer, simulated ESP-AT radio and disposable disks. [Database checks](test_pulse_db.py) exercise rollback, growth, online compaction and replay.

[Process checks](test_pulse_resources.py) compare live and released ARM64 program pages, private files and package loads. [Attribution checks](test_pulse_attribution.py) reconcile browser traffic across launches and database activity with device totals. [Resource view checks](test_pulse_resources_desktop.py) exercise rates, totals, paging and direct commands. [Service checks](test_pulse_services.py) inspect real desktop transfers and restart isolation in a disposable kernel. [Optimizer checks](test_pulse_opt.py) feed deterministic CPU, RAM and device samples into a disposable boot session to test threshold crossings and replacement of a process. After resetting the counters, the test borrows and returns real guest frames. It verifies smaller database requests, unchanged byte totals, manual override and recovery after a reboot.
