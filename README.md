<img src="Desktop/LumaOS.svg" alt="LumaOS" width="92" height="92">

# LumaOS 0.10.12

English · [Deutsch](README.de.md) · [Contributing](CONTRIBUTING.md) · [Translations](Kernel/locales/README.md)

LumaOS is an experimental ARM64 operating system with a freestanding Rust kernel. Use Luma on the desktop or in the terminal to create a project and search its files. [LumaFLY](Kernel/LumaFLY.md#english) uses a local language model to recognize preferences and routines. It can prepare a project handoff across Files, Notes and Zunder, then set a reminder if work remains.

**[Apple Silicon desktop preview](https://github.com/MarcelWeissgerberIT/LumaOS/releases/download/v0.10.12/LumaOS-0.10.12-Desktop-Mac.zip)** · The Mac app scales the guest to the full-screen window and runs a virtual machine using Python and QEMU on the host. Create a [local account](Kernel/Accounts.md#english) on first launch. Lock the desktop with **Ctrl+Shift+L**. [Setup](Desktop/FirstRun.png) · [Lock screen](Desktop/Lockscreen.png)

**New in 0.10.12** · In the [project board](Kernel/test_zunder_workspace.py), selecting **Erledigt** changes the active filter, three cards and the task count without another request. [Zunder](Kernel/Browser.md#english) recalculates styles when JavaScript changes a class. A wide window centers the board and a narrow window wraps the cards. The screenshot shows this local test page in the ARM64 guest.

![Completed tasks on a local project board in Zunder](Desktop/Zunder-0.10.12.png)

Open Zunder with **F9** and switch to full screen with **F11**. **Ctrl+S** requests external [stylesheets](Kernel/CSS.md#english), **F8** loads images and **F7** enables [JavaScript](Kernel/JavaScript.md#english) for this document. Try `classList.toggle()`, `className`, `:first-child` and `:nth-child()`. Complex web apps may still render or behave incorrectly.

Use the arrow keys to change a selection in a [form](Kernel/Forms.md). Review each POST before sending it. Zunder loaded the public Google and GitHub sign-in pages without entering or submitting credentials. Two isolated [OAuth providers](Kernel/OAuth.md#english) exercised consent, callback redirects to a dashboard, profile retrieval, sign-out and repeat sign-in. **Sign-in with real Google and GitHub accounts remains unverified.**

Open [Luma Code](Kernel/Code.md#english) with **Ctrl+E**. Create a project with `main.rs`, split the program into modules and run it using the [built-in Rust subset compiler](Kernel/Rust.md). Commit entire project trees and [transfer them to and from GitHub](Kernel/Code.md#github-transfer) with macOS Git while the VM is closed.

![Rust source in Luma Code](Desktop/LumaCode-Rust.png)

Already running the 0.10.2 through 0.10.11 Mac app? Use [System → Updates](Kernel/update/README.md#english) to install the signed guest kernel. Earlier releases need the full Mac app for the virtual network adapter and bundled trust anchors. Shut down the VM and back up the LumaOS folder in Application Support first.

![Update preferences on a 16:10 guest display](Desktop/Updates-0.10.png)

**[0.9.9 · M4 MacBook Air preview](https://github.com/MarcelWeissgerberIT/LumaOS/releases/tag/v0.9.9)** · The [reset test](Kernel/apple/RAM-System.md#english) reaches the [LumaOS welcome screen](Kernel/apple/PowerOn-QEMU.png) in QEMU with no macOS login in the guest. **Physical power-on is unverified.** This package has no installer. [Pending hardware tests](Kernel/apple/Hardwaretests-0.9.9.md#english)

Run `./LumaCheck --startup` on the Air to check for a separate candidate LumaOS volume group on the internal SSD. This read-only check cannot establish firmware authorization. Use `--keyboard` to check the device tree. On a second Mac, `--usb` can only identify the model. [LumaCheck guide](Kernel/apple/check/README.md)

Open [Luma Pulse](Kernel/LumaPulse.md) with **Ctrl+P** to see [CPU, guest RAM and local AI history](Desktop/LumaPulse.png). Press **G** for [Devices](Desktop/LumaPulse-Devices.png) or enter `pulse hardware` in the terminal to check memory usage, network traffic and drive activity. GPU and NPU usage remain unavailable until a driver supplies hardware counters. Select a desktop app under **History** or **Details** to [stop or restart it](Desktop/LumaPulse-Action.png). **Details** shows individual cores, model throughput and LumaFLY warnings. In the Luma terminal, try `pulse live` or `pulse history`. LumaFLY can [restart a frozen desktop app](Kernel/LumaPulse.md#automatic-recovery) with the previous window state. Hover over another workspace for a [preview](Desktop/WorkspacePreview.png) without document text.

Press **P** inside Pulse to see [private RAM and device traffic by process](Desktop/LumaPulse-Resources.png). **T** switches between rates and totals since launch. Try `pulse resources live` in the terminal. Under sustained load, LumaFLY reduces background database work per turn and skips some passive redraws. Check the current policy with `pulse optimize`.

Try [LumaDB 1.2](Kernel/LumaDB.md) with `db put Atlas.status Draft`, `db get Atlas.status` and `db stats` in Luma. The encrypted log grows to 2,097,152 records and compacts in the background. Reads and writes continue during copying and verification. Use `db maintenance` to check progress. It also stores LumaFLY memories and [private app state](Kernel/LumaDB-Apps.md). Use [local vector search](Kernel/LumaDB-Search.md) to find related entries. **System → My device** shows current usage. See [foreground latency during compaction](Kernel/LumaDB.md#foreground-latency) with two million records.

## Run it locally

**Upgrading? Shut down the VM and back up the entire `Kernel/data/LumaFS-0.6.img` first.** The first regular desktop or terminal launch automatically [upgrades 256 and 512 MiB disks](Kernel/LumaDB-Volumes.md), even if you only read data. Keep the original for older kernels. The new image contains a 4 KiB header, 512 MiB of LumaFS and two 1 GiB extensions for LumaDB. On filesystems that support sparse files, unused regions take little space.

The desktop runs on QEMU's four-core ARM64 `virt` board with 12 GiB of virtual RAM by default, up to 19 GiB with a large GGUF model. The guest uses no third-party libraries. The development host needs a POSIX shell, Clang, Python 3.9 or later, QEMU with `qemu-system-aarch64` and a graphical display backend, and Rust nightly with `rust-lld`. With those tools and rustup installed, run the following from the repository root.

```sh
rustup toolchain install nightly-2025-03-01 --profile minimal
cd Kernel
sh build.sh
python3 -B desktop.py
```

1. The graphical launcher selects your primary system language when supported. Use **F3 → Language** to choose **English** for these examples. English is the default for an unconfigured guest and the fallback for missing translations.
2. Create a local account with a name and a password of at least 15 characters, or unlock an existing LumaFS disk. **Keep the passphrase.** There is no reset procedure. Use disposable data while testing this experimental system.
3. Choose **New project**, type `Aurora` after the prompt and press Enter. Luma opens the folder with its new `Plan.md`.
4. Press **F5**, ask `What about questions?` and then type `read result 1`. Press **F4** to see your files or **Ctrl+Space** to search for an app.

### Write a Markdown note

In Files, create a file called `Ideas`. Open `Ideas.md`, type `# Launch` on one line and `- [ ] Test the preview` on the next. Choose **Preview** to see the heading and checkbox. Select **Edit** to change the source and **Ctrl+S** to save. The [Markdown preview](Desktop/Markdown.png) also shows lists, quotes and fenced code in editable notes up to 4,096 bytes. Larger files open in a paged reader.

Luma uses Markdown for notes, plans, checklists and drafts. For example, `take note Team - [ ] Review the draft` creates `Team.md` in the active project. Older text files keep their names and contents.

### Try LumaFLY

<img src="Desktop/LumaFLY-Icon.png" alt="LumaFLY" width="76" height="76">

Click the hummingbird beside Luma in the dock to open LumaFLY. Click the star to return to your chat.

Choose **Tasks → + Workflow**. Try **Set up project** with `Aurora`, add a line such as `- [ ] Test the preview` in Notes and save. Choose **Handoff** to create a note, a local web page and a project copy. [Schedule a workflow and check its results](Kernel/LumaFLY.md#work-across-apps).

In Luma, type `I start work at 08:30` and then `I check mail on weekdays`. LumaFLY can use your saved start time to schedule a Monday-to-Friday reminder. Type `fly why` to check how it chose the time. This example creates a reminder without accessing your inbox.

Press **Ctrl+T** to review [Tasks](Desktop/LumaFLY.png) and [Memory](Desktop/LumaFLY-Gedaechtnis.png). History and AI learning are on by default. `fly learn off` stops learning and pauses learned routines. The [LumaFLY guide](Kernel/LumaFLY.md#english) explains how to manage preferences and schedule local backups.

### Create an app with LumaScript

Open **LumaFLY → Tasks → LumaScript → Create with AI**. Describe your app in English or German, for example `I want to count up to 50 points in steps of 5`. Name it `Score` and click **Create**. Your progress is saved on the encrypted volume and restored when you reopen the app.

![Reading tracker and source after a guest reboot](Desktop/LumaScript-Restore.png)

At the Luma prompt, try `fly script make Walk Remind me to take a break every 25 minutes`. Review the preview before scheduling it. The [LumaScript guide](Kernel/LumaScript.md#english) explains the supported program types, optional GGUF models and daily resets. The built-in model works offline and can misunderstand requests.

### Extend an existing app

Try `fly script make Shop I want a shopping list`. Type an item and press **Enter**. In LumaScript, enter `Shop`, select **Extend app** and request `Add a counter`. Review the proposal and select **Create copy**. Both windows can stay open. The [guide](Kernel/LumaScript.md#open-a-window-and-extend-an-app) covers forms, lists and the four typed state slots.

![Project form and shopping list in separate ARM64 windows](Desktop/LumaScript-Windows.png)

**Back up an older volume before saving window data.** The first window save or confirmed extension enables extra encrypted metadata. Earlier kernels cannot open the upgraded image.

### Change the language

Press **F3**, open [Language](Desktop/LumaOS-0.9.5-Language.png) and click **English**, **Deutsch**, **[简体中文](Desktop/LumaOS-0.9.5-ZH.png)**, **Français**, **Italiano** or **Suomi**. The desktop switches immediately. Existing files, chat history and open documents retain their contents.

All [six packs](Kernel/locales/README.md) are embedded. The desktop keeps its German QWERTZ layout. Chinese uses simplified characters and English commands. LumaOS has no Chinese input method. The app search accepts English names in every language.

To use the terminal, close the desktop VM and run `python3 -B launch.py` from `Kernel`. At the `Luma >` prompt, enter `lang en`, `lang de`, `lang zh`, `lang fr`, `lang it` or `lang fi`. The launcher saves the choice beside the VM disk. For a single launch, use `--language fr` with any supported code or `--language auto` for host detection.

| English | Deutsch |
|---|---|
| `What is a kernel?` | `Was ist ein Kernel?` |
| `create a project Aurora` | `erstelle ein Projekt Aurora` |
| `use project Aurora` | `arbeite mit Aurora` |
| `show the project` | `zeige das Projekt` |
| `search for kernel` | `suche nach Kernel` |
| `read result 1` | `lies Treffer 1` |
| `help` · `exit` | `hilfe` · `ende` |

The [two built-in question-answering models](Kernel/llm/README.md) answer a small set of questions about computing. Free-form questions use the German model in German and the English model in all other languages. Both have a limited vocabulary. Luma handles commands with a separate planner. A queued task keeps the language it started with. To use a compatible local GGUF v3 file, add `--model /path/to/model.gguf` at startup. The chosen GGUF determines which languages it can generate.

## What runs today

- The [kernel](Kernel/README.md) schedules work on four virtual CPUs. The six built-in desktop apps run in separate unprivileged address spaces. The kernel mediates drawing, file access and agent actions.
- [LumaFS](Kernel/LumaFS.md) stores the local disk. The editor supports 4 KiB of text and offers paged previews for larger files. The [desktop guide](Desktop/README.md) covers workspaces, tiling and keyboard shortcuts.
- [Zunder](Kernel/Browser.md) runs its own Rust renderer, image decoders, gzip reader, JavaScript interpreter and [TLS 1.3 client](Kernel/HTTPS.md) inside LumaOS. Three tabs share one browser process and a memory-only cookie store. Each tab can display up to 1 MiB of decompressed HTML. Downloads are capped at 256 KiB per response, with up to four files each for stylesheets, scripts and images. The OAuth preview covers a server-side code flow with PKCE. WebAuthn supports Ed25519 with explicit confirmation and optional PIN-based user verification. Large single-page apps and arbitrary identity providers may still fail. Only selected RSA certificate chains work. Use disposable test accounts only.
- The [Linux ABI](Kernel/linux/README.md) supports selected static ARM64 programs. The [Codex CLI](Kernel/linux/Codex.md) is a separate, optional download. The built-in project shell can run offline against a previewed folder with `python3 -B codex.py shell --project /absolute/path --git`. Git access is read-only. Some host-side diagnostics, approval dialogs and technical guides are still in German.
- The [Apple Silicon boot target](Kernel/apple/README.md) has a separate firmware handoff test. Physical boot, native N1 Wi-Fi and the desktop on that target remain unverified.
- The [agent console lab](Labor/Konsole/README.md) is a standalone offline demo for the host browser or terminal.

## Verify a build

Run these checks in `Kernel`. The language tests use temporary disks and require no online account.

```sh
python3 -B verify.py --boot
sh apple/build.sh
python3 -B apple/test.py
python3 -B apple/test_air.py
python3 -B apple/test_mtp_tree.py
python3 -B apple/test_mtp.py
python3 -B test_locales.py
python3 -B test_languages.py
python3 -B test_packs.py
python3 -B test_agent_languages.py
python3 -B test_fly.py
python3 -B test_fly_learning.py
python3 -B test_fly_storage.py
python3 -B test_fly_desktop.py
python3 -B test_markdown.py
python3 -B test_markdown_desktop.py
python3 -B test_markdown_storage.py
python3 -B test_lumascript.py
python3 -B test_script_desktop.py
python3 -B test_script_ai.py
python3 -B test_script_ai_desktop.py
python3 -B test_script_state.py

python3 -B test_script_forms.py
python3 -B test_script_windows.py
python3 -B test_script_extend_desktop.py
python3 -B test_flow.py
python3 -B test_flow_desktop.py
python3 -B test_flow_ui.py
python3 -B desktop.py --check
```

See the [extended test list](README.de.md) and [contribution guide](CONTRIBUTING.md). The project's own code is licensed under [GPL-3.0-only](LICENSE). The [selected CA data](Kernel/net/Roots.md) come from Mozilla under MPL 2.0. The [desktop guide](Desktop/README.md) documents artwork provenance.
