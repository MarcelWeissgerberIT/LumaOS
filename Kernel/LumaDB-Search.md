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

`db search` ranks the current committed entries visible to the database command. `fly recall` ranks only the assistant’s current facts. The public index accepts only visible public records. LumaFLY uses a separate streaming scorer for its current facts. The engine reads the key and value as data. It cannot run commands, write records, make a network request or train on personal information.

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

## LumaDB 1.2 index

The [inverted index](vault/lumadb/postings.rs) holds lists of record numbers for each nonzero topic and each lexical bucket. A topic entry contains its weight. A lexical entry keeps the complete 64-bit fingerprint so distinct fingerprints in the same bucket remain distinct. All coordinates are nonnegative. Every record with a positive dot product must share at least one of these coordinates with the query.

CPU 0 builds the index during replay. Each committed batch adds its newly visible rows before returning to the caller. The first query can use the lists immediately. Updated and deleted entries can still have old postings. A visibility check excludes them from ranking. Searching makes no persistent changes.

On expanded volumes each log bank has its own postings, score accumulators, visibility bitmap and query cache. During [background compaction](LumaDB.md) foreground queries use the current bank, including newly committed writes. CPU 0 indexes verified batches in the work bank and catches up on any further writes before publishing it. The bank change selects its prepared index. The retired index is erased incrementally before reuse. A cancelled copy also goes through this cleanup.

The encoder builds a shared directory of offsets into the immutable model, keyed by the first 12 bits of each fingerprint. It searches only the corresponding range and checks all 64 bits for a match. The directory contains no query or database entries.

For a single word with no topic weights, every lexical hit contributes exactly 64 to the dot product. The search engine scores it directly from the stored norm, newest first. It can stop when all three scores reach the maximum possible value for the list. Older ties cannot displace them.

For general queries the search engine visits only the active coordinates and accumulates dot products for rows on the matching lists. Only touched accumulators need to be scored and reset. For long lists the engine first scores a few recent records directly. It then tests whether any unseen row could enter the top three.

* Only lists with unexamined entries can contribute to an unseen row. Sum each remaining coordinate’s maximum contribution to bound its dot product from above.
* Use the smallest squared norm across those lists to bound cosine similarity from above. Obsolete postings and hash collisions can loosen this bound.
* If every remaining sequence number is older than the third hit, a tie cannot change the result. Otherwise keep searching on a possible tie. Until there are three hits the 22% cutoff applies.

When the bound is inconclusive, the engine discards the provisional ranking and scores the full set of matches. A broad query can still touch every indexed row. The same score, threshold and tie rules apply as in 1.0.

A volatile cache retains up to eight recent public query encodings and their complete top-three results. Each hit requires matching the count and every ordered 64-bit fingerprint. This sequence determines all topic weights in the frozen model. The cache holds IDs, scores and fingerprints, never raw text. Fingerprints are not secret or anonymized. Any committed batch clears the cache, as does index invalidation. Private LumaFLY searches bypass it.

### Space and fallback

* The existing 2 MiB reservation starting at `0xcec00000` holds a 4 KiB scratch page and the model directory. Unexpanded volumes also use this space for a small index with 8,192 lexical buckets and 80 topic heads.
* Each expanded bank has a dedicated 896 MiB region at offset `0x48000000` in its 2 GiB kernel window. This allows 1,048,576 lexical buckets, 80 topic heads and one accumulator per possible record, including the 2,032 temporary slots for writes during compaction. The kernel touches pages as needed.
* A row uses one eight-byte accumulator, sixteen bytes per distinct lexical fingerprint and eight bytes per active topic. If a whole row cannot fit, that bank stops adding postings. Subsequent queries rank the unindexed suffix with the same exact streaming scorer. A fresh bank or a reboot can rebuild the lists. All matching rows still compete for the same three positions. LumaFLY always uses the streaming scorer and clears its temporary vectors after the reply.

### Guest checks

From `Kernel`, use one build for the exhaustive reference and one for the ordinary index.

```sh
LUMADB_LINEAR=1 sh build.sh
cp build/kernel.elf build/linear.elf
sh build.sh
python3 -B test_lumadb_search.py --bench 128 --reference build/linear.elf
python3 -B test_fly_recall.py
```

The [offline regression suite](test_lumadb_search.py) checks 24 German-to-English and English-to-German prompts against 12 target records, with no shared literal word between each prompt and its expected hit. These are curated checks of the trained topics. They cannot establish accuracy on unseen domains. The suite also checks the threshold, lexical bucket collisions, ties in long lists, an older row beating the recent prefix, cache invalidation on updates and deletions, sequence reuse after compaction, reboot, isolation of assistant memory and an unchanged disk image across read-only queries.

The optional benchmark creates a second encrypted test volume with 1–2,032 keys. Both kernels search the same image. The test compares complete results, including percentages and tie order, for selective and broad queries. Timings are console round trips in milliseconds including Python, QEMU and serial transport. Each first sample begins with an uncached query after replay. Repeats can use the result cache. These times exclude mount and index construction. The reference build uses exhaustive, uncached scoring. It is also possible to supply a 1.0 kernel on these small volumes to compare with the original cached scan. Omit both optional arguments for the regression suite alone.

For larger measurements, the [scale test](test_db_scale.py) creates an [expanded volume](LumaDB-Volumes.md) using the optional fixture kernel. The fixture guest measures 100,000 key lookups and 4,096 distinct selective vector queries per round. Each vector query uses a numeric term and checks its best result. The timed loop excludes key generation, serial I/O and formatting. The guest measurements describe this synthetic workload with the index already available.

The ordinary kernel then searches the same volume as the exhaustive reference. The numeric query is selective. The query containing the common `row` term exercises a long posting list. This test also streams a full compaction into the second bank, so allow room for both banks.

```sh
LUMADB_BENCH=1 sh build.sh
cp build/kernel.elf build/writer.elf
LUMADB_LINEAR=1 sh build.sh
cp build/kernel.elf build/linear.elf
sh build.sh
python3 -Bu test_db_scale.py --writer build/writer.elf --reference build/linear.elf
```
