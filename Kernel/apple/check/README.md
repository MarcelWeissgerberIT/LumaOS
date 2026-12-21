# LumaCheck · LumaOS 0.9.8

[Deutsch](#deutsch) · [Build](#build) · [Source](https://github.com/MarcelWeissgerberIT/LumaOS/tree/v0.9.8/Kernel/apple/check)

**Run LumaCheck on the target Mac for a full hardware check.** The default report describes the Mac running this read-only macOS program. It can also indicate that another Mac is connected by USB. Use [`--usb`](#identify-a-mac-over-usb) to identify the connected model separately. Neither mode needs a USB stick or a LumaOS installation.

**No physical Mac is cleared for installation in 0.9.8.** Keep macOS and the Apple boot and recovery volumes. The [Apple boot image](../README.md) runs diagnostic services with a simulated firmware handoff. The desktop runs on the separate QEMU target.

## Run on a second Mac

1. Download [LumaCheck-0.9.8-macOS.zip](https://github.com/MarcelWeissgerberIT/LumaOS/releases/download/v0.9.8/LumaCheck-0.9.8-macOS.zip) from the [0.9.8 prerelease](https://github.com/MarcelWeissgerberIT/LumaOS/releases/tag/v0.9.8) on the target Mac. Extract it and open Terminal in the extracted folder. The universal binary targets macOS 11 or later. Its Intel slice can report an unsupported processor.
2. Run `./LumaCheck --brief` for a short profile. It skips disk and USB probes. Run `./LumaCheck` for a full report.
3. To check whether LumaOS could be the only operating system, run `./LumaCheck --luma-only`. This produces a report and exits with status 3. **It never erases a volume.** Leave the working OS and boot security settings in place. No DFU mode is needed.

The downloadable binary has a local ad hoc signature and no Apple notarization. If macOS blocks it, build the reviewed source locally. No change to system security is needed for the source build.

## Identify a Mac over USB

Connect a single running Mac with a USB data cable. Run either command on the Mac that has LumaCheck and a compatible Apple `devicectl` tool.

```sh
./LumaCheck --usb
./LumaCheck --usb --json
```

This optional mode checks the local USB registry and the local CoreDevice inventory. It requires exactly one Apple Mac USB node and one Mac record marked as booted. The device identifiers must match exactly in memory. LumaCheck never requests pairing or runs commands on the connected Mac. A missing tool, unsupported columns, multiple records or an uncertain match yield an unknown model and exit status 1.

The JSON report uses `scope` = `usb_mac` and `assessment` = `model_only`. Status 0 means the model was identified. A known model can still lack a simulated target. The `simulated_*` fields come from the [kernel profiles](../profile.rs). The report includes no local hardware or disk results. It leaves `profile_verified`, `physical_boot_verified` and `installable` false. Run the full check on the connected Mac to verify its hardware profile.

Use `--usb` with `--lang` and optionally `--markdown` or `--json`. Combining it with `--keyboard`, `--brief`, `--luma-only`, `--require-profile` or `--plan-gib` returns status 2.

## Check the internal keyboard path

Run this optional check **on the 13-inch M4 MacBook Air itself** while it is running macOS.

```sh
./LumaCheck --keyboard
./LumaCheck --keyboard --json
```

The [local diagnostic](keyboard.rs) first checks the complete J713 profile. It then compares the parent chain and the two controller identifiers with the [public J713 device tree](https://github.com/aurora-silicon/adt-collection/blob/main/live/27.2/t8132-j713.txt#L4392-L4440). The reference is a redacted firmware snapshot. Different versions may expose different properties.

| Field | Required value |
| --- | --- |
| Device path | `/arm-io/dockchannel-mtp/mtp-transport/keyboard` |
| DockChannel compatibility | `dockchannel,t8002` |
| MTP transport compatibility | `aht-hibernator` |

Exit status 0 means the tree contains this unique path and both identifiers. Missing or conflicting data and all other models return 1. This mode skips APFS and USB, reads no keystrokes and never opens an HID device. The result cannot establish that the keyboard will deliver events to the boot kernel. JSON reports use `scope` = `local_mac` and `assessment` = `keyboard_transport`. The `keyboard_path` is present only for `keyboard_status` = `keyboard_observed`, otherwise its value is `null`. The fields `keyboard_input_verified`, `physical_boot_verified` and `installable` stay false.

Use `--keyboard` with `--lang` and optionally `--json` or `--markdown`. Combining it with a different check returns 2.

## Interpretation

The local report compares hardware with two [simulated kernel targets](../profile.rs).

| Model | Processor | Target type | Platform |
| --- | --- | --- | --- |
| `Mac16,12` · MacBook Air 13-inch | Apple M4 | `J713` | `t8132` |
| `Mac17,10` | Apple M5 Max | `K116c` | `t6050` |

Local JSON uses `scope` = `local_mac`. The `simulated_models` list names both targets. The selected `simulated_model` is `null` if no target can be selected. Check `profile` for the actual comparison result.

| Field | Meaning |
| --- | --- |
| `match` | Static hardware matches the selected target. The firmware handoff, device initialization and physical boot remain unverified. |
| `missing_profile` | Apple silicon detected, but this model has no matching boot target. |
| `unsupported` / `virtual` | This architecture or virtual machine cannot establish physical compatibility. |
| `incomplete` / `conflict` / `memory` | Required information is missing, identifiers disagree or the memory geometry differs from the kernel's limits. |
| `observed` | A writable APFS data volume and a single internal solid-state backing device were reported. Available capacity is shared. The checker cannot determine how far the APFS container can shrink. |
| `uncertain` / `unsuitable` / `insufficient` | Storage facts are incomplete, a required property is false or the requested space exceeds current free bytes. |
| System, Preboot, Recovery | Observed APFS roles in the data volume's container. Presence alone does not demonstrate that the system can boot or recover. |
| `standalone_blockers` | Known hardware and platform gaps. Physical boot, native storage and input, firmware maintenance and recovery remain open. No result authorizes a write. |

## Commands

```sh
./LumaCheck --help
./LumaCheck --lang en --brief
./LumaCheck --lang en --markdown --plan-gib 64
./LumaCheck --json --require-profile
./LumaCheck --json --luma-only
```

`--plan-gib` accepts a positive integer and compares your proposed budget with free bytes in the current APFS container. It sets no minimum and does not simulate deleting macOS. Redirection is optional, for example `./LumaCheck --markdown > LumaCheck.md`. Use `--lang en|de|zh|fr|it|fi` for the human report. If omitted, the tool checks the terminal locale and falls back to English.

Normal status 0 means the report was generated. `--require-profile` returns 1 for any hardware status other than `match`. Status 2 indicates invalid arguments, an unsupported host OS or an output error. `--luma-only` returns 3 when standalone deployment is blocked. It cannot be combined with `--brief`, `--require-profile` or `--usb`. Local JSON reports set `installable` and `standalone_ready` to false for every model in this version. Unknown values are `null`.

## Build

Run in `Kernel` with a recent stable Rust compiler and macOS command line tools. The checker uses Rust's standard library. The [kernel](../../README.md) remains freestanding and uses its own compiler settings.

```sh
sh apple/check/build.sh
./build/check/LumaCheck --brief
```

The script runs the Rust tests first. To create a universal binary, install the Rust standard library for both `aarch64-apple-darwin` and `x86_64-apple-darwin` and run `sh apple/check/build.sh --universal`. `HOST_RUSTC` can select the host compiler. The release was built with Rust 1.100.1. No Cargo dependencies or third-party libraries are used. The macOS executable links to Apple's libSystem. The host utility is never linked into the OS.

## Scope and privacy

The local check runs fixed queries with `sysctl`, `ioreg` and `diskutil`. Under translation it uses the native `sysctl` via `arch` to read the hardware page size. Only `--usb` requests the product type, device identifier and boot state from `devicectl list devices` for comparison with `ioreg`. LumaCheck filters bounded output in memory and sends no report. Device node names are observations only. Raw property lists, hardware serials, unique USB identifiers, disk identifiers, volume names, user names, network addresses and physical memory addresses are excluded from reports. A report can still identify a hardware configuration. Review it before sharing.

Apple silicon uses an internal boot policy and OS-specific startup files. A future sole user OS would still need Apple boot infrastructure. See [Apple's boot process](https://support.apple.com/guide/security/secac71d5623/web) and [the platform layout described by Asahi](https://asahilinux.org/docs/platform/open-os-interop/). LumaOS does not implement a replacement firmware maintenance or recovery process.

## Deutsch

**Starte LumaCheck für die vollständige Prüfung direkt auf dem vorgesehenen Mac.** Lade dort [LumaCheck-0.9.8-macOS.zip](https://github.com/MarcelWeissgerberIT/LumaOS/releases/download/v0.9.8/LumaCheck-0.9.8-macOS.zip) aus der [Vorabversion 0.9.8](https://github.com/MarcelWeissgerberIT/LumaOS/releases/tag/v0.9.8) herunter. Entpacke die Datei und öffne das Terminal im entpackten Ordner. Ein USB-Stick ist überflüssig.

```sh
./LumaCheck --lang de --brief
./LumaCheck --lang de --luma-only
```

Der erste Befehl zeigt eine kurze Modellübersicht ohne Laufwerks- und USB-Abfragen. Der zweite prüft das Ziel **LumaOS als einziges Betriebssystem**. Status 3 bedeutet, dass dafür noch Voraussetzungen fehlen. Die Prüfung verändert weder Laufwerke noch Startoptionen. Ein gewünschtes Platzbudget lässt sich mit `--plan-gib 64` vergleichen. Freier Speicher ist keine Zusage, dass APFS um diesen Betrag verkleinert werden kann. Die Rollen System, Preboot und Recovery beziehen sich auf den aktuellen APFS-Verbund. Ein vorhandenes Recovery-Volume beweist noch keine funktionierende Wiederherstellung.

### Interne Tastatur des MacBook Air

Starte die optionale Prüfung **direkt auf dem 13-Zoll-MacBook Air mit M4** unter macOS.

```sh
./LumaCheck --lang de --keyboard
./LumaCheck --keyboard --json
```

LumaCheck prüft zunächst das lokale J713-Profil. Der Gerätepfad `/arm-io/dockchannel-mtp/mtp-transport/keyboard` muss eindeutig sein. Auch die Kennungen von DockChannel und MTP müssen mit dem [veröffentlichten J713-Gerätebaum](https://github.com/aurora-silicon/adt-collection/blob/main/live/27.2/t8132-j713.txt#L4392-L4440) übereinstimmen. Andere Firmwareversionen können abweichende Daten liefern. Status 0 bestätigt die Angaben im Gerätebaum. Bei anderen Modellen oder unklaren Ergebnissen endet die Abfrage mit Status 1.

Die Prüfung liest keine Tastendrücke, öffnet kein Eingabegerät und überspringt APFS und USB. Ob der Startkern echte Tastendrücke empfängt, bleibt offen. Verwende `--keyboard` bei Bedarf mit `--lang` und `--markdown` oder `--json`. Die Kombination mit anderen Prüfungen ergibt Status 2.

### Erkennung über USB

Verbinde einen laufenden Mac per USB-Datenkabel. Starte die folgende Abfrage auf dem Rechner mit LumaCheck und einer kompatiblen Version von Apples `devicectl`.

```sh
./LumaCheck --lang de --usb
./LumaCheck --usb --json
```

Der Standardbericht meldet lediglich, ob ein weiterer Mac erkannt wurde. Nur `--usb` gleicht die Gerätekennung im Arbeitsspeicher mit dem lokalen Geräteverzeichnis ab. LumaCheck fordert keine Kopplung an und führt auf dem verbundenen Mac keine Befehle aus. Fehlt das Werkzeug oder ist die Zuordnung nicht eindeutig, bleibt das Modell unbekannt und der Befehl endet mit Status 1. Bei Status 0 steht das Modell fest. Angaben zu Prozessor, Zieltyp und Plattform stammen aus dem simulierten Profil. Die USB-Abfrage prüft weder das vollständige Hardwareprofil noch die Laufwerke.

**Bitte macOS und die Apple-Startbereiche vorerst behalten.** Für das 13-Zoll-MacBook Air mit M4 (`Mac16,12`) und den Mac mit M5 Max (`Mac17,10`) gibt es simulierte Startprofile. Bei beiden stehen der physische Start, Eingabe- und SSD-Treiber sowie Firmwarepflege und Wiederherstellung aus. Auch bei einem späteren Betrieb mit LumaOS als einzigem Nutzersystem bleiben auf Apple Silicon [Apple-Startkomponenten](https://support.apple.com/de-de/guide/security/secac71d5623/web) erforderlich.

LumaCheck verschickt keine Berichte und gibt keine Seriennummern oder eindeutigen USB-Gerätekennungen aus. `./LumaCheck --lang de --markdown > LumaCheck.md` speichert auf Wunsch einen Bericht. Prüfe vor dem Teilen, welche Hardwaredaten du weitergeben möchtest. Das vorgebaute Programm ist lokal signiert und nicht von Apple notarisiert. Falls macOS es blockiert, kannst du den geprüften Quellcode mit der [Bauanleitung](#build) selbst kompilieren. Die Startsicherheit bleibt dabei unverändert.
