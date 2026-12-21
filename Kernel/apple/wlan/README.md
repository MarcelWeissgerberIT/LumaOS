# Apple N1 auf dem K116c

**LumaOS 0.9.9 liest das K116c-Geräteprofil und bereitet die Gerätedaten für einen künftigen Treiber auf. Der interne Funk bleibt in beiden Apple-Profilen offline.** Der [Apple-Silicon-Port](../README.md) startet im Test mit einer nachgebildeten Firmwareübergabe. Ein separater, rein lesender Vergleich nutzt die tatsächlich vom Mac veröffentlichten Felder.

## Abgrenzung zum MacBook Air mit M4

Beim [MacBook Air mit M4 und 13-Zoll-Display](https://support.apple.com/en-us/122209) mit der Kennung `Mac16,12` überspringt der [ADT-Leser](../adt.rs) den N1-Abgleich. Der [Gerätebaum für J713](https://github.com/AsahiLinux/linux/blob/asahi/arch/arm64/boot/dts/apple/t8132-j713.dts) nennt für WLAN den Broadcom-Platinentyp `apple,garden`. Der Übergabeblock für Centauri bleibt in LumaOS leer. Der [Air-Test](../test_air.py) prüft das Verhalten in QEMU. Eine Funkverbindung auf dem Gerät wurde damit nicht geprüft.

## Was der Kernel prüft

[Apple bestätigt den N1](https://support.apple.com/en-afri/guide/deployment/dep268652e6c/1/web/1.0) für das 16-Zoll-MacBook-Pro mit M5 Max. Das [K116c-Geräteprofil](https://github.com/aurora-silicon/linux/blob/integration/aurora/arch/arm64/boot/dts/apple/t6050-k116c.dts) nennt die Modellkennung `Mac17,10`, die Board-ID 6 und den zum Board gehörenden Firmwaredateinamen. Es kennzeichnet den Hardwarestart ausdrücklich als ungeprüft.

Im [Apple Device Tree](../adt.rs) müssen die Funktion `centauri-alpha`, ihre beiden Geschwister und die Mapper folgenden gemeinsamen Aufbau haben.

| Knoten unter `/arm-io` | Funktion |
| --- | --- |
| `apcie0/pci-bridge0/centauri-control` | Steuerfunktion, DART-Stream 1 |
| `apcie0/pci-bridge0/centauri-alpha` | WLAN, DART-Stream 2 |
| `apcie0/pci-bridge0/centauri-beta` | Weitere Funkfunktion, DART-Stream 3 |
| `dart-apcie0/mapper-apcie0-{control,alpha,beta}` | Je ein eindeutiges Übersetzungsziel für Gerätezugriffe |

Die [Implementierung](../wlan.rs) verknüpft `iommu-parent` mit der Referenz des zugehörigen Mappers. Sie prüft auch den jeweiligen Elternpfad, Typ, Status und die Streamnummer. Für die WLAN-Funktion müssen die Profilmerkmale `built-in` und `network-interface-unit-en` übereinstimmen.

Erst bei vollständiger Übereinstimmung entsteht ein privilegierter Beschreibungsblock. Er enthält die aus den IDs berechnete Plattformkennung `0x66050`, die vorgesehene Protokollversion 27, den Interrupt 1523, die Anzahl der gültigen PCIe-Parametereinträge und den Dateinamen `apple/centauri/k116c-ftab.bin`. Aus den Eigenschaften `reg` und `ranges` berechnet der Kernel vier Busadressen für Port, PHY, Interrupt-Routing und DART. Der jeweilige Bereich muss vollständig in genau ein Fenster passen. Die Adressen bleiben Zahlen. Es wird keine dieser Hardwareadressen abgebildet oder angesprochen.

| Status | Bedeutung |
| --- | --- |
| 0 | Kein passender Eintrag |
| 1 | Nur ein Centauri-Steuerknoten ist bekannt |
| 2 | Der WLAN-Funktion fehlen Profilmerkmale |
| 3 | Geräte- und Plattformbeschreibung geprüft, Beschreibungsblock vorhanden |
| 4 | Deaktivierte, unvollständige oder widersprüchliche Zuordnung |

## Was bis zum Funkbetrieb fehlt

Die [gemeinsame Beschreibung der K114/K116-Boards](https://github.com/aurora-silicon/linux/blob/integration/aurora/arch/arm64/boot/dts/apple/t6050-k114-k116.dtsi) ordnet den N1 dem PCIe-Port 0 zu. Für andere T6050-Geräte gibt es inzwischen [Treiber für das N1-Protokoll 27](https://github.com/aurora-silicon/linux/pull/938), einen [Testbericht auf dem J716c](https://github.com/aurora-silicon/linux/pull/945) und einen [Vorschlag für das Herstellen der Verbindung und die Übergabe an einen Kernel](https://github.com/omacom/m1n1/pull/34). Laut [Aurora-Übersicht](https://github.com/aurora-silicon/linux/discussions/142) ist der K116c ein eigenes Ziel ohne entsprechenden Startnachweis.

LumaOS hat für dieses Board noch keine verifizierte Strom- und PCIe-Initialisierung, keine eingerichtete DMA-Isolation, keine Interruptzustellung und keinen Firmwarestart. Protokollversion und Dateiname bezeichnen die vorgesehene Konfiguration. Weder Version noch Funkbereitschaft wurden am N1 ausgehandelt. Keine Firmware wird mitgeliefert. Die Erkennung ändert den WLAN-Zustand von macOS nicht.

## Nachprüfen

Im Verzeichnis `Kernel` ausführen.

```sh
sh apple/build.sh
python3 -Bu apple/test.py
python3 -Bu apple/test_air.py
python3 -Bu apple/wlan/check.py
```

Der [WLAN-Test](check.py) prüft 19 Profilfälle und 14 fehlerhafte Zuordnungen oder Ressourcenbeschreibungen. Der allgemeine Starttest ergänzt zwei Fälle mit mehrdeutigen Einträgen. Im Fehlerfall überprüft der WLAN-Test, dass der Beschreibungsblock leer bleibt.

Auf dem K116c prüfte `python3 -Bu apple/wlan/check.py --host` zusätzlich die über `sysctl` und `ioreg` veröffentlichten Merkmale. Die drei von macOS erkannten PCIe-Funktionen des Herstellers `106b` hatten die Kennungen `1901`, `1902` und `1903`. Der WLAN-Dienst war der Alpha-Funktion zugeordnet. Diese IDs beschreiben den Zustand nach dem macOS-Treiberstart. Der Kernel setzt sie beim Booten nicht voraus.

Der Hosttest übernimmt ausgewählte Geräteeigenschaften, ersetzt Mapper-Referenzen und lässt die Schreibwerte der Parametereinträge weg. In der Test-VM bestätigte der Rust-Kernel die Adressübersetzung und 17 Parametereinträge dieses Profils. Rohdaten der Registry, MAC-Adressen, Zugangsdaten und Netzwerklisten werden weder als Testdaten abgelegt noch protokolliert.
