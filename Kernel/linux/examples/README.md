# Zwei eigenständige Linux-Programme für AArch64

[summe](summe/main.rs) addiert vorzeichenlose Dezimalzahlen. [echo](echo.S) gibt jedes Argument in einer eigenen Zeile aus. Beide Programme sind statisch gelinkte ELF64-Dateien für AArch64 mit 4-KiB-Seiten. Dieselben Dateien lassen sich auf einem passenden Linux und im Linux-Programmstarter von LumaOS verwenden.

## Bauen

Im Verzeichnis `Kernel` mit der Rust-Nightly-Version des Kernels, Python 3, Clang und dem mit Rust gelieferten Linker ausführen.

```sh
sh linux/examples/build.sh
```

[build.sh](build.sh) schreibt `build/linux/summe` und `build/linux/echo`. Bei Bedarf wählen `RUSTC`, `CLANG` und `LLD` die Werkzeuge aus. Die [Fehlermeldungen](../../locales/de/summe.json) werden beim Bauen eingebettet. Das Rust-Programm verwendet die Sprachdefinitionen aus [lang.rs](../../lang.rs) beim Kompilieren. Beide Programme laufen ohne libc, Rust-Laufzeit, dynamischen Linker oder LumaOS-Bibliotheken.

## Auf ARM64-Linux ausprobieren

```sh
./build/linux/summe 17 25
./build/linux/echo Alpha Beta
```

Die erste Zeile liefert `42`. Die zweite liefert `Alpha` und `Beta` auf getrennten Zeilen. Der Pfad `./build/linux/echo` wählt ausdrücklich das gebaute Programm aus. Es behandelt auch `-n` als normales Argument und schreibt für ein leeres Argument eine Leerzeile.

| Exitcode | Bedeutung |
|---|---|
| 0 | Erfolg. Ohne Argumente erzeugt `echo` keine Ausgabe. |
| 1 | `echo` hat ein unerwartetes Byte im Bereich `.bss` gefunden. |
| 2 | `summe` braucht mindestens ein Argument. Jedes muss ausschließlich aus einer oder mehreren ASCII-Ziffern bestehen. |
| 3 | Ein Summand oder das Ergebnis überschreitet 18.446.744.073.709.551.615. |
| 4 | Der Systemaufruf zum Schreiben hat einen Fehler oder keinen Fortschritt gemeldet. |

`summe` meldet Eingabe- und Überlauffehler auf der Standardfehlerausgabe. Das Ergebnis erscheint erst nach der vollständigen Berechnung. Führende Nullen sind erlaubt.

## Referenztest

```sh
sh linux/examples/test_linux.sh
```

[Der Test](test_linux.sh) läuft in einer AArch64-Linux-Shell. Er prüft für 15 Aufrufe die Ausgaben auf beiden Kanälen bytegenau und den Exitcode. Hinzu kommen zwei Aufrufe mit geschlossenem Ausgabekanal. Liegen beide Programme in einem anderen Verzeichnis, kann dessen Pfad als erstes Argument des Skripts angegeben werden.

## Schnittstelle

Beim Einstieg über `_start` liegen die Argumentzahl und die Zeiger auf die nullterminierten Argumente auf dem Startstack. Beide Programme überspringen den Programmnamen. [write.S](write.S) nutzt `write` mit der Nummer 64 für die Kanäle 1 und 2, setzt Teilausgaben fort und wiederholt bei `EINTR`. Der Prozess endet mit `exit` über die Nummer 93. Die Programme lesen keine Standardeingabe und benötigen weder Gleitkomma- noch SIMD-Instruktionen.

Der Linker trennt schreibgeschützte Daten, ausführbaren Code und beschreibbaren Speicher auf eigene Seiten. Das Programm `echo` prüft alle 4.097 Bytes seines uninitialisierten Segments auf null und nutzt anschließend das letzte Byte auf der zweiten Seite als beschreibbaren Puffer für den Zeilenumbruch.
