# LumaOS · Local app suggestions

Press **F5** to open Luma. Type a short request in English or German and press **F7** to see a suggested app. Press F7 again to open it. You can use either language regardless of the desktop language. The desktop language determines the displayed app name.

**Deutsch** · Öffne Luma mit **F5**. Gib eine kurze Frage auf Deutsch oder Englisch ein. **F7** zeigt eine passende App an. Mit einem zweiten Druck auf F7 öffnest du sie. Beide Sprachen funktionieren unabhängig von der Sprache des Desktops. Die Namen der Apps folgen der gewählten Systemsprache.

| English input | Deutsche Eingabe | Suggestion · Vorschlag | ID |
| --- | --- | --- | --- |
| Write a note | Schreib eine Notiz | Notes · Notizen | 1 |
| Show system information | Wie viel Speicher ist frei | System | 2 |
| Help | Was kann ich tun | Help · Hilfe | 3 |
| My files | Zeig mir meine Dateien | Files · Dateien | 4 |
| What is the weather tomorrow | Wie wird das Wetter morgen | No suggestion · Kein Vorschlag | 0 |

The classifier only chooses between these four apps and no suggestion. It cannot run commands or generate text. Press F9 to open Web. Press Enter to send a request to the [system agent](Agent.md), which can answer open questions with the [local language model](llm/README.md).

In the serial monitor, type `c` after `READY`, enter one line and press Enter. The monitor echoes the input and returns a suggestion. The graphical desktop keeps prompts and note contents off the serial console.

## Isolation

The [Rust interface](tasks/intent.rs) runs on CPU 0. It checks the kernel buffer's address range, length and character set. It copies only the length and input into the private data page of a new EL0 process. Input must contain 1 to 64 printable ASCII characters. Use `ae`, `oe`, `ue` and `ss` for German characters.

The kernel loads the weights into a 2 MiB block of the [model pool](model.rs), seals the block and gives the process read-only access. The [AArch64 program](intent.inc) uses integer arithmetic. It has no IPC endpoint and can run for up to 32 scheduler calls. The kernel accepts an ID from 0 to 4 only after a normal exit. Invalid input, resource exhaustion or a missing result return 0.

Each request temporarily uses 17 additional 4 KiB pages for process state, scheduling and translation tables. After each request the kernel removes the mapping, invalidates the TLB entries and clears the released pages and model block. The original prompt remains in the UI buffer. The EL1 window manager mediates requests from the Luma app, which runs in its own EL0 address space.

## Training and limits

The [deterministic trainer](intent_train.py) learns one shared table from 360 examples. Each of the five classes has 36 English and 36 German examples. The background class covers requests outside the four supported apps.

For each word of at least two letters, the trainer extracts lowercase trigrams with markers at both word boundaries. Each trigram counts once per training phrase. The trainer ignores trigrams seen in the background class or fewer than twice in the strongest class.

The strongest class receives the weight `floor(32 × (highest count − second highest count) / (total count + 2))`. The [embedded table](intent_weights.inc) contains 368 nonzero entries in 2,944 bytes. Inference counts every occurrence. A suggestion requires at least 32 points and at least twice the runner-up's score.

All 40 English and 40 German development examples currently produce their expected IDs. These examples are separate from the training counts but were used when refining the corpus. They provide regression checks. Accuracy on general text remains unmeasured.

## Reproduce the checks

Run these commands from `Kernel` with the [project toolchain](README.md).

```sh
python3 -B intent_train.py
sh build.sh
python3 -B verify.py --boot
python3 -B intent_check.py
```

The first command validates both languages and compares the trained table with the checked-in weights. To regenerate the table after editing the examples, run `python3 -B intent_train.py --write`. Normal builds read the embedded table directly. The guest uses no Python or external model library.

The boot test and monitor command `g` exercise the five German inputs in the table. A separate EL0 process attempts a write to the sealed block. The check verifies the fault type, address and free frame count. A successful serial boot reports the following line.

```text
INTENT PASS classes=4 el0=4 unknown=1 readonly=1 restored=0x7dfc
```

The [extended comparison](intent_check.py) embeds Python reference results in a temporary test build. In QEMU, the EL0 implementation matched all 454 results on each of Cortex-A53 and Cortex-A72. These include the 360 training examples, 80 development examples and 14 boundary cases covering invalid and ambiguous input.
