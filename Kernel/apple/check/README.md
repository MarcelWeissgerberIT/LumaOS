# LumaCheck · LumaOS 0.9.6

[Deutsch](#deutsch) · [Build](#build) · [Source](https://github.com/MarcelWeissgerberIT/LumaOS/tree/v0.9.6/Kernel/apple/check)

**Run this on the Mac you intend to test.** LumaCheck is a read-only macOS program. It runs locally without a USB stick or a LumaOS installation. A Mac connected by cable can appear in the report, but all model, CPU, memory and disk results describe the Mac running the program. No report is sent.

**No physical Mac is cleared for installation in 0.9.6.** Keep macOS and the Apple boot and recovery volumes. The [Apple boot image](../README.md) runs diagnostic services with a simulated firmware handoff. The desktop runs on the separate QEMU target.

## Run on a second Mac

1. Download `LumaCheck-0.9.6-macOS.zip` from the [0.9.6 prerelease](https://github.com/MarcelWeissgerberIT/LumaOS/releases/tag/v0.9.6) on the target Mac. Extract it and open Terminal in the extracted folder. The universal binary targets macOS 11 or later. Its Intel slice can report an unsupported processor.
2. Run `./LumaCheck --brief` for a short profile. It skips disk and USB probes. Run `./LumaCheck` for a full report.
3. For the goal of running LumaOS as the only operating system, run `./LumaCheck --luma-only`. This produces a report and exits with status 3. **It never erases a volume.** Do not remove the working OS, change boot security or enter DFU.

The downloadable binary has a local ad hoc signature and no Apple notarization. If macOS blocks it, build the reviewed source locally. No change to system security is needed for the source build.

## Interpretation

| Field | Meaning |
| --- | --- |
| `match` | Static hardware matches the [one simulated target](../profile.rs). The firmware handoff, device initialization and physical boot remain unverified. |
| `missing_profile` | Apple silicon detected, but this model has no matching boot target. This includes MacBook Air models in 0.9.6. |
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
./LumaCheck --json --luma-only
```

`--plan-gib` accepts a positive integer. The number is your proposed budget, not a required minimum. It is compared with free bytes in the current APFS container. It does not simulate deleting macOS. Redirection is optional, for example `./LumaCheck --markdown > LumaCheck.md`. Use `--lang en|de|zh|fr|it|fi` for the human report. If omitted, the tool checks the terminal locale and falls back to English.

Normal status 0 means the report was generated. `--require-profile` returns 1 for any hardware status other than `match`. Status 2 indicates invalid arguments, an unsupported host OS or an output error. `--luma-only` returns 3 when standalone deployment is blocked. It cannot be combined with `--brief` or `--require-profile`. A JSON consumer must check `installable` and `standalone_ready`, both false for every model in this version. Unknown values are `null`.

## Build

Run in `Kernel` with a recent stable Rust compiler and macOS command line tools. The checker uses Rust's standard library. The [kernel](../../README.md) remains freestanding and uses its own compiler settings.

```sh
sh apple/check/build.sh
./build/check/LumaCheck --brief
```

The script runs the Rust tests first. To create a universal binary, install the Rust standard library for both `aarch64-apple-darwin` and `x86_64-apple-darwin` and run `sh apple/check/build.sh --universal`. `HOST_RUSTC` can select the host compiler. The release was built with Rust 1.100.1. No Cargo dependencies or third-party libraries are used. The macOS executable links to Apple's libSystem. The host utility is never linked into the OS.

## Scope and privacy

The checker runs fixed local queries with `sysctl`, `ioreg` and `diskutil`. Under translation it uses the native `sysctl` via `arch` to read the hardware page size. Output is bounded and filtered in memory. Device node names are observations only. Raw property lists, hardware serials, USB identifiers, disk identifiers, volume names, user names, network addresses and physical memory addresses are excluded from reports. A report can still identify a hardware configuration. Review it before sharing.

Apple silicon uses an internal boot policy and OS-specific startup files. A future sole user OS would still need Apple boot infrastructure. See [Apple's boot process](https://support.apple.com/guide/security/secac71d5623/web) and [the platform layout described by Asahi](https://asahilinux.org/docs/platform/open-os-interop/). LumaOS does not implement a replacement firmware maintenance or recovery process.

## Deutsch

**Starte LumaCheck direkt auf dem vorgesehenen MacBook Air.** Lade das [Mac-Paket](https://github.com/MarcelWeissgerberIT/LumaOS/releases/tag/v0.9.6) dort herunter und entpacke es. Öffne das Terminal im entpackten Ordner. Ein USB-Stick ist überflüssig. Am Kabel erkennt der Prüfer unter Umständen einen weiteren Mac. Modell und Laufwerk ermittelt er ausschließlich auf dem Rechner, auf dem er läuft.

```sh
./LumaCheck --lang de --brief
./LumaCheck --lang de --luma-only
```

Der erste Befehl zeigt eine kurze Modellübersicht ohne Laufwerks- und USB-Abfragen. Der zweite prüft das Ziel **LumaOS als einziges Betriebssystem**. Status 3 bedeutet, dass dafür noch Voraussetzungen fehlen. Die Prüfung verändert weder Laufwerke noch Startoptionen. Ein gewünschtes Platzbudget lässt sich mit `--plan-gib 64` vergleichen. Freier Speicher ist keine Zusage, dass APFS um diesen Betrag verkleinert werden kann. Die Rollen System, Preboot und Recovery beziehen sich auf den aktuellen APFS-Verbund. Ein vorhandenes Recovery-Volume beweist noch keine funktionierende Wiederherstellung.

**Bitte macOS und die Apple-Startbereiche vorerst behalten.** Das MacBook Air hat noch kein freigegebenes Startprofil. Selbst beim simulierten Ziel Mac17,10 stehen der physische Start, Eingabe- und SSD-Treiber sowie Firmwarepflege und Wiederherstellung aus. Auch bei einem späteren Betrieb mit LumaOS als einzigem Nutzersystem bleiben auf Apple Silicon [Apple-Startkomponenten](https://support.apple.com/de-de/guide/security/secac71d5623/web) erforderlich.

LumaCheck läuft lokal und überträgt keine Daten. `./LumaCheck --lang de --markdown > LumaCheck.md` speichert auf Wunsch einen Bericht. Teile für die Modellbestimmung am besten nur die erste Zeile der Kurzfassung. Das vorgebaute Programm ist lokal signiert und nicht von Apple notarisiert. Falls macOS es blockiert, kannst du den geprüften Quellcode mit der [Bauanleitung](#build) selbst kompilieren. Die Startsicherheit bleibt dabei unverändert.
