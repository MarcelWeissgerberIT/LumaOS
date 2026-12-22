# WLAN über ESP32 mit ESP-AT

LumaOS 0.9 kann einen ESP32 mit passender ESP-AT-Firmware über einen zweiten PL011 ansprechen. Der Rust-Kernel konfiguriert die UART, meldet sich am WLAN an, verarbeitet Verbindungsereignisse und sendet einzelne HTTP-Anfragen. Die Modulfirmware übernimmt Funk, WLAN-Authentifizierung, DHCP, DNS und TCP. Das Ziel ist ein externes Modul. Die interne WLAN-Hardware des Mac wird dabei nicht verwendet.

**Teststand** Geprüft wurde der Gast in QEMU mit einem simulierten Modul am seriellen Anschluss. Ein Test mit physischem ESP32 und Funknetz steht aus. Die Firmware ist nicht im Repository enthalten.

## Start mit Modul

Vorausgesetzt wird ein betriebsbereites und vertrauenswürdiges ESP32-Modul mit einer ESP-AT-Version, die die unten genannten Befehle unterstützt. Den **AT-Anschluss** des Moduls mit einem passenden seriellen Adapter verbinden. Der Debug-Anschluss liefert andere Daten. Die UART muss auf 115200 Baud, acht Datenbits, keine Parität und ein Stoppbit ohne Flusssteuerung eingestellt sein. Der Beispielpfad ist durch den eigenen Gerätepfad zu ersetzen.

```sh
cd Kernel
./Start.command --monitor --wifi-serial /dev/cu.usbserial-ESP32
```

Der Starter fragt Netzname und Kennwort im Terminal verdeckt ab. Zulässig sind 1 bis 32 druckbare ASCII-Zeichen für den Namen, 8 bis 63 für das Kennwort, jeweils ohne Komma, Doppelanführungszeichen und Rückstrich. Der Treiber setzt die Authentifizierungsschwelle auf WPA2-PSK und deaktiviert die automatische Wiederverbindung. Bei Erfolg öffnet `f` im Monitor die Adresseingabe. `0` trennt das WLAN. Im Desktop trennt F12 die Verbindung. Für den Desktop dieselbe Option mit `./Desktop.command` verwenden. `--network` und `--wifi-serial` schließen sich aus.

Ohne Startoption bleibt die UART für WLAN unberührt. Die Zugangsdaten wandern durch eine lokale Pipe und UART0 zum Kernel und im Klartext über UART1 zum Modul. Der Starter schreibt sie weder in die Argumentliste noch ins Gastprotokoll. Der Treiber schaltet Befehlsecho und Speichern von Einstellungen vor der Anmeldung ab und überschreibt danach seinen Eingabepuffer. Host, Adapter und Firmware müssen vertrauenswürdig sein. Frühere Einstellungen im Modul werden nicht gelöscht. Ein extern weiterbetriebenes Modul kann nach Ende der VM aktiv bleiben. Vor dem Beenden die Verbindung trennen oder das Modul abschalten.

**HTTP ist unverschlüsselt.** Der Browser kann einzelne kleine Dokumente per `http://` laden. Keine vertraulichen Adressen oder Daten eingeben. Der Gast unterstützt hier GET, ASCII-Hostnamen und IPv4-Adressen mit optionalem Port, bis zu 512 Byte für die Adresse und 65.536 Byte für die gesamte HTTP-Antwort einschließlich Kopf. Der Desktop bleibt während des Wartens bedienbar. Ein Abbruch bei unvollständiger serieller Antwort kann das Modul bis zum nächsten Start abmelden. Die Textkonsole wartet auf den Abschluss. HTTPS, Weiterleitungen, Cookies, komprimierte und per Chunked Encoding übertragene Antworten werden nicht automatisch verarbeitet.

## Gast und Test

Die [QEMU-Plattform virt](https://www.qemu.org/docs/master/system/arm/virt.html) stellt mit zwei seriellen Backends und deaktiviertem TrustZone einen zweiten PL011 bereit. LumaOS verwendet dessen [Boardadresse](https://github.com/qemu/qemu/blob/master/hw/arm/virt.c) `0x09040000`. Der Starter setzt bei expliziter Auswahl die Markierung `0x57494649` an `0xca000000`. Nach `WIFI READY` übergibt er zwei Längenbytes und anschließend Netzname und Kennwort an den Gast.

- Die [ESP-AT-Grundbefehle](https://docs.espressif.com/projects/esp-at/en/latest/esp32/AT_Command_Set/Basic_AT_Commands.html) steuern das Echo und die Speicherung mit `ATE0` und `AT+SYSSTORE=0`.
- Die [Stationsbefehle](https://docs.espressif.com/projects/esp-at/en/latest/esp32/AT_Command_Set/Wi-Fi_AT_Commands.html) wechseln mit `AT+CWMODE=1,0` in den Stationsmodus. `AT+CWJAP` fordert die Verbindung an. Erst nach `WIFI GOT IP` und `OK` gilt der Gast als verbunden. `AT+CWQAP` trennt.
- Die [TCP-Befehle](https://docs.espressif.com/projects/esp-at/en/latest/esp32/AT_Command_Set/TCP-IP_AT_Commands.html) nutzen eine Einzelverbindung und aktiven Empfang mit `AT+CIPRECVTYPE=0`. Der Treiber prüft die Längen der `+IPD`-Rahmen und verarbeitet die HTTP-Antwort erst nach `CLOSED`. Ein beschädigter Rahmen beendet die Freigabe für weitere Anfragen.
- Die streng begrenzte HTTP-Auswertung prüft eine vorhandene [Content-Length](https://www.rfc-editor.org/rfc/rfc9112.html#section-6.3) gegen die tatsächliche Größe. Der Browser erhält nur den Antwortkörper.

Der Offline-Test benötigt die Build-Werkzeuge, Python 3 auf einem POSIX-System und QEMU mit zweitem PL011. Aus dem Verzeichnis `Kernel` starten.

```sh
sh build.sh
python3 -B test_wlan.py
```

Der Test koppelt QEMUs serielles Backend an ein lokales Pseudoterminal und simuliert das Modul mit synthetischen Testdaten. Er verwendet `-nic none` und öffnet keine Netzwerkverbindung. Er prüft auf Cortex-A53 und Cortex-A72 Anmeldung, GET mit aufgeteilten Nachrichten, Antworttext im Browser, Fehlerstatus und Abmeldung. Weitere Fälle decken Anmeldefehler, Linkverlust, beschädigte Rahmen und den Start ohne WLAN ab.
