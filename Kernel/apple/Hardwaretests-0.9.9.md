# LumaOS 0.9.9 · MacBook Air M4

[Deutsch](#deutsch) · [English](#english) · [LumaCheck](check/README.md) · [QEMU](RAM-System.md)

## Deutsch

**Der Kaltstart auf dem 13-Zoll-MacBook Air M4 ist offen.** Das angeschlossene Gerät meldet sich über USB als `Mac16,12`. Das ist die Modellkennung für das Testziel J713. Der USB-Test kann weder den internen Datenträger des Air prüfen noch dessen Startauswahl ändern.

Die Vorabversion enthält keinen Installer. Der Start über die Apple-Firmware setzt ein getrenntes, auf dem Air durch den Eigentümer freigegebenes Startsystem voraus. Eine Datei mit der Endung `.macho`, ein Volume mit dem Namen LumaOS oder die Mac-App allein genügen dafür nicht. [Apple beschreibt die lokale Startrichtlinie](https://support.apple.com/de-de/guide/security/secac71d5623/web) und die [Wahl des Startvolumes](https://support.apple.com/de-de/guide/mac-help/mchlp1034/mac). Behalte macOS, FileVault, Startsicherheit und Wiederherstellung unverändert.

### Was sich auf dem Air bereits prüfen lässt

Lade das [Testpaket](https://github.com/MarcelWeissgerberIT/LumaOS/releases/download/v0.9.9/LumaOS-0.9.9-Air.zip) direkt auf dem Air und entpacke es in Downloads. Die folgenden Befehle lesen Modell- und Volumeinformationen. Sie benötigen keine Administratorrechte und keinen USB-Stick.

```sh
cd "$HOME/Downloads/LumaOS-0.9.9-Air"
./LumaCheck --lang de --brief --require-profile
./LumaCheck --lang de --startup
./LumaCheck --lang de --keyboard
```

Der [Prüfer](check/README.md#deutsch) ist lokal signiert und hat keine Apple-Notarisierung. Wenn macOS ihn blockiert, kannst du den geprüften Quellcode lokal bauen. Bei einer Installation mit ausschließlich macOS ist kein LumaOS-Kandidat zu erwarten. Eine fehlende oder unvollständige Zuordnung ist kein Grund, Laufwerke umzubenennen oder zu löschen.

### Abnahme am Gerät

| Schritt | Stand | Erforderliche Beobachtung |
| --- | --- | --- |
| Modell über USB | Bestätigt | Ein einzelner verbundener Mac meldet `Mac16,12`. |
| Lokales Hardwareprofil | Offen | Der vollständige Abgleich auf dem Air bestätigt J713, T8132 und den tatsächlichen Speicher. |
| Eigenes Startsystem | Fehlt laut bisheriger Gerätekonfiguration | Getrenntes, vom Eigentümer freigegebenes Startsystem neben dem wieder startbaren macOS. Der Volumeprüfer kann nur einen Kandidaten melden. |
| Einmaliger Start | Blockiert | Die echte Firmware lädt das freigegebene Abbild und übergibt gültige Startdaten. Alle vier Anzeigeschritte schließen ab. |
| Anzeige und Dienste | Offen | Die Startansicht zeigt die festgestellte Speichergröße. Die Laufzeit steigt über einen Minutenwechsel. Keine Verzerrungen an Bildschirmrand und Kameraaussparung. |
| Standardstart | Blockiert | Erst nach einem erfolgreichen Einzelstart und geprüftem Rückweg das eigene Startsystem als Standard testen. Zwei Starts aus ausgeschaltetem Zustand erreichen LumaOS ohne macOS-Anmeldung, Tastendruck oder Kabel. |
| Rückweg | Offen | Der Eigentümer kann über die Apple-Startoptionen weiterhin macOS und Wiederherstellung erreichen. |
| Tastatur, SSD und Desktop | Offen | Der [MTP-Empfänger](keyboard/README.md) benötigt noch eine echte Initialisierung. Interne SSD, dauerhafte LumaFS-Daten und grafische LumaOS-Benutzeranmeldung sind auf diesem Startpfad noch nicht verfügbar. |

Für den Testbericht reichen Modell, Versionsnummer, letzte sichtbare Phase, beobachtete Laufzeit und Ergebnis. Keine vollständigen Gerätebäume, Seriennummern, Volume-IDs oder Zugangsdaten veröffentlichen.

## English

**Physical cold boot is unverified.** USB identified the 13-inch M4 Air as `Mac16,12`. The commands above are local read-only checks to run on the Air. Omit `--lang de` for the default language. A volume name and APFS roles can indicate a candidate. They cannot establish firmware authorization, selection as the default or actual startup.

Release 0.9.9 has no installer. An independent owner-authorized boot environment on this Mac is missing. Preserve macOS, startup security, FileVault and recovery. No part of the test package changes them.

Before considering default boot, verify the local hardware profile, a separate authorized startup environment, a one-time physical handoff, all four display phases, the reported RAM, uptime over a minute boundary, correct panel geometry and a working path back to macOS and recovery. Acceptance requires two independent power-ons to LumaOS without cables, key presses or macOS login. All these on-device tests remain open. Internal MTP initialization, persistent SSD storage and the full desktop with account login also remain open. No user data from the desktop VM is accessible in the early RAM system.

The [reset test](test_reset.py) exercises independent fresh QEMU starts at EL1 and EL2, a virtual hardware reset and five malformed images. Its test-only ROM does not implement Apple firmware authentication or prove bootability on a physical Mac.
