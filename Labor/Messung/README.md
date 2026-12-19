# LumaOS · Messung von Speicherzugriff und Threadverteilung

Wie viele aktive Threads braucht eine Aufgabe, um fast ihren höchsten Durchsatz zu erreichen? Der Test berechnet ein Matrix-Vektor-Produkt auf der CPU. Die Messungen entstanden unter macOS und liefern eine Vergleichsbasis für die geplante [Threadverteilung](../../Speicher-und-Threading.md). Ein Vergleich mit dem LumaOS-Kernel und die Messung eines vollständigen Sprachmodells stehen aus.

## Vorhandene Ergebnisse auswerten

Im Verzeichnis mit dieser Datei genügt Python 3 mit Standardbibliothek.

```sh
python3 auswertung.py
```

In `64/` und `16/` liegen zusammen 3.888 Einzelmessungen. Die Verzeichnisnamen geben die Zeilenzahl pro dynamisch zugeteiltem Block an. Der statische Vergleich teilt die Zeilen immer in feste Bereiche auf und nutzt diese Blockgröße nie.

Die Auswertung prüft die Durchsatzangabe gegen die Laufzeit. Für jede Kombination aus Messreihe, Matrixgröße und Verteilung berechnet sie die Medianzeit je Threadzahl. Sie wählt die kleinste Zahl, deren Durchsatz mindestens 95 % des besten Medians dieser Kombination erreicht. Bei fester Datenmenge gilt dafür `100 × kürzeste Medianzeit ≥ 95 × eigene Medianzeit`. Der Schwellenwert ist eine Entwurfsidee.

| Matrix | Verteilung | Erste Wahl, 64er-Reihe | Erneute Wahl, 16er-Reihe | Erste Wahl in der 16er-Reihe, Anteil am dortigen Bestwert |
|---|---|---:|---:|---:|
| 8 MiB | dynamisch | 4 | 3 | 100,00 % |
| 512 MiB | dynamisch | 13 | 9 | 92,38 % |
| 8 MiB | statisch | 4 | 6 | 88,18 % |
| 512 MiB | statisch | 15 | 13 | 97,40 % |

Die letzten Spalten der Skriptausgabe enthalten die Medianzeiten in Mikrosekunden für 1 bis 18 Threads in dieser Reihenfolge. Die erste Wahl wird in der zweiten Reihe erneut bewertet. Auch die unveränderte statische Verteilung schwankt. Die Daten erlauben keine eindeutige Zuordnung der Unterschiede zur Blockgröße.

## Was gemessen wurde

- Das Testgerät war ein Apple M5 Max mit 18 CPU-Kernen und 128 GiB Arbeitsspeicher unter macOS 27.2 im Akkubetrieb. Apple Clang 21 kompilierte den ARM-Code mit Vektorbefehlen für Skalarprodukte (`arm-dotprod`).
- `matrix.c` erzeugt synthetische, reproduzierbare Daten. Jede Zeile enthält 8.192 vorzeichenbehaftete 8-Bit-Werte. Die Summen sind 32 Bit breit. Jeder Durchlauf wird außerhalb des Zeitfensters gegen eine Referenzrechnung geprüft.
- Ein fester Pool stellt die Threads bereit. Je Aufruf werden 1 bis 18 Threads geweckt. Die Zeit umfasst das Aufwecken, die Berechnung und die Abschlussmeldung. Initialisierung, Threaderzeugung und Ergebnisprüfung liegen außerhalb. Vorab läuft jede Verteilung einmal mit allen Threads.
- Pro Runde werden alle 36 Kombinationen aus Verteilung und Threadzahl gemischt. Der Startwert `seed` steuert die Reihenfolge. Je Reihe liefen zuerst drei Prozesse mit je neun Runden für 512 MiB und dann ein Prozess mit 27 Runden für 8 MiB. Damit hat jede Kombination 27 Stichproben.
- `ns` enthält die Laufzeit in Nanosekunden. `matrix_GB_s` entspricht Matrixgröße in Byte geteilt durch Nanosekunden. Dieser Nutzdatendurchsatz erfasst auch Cache-Treffer. Er sagt nichts Direktes über die am Speichercontroller übertragenen Bytes aus.

## Auf einem anderen Gerät wiederholen

Erforderlich sind eine POSIX-Umgebung mit pthreads, ein C11-Compiler und ausreichend freier Arbeitsspeicher. Im folgenden Beispiel entstehen alle neuen Ergebnisse in einem separaten Verzeichnis. Für den Gerätevergleich `threads` an die verfügbaren logischen CPUs anpassen. Das Testprogramm akzeptiert 1 bis 64 Threads und 1 bis 2.048 MiB. Das sind Grenzen des Messprogramms.

```sh
set -eu
neu=$(mktemp -d)
printf 'Ergebnisse in %s\n' "$neu"
mkdir "$neu/64" "$neu/16"
cp auswertung.py "$neu/"
threads=18
for block in 64 16
do
    clang -std=c11 -O3 -mcpu=native -pthread -DTILE="$block" matrix.c -o "$neu/matrix-$block"
    if [ "$block" = 64 ]; then
        set -- 41 73 97
        klein=131
    else
        set -- 211 271 331
        klein=367
    fi
    for seed in "$@"
    do
        "$neu/matrix-$block" 512 "$threads" 9 "$seed" > "$neu/$block/512-$seed.csv"
    done
    "$neu/matrix-$block" 8 "$threads" 27 "$klein" > "$neu/$block/8-$klein.csv"
done
python3 "$neu/auswertung.py"
```

Die Befehle sind für `sh` geschrieben. Auf x86 empfiehlt sich `-march=native` anstelle von `-mcpu=native`. Für einen allgemeinen C-Pfad kann man die Architektur-Option weglassen und `-DGENERIC` angeben. Auf kleineren Geräten können beide Matrixgrößen reduziert werden. Beide Reihen müssen dieselben Größen und Threadzahlen enthalten.

Beim ersten Originaldurchgang war die Blockgröße 64 im Quelltext festgelegt. Danach wurde sie als Compileroption verfügbar gemacht. Die beigefügte Fassung verwendet standardmäßig weiterhin 64 und für die zweite Reihe `-DTILE=16`. Neue Läufe können trotz gleicher Reihenfolge andere Zeiten ergeben. Für Vergleiche Betriebssystem, Compiler, Energieprofil, Grundlast und Temperatur dokumentieren, die Reihenfolge der Varianten abwechseln und mehrere unabhängige Durchgänge auswerten.
