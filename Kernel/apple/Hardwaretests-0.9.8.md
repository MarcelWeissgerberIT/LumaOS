# LumaOS 0.9.8 · MacBook Air M4

[Deutsch](#deutsch) · [English](#english) · [LumaCheck](check/README.md) · [MTP](keyboard/README.md)

## Deutsch

**Auf dem 13-Zoll-Air mit M4 (`Mac16,12`, J713) steht der erste physische Start noch aus.** Das ARM64-Abbild dient der Diagnose. Es enthält keinen Installer. Für die Prüfungen dieser Vorabversion bleiben macOS, Startsicherheit und Wiederherstellung unverändert.

Die USB-Prüfung hat die Modellkennung bestätigt. Der Startbildschirm und die Tastatureingaben stammen aus QEMU mit synthetischen Firmwaredaten und zwei nachgebildeten Empfangsregistern. Die 16 GiB im Test sind eine Vorgabe der Simulation.

| Test am Gerät | Stand | Woran wir einen Erfolg erkennen |
| --- | --- | --- |
| Hardwareprofil und Tastaturpfad | Offen, unter macOS prüfbar | Auf dem Air melden `./LumaCheck --lang de --brief --require-profile` und `./LumaCheck --lang de --keyboard --json` jeweils Status 0. Das Feld `keyboard_status` enthält `keyboard_observed`. |
| Kaltstart ohne USB-Stick | Blockiert, freigegebener Startpfad fehlt | Die Firmware übergibt die Kontrolle an das veröffentlichte Mach-O. Der Kernel erreicht den Einstieg und prüft die tatsächlichen Startdaten. |
| Start-CPU und Speicher | Offen nach dem Kaltstart | Die M4-Kernkennung und die Kernzuordnung stimmen überein. Timer und Schutzbits lassen sich prüfen, die 16-KiB-Speicherübersetzung und beide isolierten Dienste laufen. |
| Internes Display | Offen nach dem Kaltstart | Die vier Phasen erscheinen auf dem Panel, die Uhr läuft über den Minutenwechsel und die Darstellung bleibt ohne Versatz. Auflösung, Zeilenlänge und Farbtiefe werden für das Gerät festgehalten. |
| Tastatur-Coprozessor | Blockiert, Initialisierung fehlt | Eine vertrauenswürdige Startstufe startet MTP, richtet DART ein und übergibt den Empfangskanal exklusiv. Anmeldung und Bereitschaftsmeldung treffen am Empfänger ein. |
| Eingebaute Tastatur | Offen nach der MTP-Übergabe | Enter öffnet die Kernelinformationen, Esc kehrt zurück. Die Anzeige reagiert auf Drücken und Loslassen und die Uhr läuft weiter. |

Ein erfolgreicher Gerätebaumtest bestätigt nur die sichtbare Hardwarebeschreibung. Die [MTP-Übergabe](keyboard/README.md) benötigt zusätzliche Software. Die Anzeige „Tastatur bereit“ in der [Simulation](Keyboard-QEMU.png) belegt keine Eingabe am Gerät.

Für einen späteren Testbericht genügen Version, Modellkennung, freigegebener Startweg, letzte erreichte Phase und Beobachtung. Bitte keine Seriennummern, Geräte-IDs, kompletten Gerätebäume oder Eingabeprotokolle veröffentlichen.

## English

**Physical boot and internal keyboard input remain unverified on the 13-inch M4 Air (`Mac16,12`, J713).** The USB check identified the model. The display and input tests used QEMU, synthetic firmware data and two simulated FIFO registers. This diagnostic release includes no installer. Leave macOS, startup security and recovery volumes unchanged.

| On-device test | Status | Evidence required |
| --- | --- | --- |
| Local hardware and keyboard path | Pending, can run under macOS | On the Air, both `./LumaCheck --brief --require-profile` and `./LumaCheck --keyboard --json` exit with status 0. The latter reports `keyboard_observed`. This checks the device tree only. |
| Cold boot without a USB stick | Blocked by the missing authorized boot path | Firmware enters the published Mach-O and the kernel validates the physical handoff. |
| Boot CPU and memory | Pending cold boot | M4 identity and affinity match, the timer advances, protection checks pass and both services run with 16 KiB translation. |
| Built-in display | Pending cold boot | All four stages appear on the panel. The clock crosses a minute boundary without corruption. Record the actual resolution, stride and depth. |
| Keyboard coprocessor | Blocked by missing startup software | A trusted stage starts MTP, sets up DART and hands over exclusive receive access. The receiver gets registration and ready messages. |
| Physical key input | Pending MTP handoff | Enter shows kernel details, Escape returns, and the indicator responds to press and release while the clock continues. |

For future reports, include the version, model, authorized boot path, last completed stage and observations. Omit serial numbers, unique IDs, full device trees and input logs.
