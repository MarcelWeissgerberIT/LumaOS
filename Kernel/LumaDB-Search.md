# Offline search for LumaDB and LumaFLY

Search in English or German from the agent console. A grocery list written in English is searchable with a German word that never appears in the entry. These commands illustrate two independent search scopes.

```text
db put grocery Buy bread and milk
db search Einkaufsliste
86% grocery = Buy bread and milk

fly remember drink coffee
fly recall Getraenk
78% drink = coffee
```

`db search` ranks the current committed entries visible to the database command. `fly recall` ranks only the assistant’s current facts. The caller filters candidates before passing their addresses to the search engine. The engine reads the key and value as data. It cannot run commands, write records, make a network request or train on personal information.

## What the score means

The kernel compares the query vector with each candidate by cosine similarity. Higher scores indicate closer vectors. The console reports whole percentages rounded down. These scores do not estimate the probability of a correct answer. At most three hits with a score of at least 22% are retained, subject to the console reply limit. Ties at that precision favor the higher record or fact slot number.

The encoder lowercases ASCII letters and splits on non-alphanumeric bytes. Use `ae`, `oe`, `ue` and `ss` for the console. It skips common function words, folds duplicates and includes up to 40 distinct terms from each query or combined key and value. The order of words and negation are not modeled. A word fingerprint activates a lexical coordinate of weight 8 so an unfamiliar name can match itself. FNV-1a fingerprints can collide, so an exact key lookup remains the right operation for addressing a record.

For each known word the model also supplies up to four topic weights. The kernel sums them in 80 dimensions and includes both topical and lexical coordinates in the dot product and norms. All weights are nonnegative. Comparing squared ratios gives the percentage using integer arithmetic alone. This small, fixed contextual vocabulary can miss paraphrases or conflate related concepts. It does not generate answers or understand arbitrary languages.

## Training and verification

[The training tool](llm/search_train.rs) reads 320 synthetic phrases grouped by 80 bilingual topics in [the search corpus](llm/search-corpus.md). It supplements overlapping terms from 443 existing examples in five categories of [the LumaFLY corpus](llm/fly-corpus.txt), capping repeated counts at four per topic. Each document contributes at most once to each term count. For each term, the trainer retains the four highest topic frequencies and approximates the square root of the conditional topic probability in sixteenths. The sorted table contains 1,194 fingerprints including 159 stop words. Each row has an eight-byte little-endian fingerprint and four pairs of one-byte topic IDs and weights.

The kernel includes the 19,104-byte frozen [model](llm/search-model.bin) directly. Normal builds require no training step. To compare it byte for byte with the offline trainer, run these commands from `Kernel` with a host Rust compiler and its standard library.

```sh
mkdir -p build
rustc --edition=2021 -Dwarnings llm/search_train.rs -o build/search_train
build/search_train
```

An optional output path such as `build/search_train build/new-model.bin` writes a new file without overwriting an existing one. The trainer has no third-party dependencies. The runtime uses the kernel’s own memory routines.

## Runtime and tests

The engine scans visible rows on CPU 0. Query, ranking and streaming scratch use one page. An additional page holds cache metadata. The current bank can cache 2,032 derived vectors at 1 KiB each, all within the 2 MiB reservation starting at `0xcec0_0000`. The cache is volatile and keyed by immutable sequence number. The database must invalidate it on a bank or volume change and before reusing sequence numbers. LumaFLY facts use a separate streaming slot that is cleared with the query after the response. A search creates no persistent index.

```sh
sh build.sh
python3 -B test_lumadb_search.py --bench 128
```

The [offline regression suite](test_lumadb_search.py) checks 24 German-to-English and English-to-German prompts against 12 target records, with no shared literal word between each prompt and its expected hit. These are curated checks of the trained topics. They cannot establish accuracy on unseen domains. The suite also checks the threshold, ties, updates, deletions, sequence reuse after compaction, reboot, isolation of assistant memory and an unchanged disk image across read-only queries.

The optional benchmark creates a second encrypted test volume, writes the requested number of keys and times a first query followed by 15 repeated queries. The timings include Python, QEMU, console processing and serial transport. Compare runs on the same host and emulator settings. Omit `--bench` to skip timing.
