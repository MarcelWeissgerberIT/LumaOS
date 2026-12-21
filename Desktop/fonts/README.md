# LumaOS Han

The bitmap data in `han.hex` and the embedded copy in [unifont.rs](../../Kernel/unifont.rs)
are a subset of [GNU Unifont 18.0.02](https://unifoundry.com/unifont/).
This subset is distributed under the [SIL Open Font License 1.1](OFL-1.1.txt),
including the original copyright notice. Half-width punctuation is centered.
Only non-Latin characters used in the guest catalogs and language names are
included. No font library or download is required to build or run LumaOS.

To add characters, obtain the [upstream hex archive](https://unifoundry.com/pub/unifont/unifont-18.0.02/font-builds/unifont-18.0.02.hex.gz).
From the repository root run `python3 -B Desktop/cjk.py --source /path/to/unifont-18.0.02.hex.gz`.
The script verifies the archive SHA-256 before extraction.
`python3 -B Desktop/cjk.py --check` verifies the committed subset offline.
