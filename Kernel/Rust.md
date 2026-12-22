# Rust in Luma Code · 0.10.11

[English](#english) · [Deutsch](#deutsch) · [Examples / Beispiele](#examples--beispiele) · [Diagnostics / Diagnose](#diagnostics--diagnose)

## English

Luma Code runs small Rust programs locally. On an encrypted LumaFS volume, open **Luma Code** with **Ctrl+E**, choose **Project** and create a project. It starts with `main.rs`. Save your changes, select the file containing `fn main()` and choose **Run**. For a second file, use **Project → Add file**, save it, then reopen `main.rs` before running.

The guest compiles a subset of Rust into temporary bytecode. The compiler resolves functions and modules first, then type-checks the bodies and emits instructions. This allows calls to functions defined later in the file. The VM runs only after compilation succeeds. It has no operations for files, networking, system calls or arbitrary memory access. The compiler and interpreter themselves run in the kernel. This is an experimental interpreter boundary, without a separate process for the program.

### Supported programs

- One entry function `fn main()`, typed functions, recursion, a final expression or a final `return` per block. A root declaration like `mod math;` loads the exact sibling `math.rs`. Call its public functions through `math::name(...)`. An unrelated file is never compiled implicitly.
- `let`, shadowing, `let mut`, assignment and `+= -= *= /= %=`. A binding needs an initializer. Use ASCII identifiers and decimal integers, optionally with separators and type suffixes. The types are `bool`, `i8` through `i64`, `u8` through `u64` and 64-bit `isize` and `usize`.
- `+ - * / %`, parentheses, comparisons, boolean `!`, short-circuit `&&` and `||`, `if` / `else`, `while` and increasing integer ranges in `for`. Arithmetic is checked. An untyped integer defaults to `i32` when the immediate context does not determine the type. Specify a type or suffix when mixing literals and typed variables. There is no whole-program type inference.
- `print!` and `println!` accept a literal UTF-8 format string with `{}`, `{name}`, `{{`, `}}`, `\n`, `\"` and `\\`. Arguments are integers or booleans. Both `//` and nested `/* ... */` comments work.

The subset excludes Cargo, external crates, the Rust standard library, native ARM64 output, general macros, strings as values, floats, collections, structs, traits, generics, references and ownership checking. A successful run only confirms behavior in this subset. Syntax coloring also recognizes some unsupported Rust keywords.

## Deutsch

Auf einem verschlüsselten LumaFS-Laufwerk öffnest du **Luma Code** mit **Strg+E**. Wähle **Projekt** und erstelle ein Projekt. Es enthält bereits `main.rs`. Speichere deine Änderungen, wähle die Datei mit `fn main()` und klicke auf **Starten**. Eine zweite Datei legst du über **Projekt → Neue Datei** an. Speichere sie und öffne vor dem Start wieder `main.rs`.

Der eigene Compiler übersetzt einen Teil von Rust in temporären Bytecode. Zuerst erfasst er Funktionen und Module, danach prüft er die Typen und erzeugt die Befehle. So kannst du eine Funktion auch vor ihrer Definition aufrufen. Erst nach erfolgreicher Übersetzung führt die virtuelle Maschine das Programm aus. Sie bietet keine Befehle für Dateien, Netzwerk, Systemaufrufe oder beliebige Speicherzugriffe. Compiler und Interpreter laufen im Kernel. Die experimentelle Begrenzung erfolgt im Interpreter. Das Programm erhält keinen eigenen Prozess.

### Unterstützte Programme

- Eine Einstiegsfunktion `fn main()`, typisierte Funktionen, Rekursion sowie ein abschließender Ausdruck oder ein abschließendes `return` pro Block. Mit `mod math;` bindest du in der Startdatei genau die Datei `math.rs` desselben Projekts ein. Öffentliche Funktionen rufst du über `math::name(...)` auf. Andere Dateien bleiben unberücksichtigt.
- `let`, erneutes Binden eines Namens, `let mut`, Zuweisungen und `+= -= *= /= %=`. Jede Variable braucht einen Anfangswert. Bezeichner verwenden ASCII. Dezimalzahlen dürfen Unterstriche und Typzusätze enthalten. Verfügbar sind `bool`, `i8` bis `i64`, `u8` bis `u64` sowie `isize` und `usize` mit jeweils 64 Bit.
- `+ - * / %`, Klammern, Vergleiche, logisches `!`, `&&` und `||` mit Kurzschlussauswertung, `if` / `else`, `while` sowie aufsteigende ganzzahlige Bereiche in `for`. Die Laufzeit prüft Überläufe. Wenn der unmittelbare Kontext keinen Typ vorgibt, gilt `i32`. Gib bei gemischten Ausdrücken den Zahlentyp ausdrücklich an. Der Compiler leitet Typen nur lokal ab.
- `print!` und `println!` unterstützen direkt angegebene UTF-8-Formattexte mit `{}`, `{name}`, `{{`, `}}`, `\n`, `\"` und `\\`. Als Argumente sind Ganzzahlen und Wahrheitswerte möglich. Kommentare funktionieren mit `//` und verschachtelten `/* ... */`.

Nicht enthalten sind Cargo, externe Crates, die Rust-Standardbibliothek, native ARM64-Ausgabe, allgemeine Makros, Zeichenketten als Werte, Gleitkommazahlen, Sammlungen, Strukturen, Traits, Generics, Referenzen und die Prüfung von Besitzregeln. Ein erfolgreicher Lauf bestätigt nur das Verhalten in diesem Sprachumfang. Die Syntaxfarben erkennen auch einige weitere Rust-Schlüsselwörter.

## Examples / Beispiele

### One file / Eine Datei

`main.rs` → `sum = 15`

```rust
fn main() {
    let mut sum = 0;
    for n in 1..=5 {
        sum += n;
    }
    println!("sum = {sum}");
}
```

### Two files / Zwei Dateien

`math.rs`

```rust
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}
```

`main.rs` → `answer = 42`

```rust
mod math;

fn main() {
    let answer = math::add(19, 23);
    println!("answer = {answer}");
}
```

## Limits / Grenzen

| Resource | Ressource | Maximum |
|---|---|---|
| Project files, one directory | Projektdateien, eine Ordnerebene | 8 × 4096 B |
| File name including extension | Dateiname mit Endung | 15 ASCII |
| Functions per program | Funktionen pro Programm | 64 |
| Parameters per function or positional print arguments | Parameter je Funktion oder positionelle Druckargumente | 8 |
| Live local slots including parameters, two per range loop | Aktive lokale Plätze einschließlich Parametern, zwei pro Bereichsschleife | 60 |
| Parser nesting, blocks and expressions combined | Verschachtelung von Blöcken und Ausdrücken zusammen | 20 |
| Compiled instructions | Übersetzte Befehle | 5632 |
| Executed instructions per run | Ausgeführte Befehle pro Lauf | 50 000 |
| Active calls including main | Aktive Aufrufe einschließlich main | 32 |
| Operand stack entries | Werte auf dem Operandenstapel | 2048 |
| Output rows and UTF-8 bytes per row | Ausgabezeilen und UTF-8-Bytes pro Zeile | 10 × 63 B |
| Scratch space, cleared after each run | Arbeitsspeicher, nach jedem Lauf gelöscht | 128 KiB |

## Diagnostics / Diagnose

`math.rs:2 E09 division` identifies line 2 in `math.rs`. An error replaces partial output. Invalid input records produce `E13 source` without a file location.

`math.rs:2 E09 division` verweist auf Zeile 2 in `math.rs`. Ein Fehler ersetzt die bisherige Ausgabe. Ungültige Eingabedaten ergeben `E13 source` ohne Dateiposition.

| Code | English | Deutsch |
|---|---|---|
| E01 | Invalid or unsupported syntax | Ungültige oder nicht unterstützte Syntax |
| E02 | Missing or invalid main | Fehlende oder ungültige Startfunktion |
| E03 | Missing, duplicate or unsupported module | Fehlendes, doppeltes oder nicht unterstütztes Modul |
| E04 | Unknown, private or duplicate name | Unbekannter, privater oder doppelter Name |
| E05 | Type or mutability mismatch | Unpassender Typ oder fehlendes `mut` |
| E06 | Wrong argument count | Falsche Anzahl an Argumenten |
| E07 | Invalid print format | Fehler im Ausgabeformat |
| E08 | Integer overflow | Ganzzahlüberlauf |
| E09 | Division or remainder by zero | Division oder Restbildung durch null |
| E10 | Compiler limit | Grenze des Compilers erreicht |
| E11 | Execution or call limit | Laufzeit- oder Aufrufgrenze erreicht |
| E12 | Output limit | Ausgabegrenze erreicht |
| E13 | Invalid source record or selection | Ungültige Eingabedaten oder Dateiauswahl |

## Host tests / Tests auf dem Host

Run from `Kernel/` with a host Rust toolchain. The test adapter supplies memory operations for the same compiler and VM. The guest has no dependency on this adapter.

Starte im Ordner `Kernel/` mit einer Rust-Installation für den Host. Der Testadapter stellt Speicherzugriffe für denselben Compiler und dieselbe Laufzeit bereit. Das Gastsystem benötigt ihn nicht.

```sh
testdir=$(mktemp -d)
rustc --edition 2021 --test -Dwarnings test_rust_compiler.rs -o "$testdir/rust-tests"
"$testdir/rust-tests"
```
