//! Optional offline tool. Run from Kernel with a host Rust compiler.
//! The kernel needs only the committed read-only search-model.bin.
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::Write;

const TOPICS: usize = 80;
const MODEL: &str = "llm/search-model.bin";

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

fn words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

fn rows(source: &str) -> impl Iterator<Item = (&str, Vec<&str>)> {
    source
        .lines()
        .map(str::trim)
        .filter(|s| s.contains('|') && !s.starts_with('#'))
        .map(|line| {
            let mut pieces = line.split('|').map(str::trim);
            (pieces.next().unwrap(), pieces.collect())
        })
}

fn main() {
    let labels = include_str!("search-corpus.md");
    let mut contexts = BTreeMap::new();
    let mut stop = BTreeSet::new();
    let mut counts = BTreeMap::<String, [u32; TOPICS]>::new();
    let mut examples = 0;
    for (topic, docs) in rows(labels) {
        if topic == "stop" {
            for doc in docs {
                stop.extend(words(doc));
            }
            continue;
        }
        let index = contexts.len();
        assert!(contexts.insert(topic, index).is_none());
        for doc in docs {
            for token in words(doc) {
                counts.entry(token).or_insert([0; TOPICS])[index] += 1;
            }
            examples += 1;
        }
    }
    assert_eq!(contexts.len(), TOPICS);
    // Supplement established contexts with existing annotated preference
    // and backup examples. Cap repeated phrasings so topics remain balanced.
    let mut extra = 0;
    for (topic, docs) in rows(include_str!("fly-corpus.txt")) {
        if !matches!(topic, "drink" | "editor" | "language" | "start" | "backup") {
            continue;
        }
        let idx = contexts[topic];
        for doc in docs {
            for token in words(doc) {
                if let Some(bins) = counts.get_mut(&token) {
                    bins[idx] = (bins[idx] + 1).min(4);
                }
            }
            extra += 1;
        }
    }
    let mut table = BTreeMap::new();
    for token in &stop {
        counts.insert(token.clone(), [0; TOPICS]);
    }
    for (token, bins) in counts {
        // Quantize sqrt(P(context|word)) to sixteenths. A row is the
        // fingerprint and up to four (index + 1, weight) byte pairs.
        let sum: u32 = bins.iter().sum();
        let mut cols = [0u8; 8];
        if sum != 0 {
            let mut active: Vec<_> = bins.iter().enumerate().filter(|(_, n)| **n != 0).collect();
            active.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
            for (k, (topic, &freq)) in active.into_iter().take(4).enumerate() {
                let w = (1..=16u32)
                    .min_by_key(|n| (n * n * sum).abs_diff(freq * 256))
                    .unwrap();
                cols[k * 2] = (topic + 1) as u8;
                cols[k * 2 + 1] = w as u8;
            }
        }
        assert!(
            table.insert(hash(&token), cols).is_none(),
            "token hash collision"
        );
    }
    let mut data = Vec::new();
    for (token, cols) in table {
        data.extend(token.to_le_bytes());
        data.extend(cols);
    }
    if let Some(path) = env::args_os().nth(1) {
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .expect("choose a new output file");
        output.write_all(&data).unwrap();
    } else {
        assert!(fs::read(MODEL).unwrap() == data, "rebuild the search model");
    }
    println!(
        "LumaDB vector model | {} contexts, {} synthetic phrases + {} LumaFLY examples, \
         {} tokens ({} ignored), {} bytes",
        contexts.len(),
        examples,
        extra,
        data.len() / 16,
        stop.len(),
        data.len()
    );
}
