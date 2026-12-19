# Apple N1 im Startabbild

**Stand 0.8** Das Startabbild erkennt den beschriebenen WLAN-Pfad des Mac17,10 und zeigt seinen Prüfstatus. Es lässt den Funk unverändert. Es gibt noch keine WLAN-Verbindung über den internen N1.

[Apple nennt den Modelltyp](https://support.apple.com/en-us/108052) und bestätigt [N1 und Wi-Fi 7 für MacBook Pro mit M5 Max](https://www.apple.com/ca/newsroom/2026/03/apple-introduces-macbook-pro-with-all-new-m5-pro-and-m5-max/). Die hier verwendeten Knotennamen und ihre Zuordnung stammen aus einem lokalen, rein lesenden Vergleich der macOS-Registry auf diesem Gerät. Sie sind ein eng begrenztes Geräteprofil. Apple beschreibt im [XNU-Quelltext](https://github.com/apple-oss-distributions/xnu/blob/main/pexpert/pexpert/device_tree.h) den Aufbau des Gerätebaums. Der freistehende Rust-Code benötigt weder XNU noch macOS.

## Prüfung im Abbild

Nach der Validierung des gesamten Apple Device Tree (ADT) sucht der Bootcode die Funktion `centauri-alpha` mit dem Typ `pcie-device`, gesetztem `built-in` und dem Schnittstelleneintrag `network-interface-unit-en` des beobachteten Profils. Der Verweis `iommu-parent` muss eindeutig auf den passenden DART-Mapper zeigen. Der Vergleich prüft dessen Namen, Typ, Kompatibilität, Status und die vier Byte große `reg`-Eigenschaft. Er schreibt keine Register. DART bezeichnet Apples [Adressübersetzung für Gerätezugriffe](https://github.com/torvalds/linux/blob/master/Documentation/devicetree/bindings/iommu/apple%2Cdart.yaml).

| Zustand | Beobachtung |
| --- | --- |
| 0 | Kein passender Eintrag |
| 1 | Nur der Centauri-Steuerknoten ist bekannt |
| 2 | Der PCIe-Funktion fehlen Profilmerkmale |
| 3 | WLAN-Funktion und DART-Verweis stimmen mit dem Profil überein |
| 4 | Der Eintrag ist deaktiviert, widersprüchlich oder mehrdeutig |

Auch Zustand 3 ist eine Aussage über die Gerätebeschreibung. Er bestätigt weder eine laufende Firmware noch eine funktionierende DMA-Isolation. Der Code lädt keine Firmware, initialisiert keine PCIe-Funktion und sendet keine Daten. Für Firmwarestart, Nachrichtenformat, DMA-Warteschlangen und Funkbetrieb fand sich in den geprüften öffentlichen Unterlagen keine ausreichende N1-Spezifikation. [Asahis M5-Tabelle](https://asahilinux.org/docs/platform/feature-support/m5/) führt PCIe, DART und WLAN derzeit als offen.

## Reproduzierbare Prüfung

Im Verzeichnis `Kernel/apple` mit den Build-Werkzeugen und QEMU ausführen.

```sh
sh build.sh
python3 -B wlan/check.py
```

Die synthetischen Testfälle prüfen die Zuordnung und Ablehnung von Gegenbeispielen im Startabbild. Auf einem Mac17,10 kann zusätzlich `python3 -B wlan/check.py --host` genutzt werden. Der optionale Abgleich liest mit `sysctl` und `ioreg` den Modelltyp sowie die Zuordnung von PCIe-Funktion, `AppleWLANDriver` und Mapper. Die zusätzliche Kontrolle der übergeordneten Pfade findet nur im Hosttest statt. Er übergibt dem Testabbild ausschließlich die geprüften Profilmerkmale und eine neu gesetzte Testreferenz. Die Rohdaten der Registry werden weder ausgegeben noch gespeichert. Der Test greift nicht auf WLAN-Netze zu und startet den Mac nicht neu.
