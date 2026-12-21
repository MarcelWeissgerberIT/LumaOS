# Contributing to LumaOS

English · [Deutsch](CONTRIBUTING.de.md)

Describe what the user sees, how to reproduce it and which test covers the change. Use English for new source identifiers and comments. Keep the kernel and guest programs free of external libraries. Document any additional development tools.

## Markdown documents

Use Markdown (`.md`) for new notes, plans, reports and documentation examples. LumaFLY reads open tasks written as `- [ ] Review the draft`. Preserve existing files and explicit formats on import, copy and rename. [Files and the agent share these naming rules](Kernel/markdown_name.rs).

## Messages and translations

Give each user-facing string a descriptive English key. Put its wording in the [language catalogs](Kernel/locales/README.md). For example, `say!(shell::SEARCH_FAILED.ptr())` uses [en/shell.json](Kernel/locales/en/shell.json) or [de/shell.json](Kernel/locales/de/shell.json). Include the wording for all six languages when submitting a new key. Check the affected window or terminal, including the smallest available window size.

## Testing

From `Kernel`, run `sh build.sh` and `python3 -B verify.py --boot`. Choose the additional checks that exercise the change.

| Area | Checks |
|---|---|
| Languages | `python3 -B test_locales.py`, `python3 -B test_languages.py`, `python3 -B test_packs.py` and `python3 -B test_agent_languages.py` |
| Desktop | `python3 -B desktop.py --check` |
| Markdown | `python3 -B test_markdown.py`, `python3 -B test_markdown_desktop.py` and `python3 -B test_markdown_storage.py` |
| LumaFS | `python3 -B test_volume.py` and `python3 -B test_persistence.py` |
| App suggestions | `python3 -B intent_check.py` |
| Shell | `python3 -B test_shell.py` and `python3 -B test_tree_shell.py` |

For new permissions, test refusal, revocation and reuse of the process slot. Use synthetic data and sanitized logs. Keep private model weights, credentials, personal projects and local disk images out of the repository.

## License and distribution

The project's own kernel, system programs, lab and test tools are released under [GNU GPL version 3](LICENSE) (`GPL-3.0-only`). Submit contributions to those components under the same license. The license describes the warranty disclaimer.

The project plans to use [GNU AGPL version 3](https://www.gnu.org/licenses/agpl-3.0.html) (`AGPL-3.0-only`) for future standalone LumaOS network services. Publish the applicable license, corresponding source and build instructions with each service. For modified services, provide the source offer for remote users described in section 13. The existing network clients are part of the GPL kernel.

The planned official app catalog will accept only open-source applications. Each version must identify its open-source license, corresponding complete source, reproducible build instructions and the revision matching the distributed package. This is a catalog admission policy. Running an independently developed program on LumaOS does not automatically license it under the kernel's GPL.
