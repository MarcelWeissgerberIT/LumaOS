# Das WLAN des Macs für LumaOS 0.9 nutzen

LumaOS startet standardmäßig ohne Netzwerkgerät. Mit `--mac-wifi` prüft der Starter unmittelbar vor dem Start der VM, ob macOS eine aktive WLAN-Verbindung als IPv4-Standardroute verwendet. Der Gast nutzt anschließend VirtIO-Ethernet und das [QEMU-Benutzernetzwerk](https://www.qemu.org/docs/master/system/devices/net.html). Die Anmeldung am Funknetz und der Betrieb des WLAN-Chips bleiben bei macOS. Für den internen N1 gibt es separat die [Geräteerkennung im Apple-Abbild](apple/wlan/README.md).

**Die Prüfung ist eine Momentaufnahme.** Sie garantiert keine Internetverbindung und stellt keine Sicherheitsgrenze dar. Die VM ist nicht an den WLAN-Adapter gebunden. Spezifischere Routen, VPNs oder spätere Änderungen können andere Wege wählen. Bei einem Wechsel auf Ethernet kann der Gast weiter kommunizieren. Wer das ausschließen möchte, beendet die VM und startet sie ohne Netzwerkoption neu.

## Starten

Auf dem Mac im Verzeichnis `Kernel` ausführen. Für den Desktop genügt der erste Befehl. Die zweite Zeile ist eine Alternative für den Textmonitor.

```sh
./Desktop.command --mac-wifi
./Start.command --monitor --mac-wifi
```

Der Starter meldet die erfolgreiche Prüfung im Terminal. Falls er die WLAN-Route nicht bestätigen kann, startet er die VM nicht. Es erfolgt kein stiller Wechsel zu einem anderen Netzwerkmodus. Der Starter fragt weder WLAN-Namen noch WLAN-Kennwort an. Die Passphrase beim Start gehört zum verschlüsselten LumaFS.

Auf dem Desktop öffnet **F9** den Browser. Für einen öffentlichen Funktionstest `http://example.com/` eingeben und bestätigen. Im Textmonitor zuerst **f** drücken, nach `URL>` dieselbe Adresse eingeben und die Eingabetaste drücken. Der Test ist freiwillig. Der Start selbst sendet keine Anfrage an die Beispielseite.

**HTTP ist unverschlüsselt.** Keine Zugangsdaten, privaten Adressen oder vertraulichen Suchbegriffe eingeben. Ein Abruf überträgt die angeforderte Adresse an die Gegenstelle und kann eine DNS-Abfrage auslösen. Bei [HTTPS](HTTPS.md) prüft Zunder unterstützte RSA-Ketten gegen die eingebauten Stammzertifikate. Die gleichen Optionen wie bei `--network` erlauben die Bindung an einzelne Server.

## Prüfung und Grenzen

1. `networksetup -listallhardwareports` ordnet das WLAN-Gerät seiner Schnittstelle zu. Der Starter setzt keine feste Gerätenummer voraus.
2. Das macOS-Kommando [route](https://github.com/apple-oss-distributions/network_cmds/blob/main/route.tproj/route.8) liest mit `-n get -inet` die lokale IPv4-Standardroute und die Wege für zwei numerische Beispieladressen aus verschiedenen IPv4-Hälften. Diese drei Abfragen versenden keine Testpakete an die Ziele. Alle müssen auf denselben WLAN-Anschluss zeigen.
3. [ifconfig](https://github.com/apple-oss-distributions/network_cmds/blob/main/ifconfig.tproj/ifconfig.c) muss die Schnittstelle als aktiv, betriebsbereit und mit IPv4-Adresse melden. Der Starter protokolliert keine Rohdaten dieser Prüfungen und übermittelt dem Gast für die Moduskennzeichnung nur den Wert `1` an `0xc300d030`.
4. `--mac-wifi`, `--wifi-serial` und `--network` schließen sich gegenseitig aus. Dateiimport und -export über den Starter bleiben auf Starts ohne Netzwerk begrenzt.

## Teststand

`python3 -B test_mac_wifi.py` spielt den ausgeschalteten Standard, die Optionsprüfung und Fehlerfälle mit simulierten Betriebssystemausgaben durch. Der Test läuft auch ohne Mac und ohne Netzverbindung.

Der ARM64-Gast hat unter macOS mit einer temporären verschlüsselten Testplatte über die beim Start geprüfte WLAN-Route `http://example.com/` angefordert. Der Monitor meldete `BROWSER HTTP status=0xc8 bytes=0x241` (HTTP 200, 577 Byte). Die gerenderte Textausgabe enthielt Begriffe der Beispielseite. Der anschließende Speichertest meldete wieder `0x7dfc` freie Seiten. Größe, Inhalt und Verfügbarkeit dieser [IANA-Beispielseite](https://www.iana.org/help/example-domains) können sich ändern. Der unverschlüsselte Abruf bestätigt keine Serveridentität.
