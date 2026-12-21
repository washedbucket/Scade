//! The small keyword ranker shared by the graph and by the context index in the `scade` crate.
//!
//! `words(text)` lowercases the text, splits it on anything that is not a letter or digit, keeps words longer than two characters and drops a short list of common English words. `rank(documents, query)` takes documents that are already lists of words and scores each against the words of the query with BM25 (k1 = 1.2, b = 0.75, inverse document frequency with the usual smoothing). It returns `(score, index)` pairs, best first, leaving out documents that score zero.

use std::collections::{HashMap, HashSet};

pub fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 2)
        .map(|w| w.to_lowercase())
        .filter(|w| !STOP.contains(&w.as_str()))
        .collect()
}

const STOP: [&str; 40] = [
    "the", "and", "for", "are", "but", "not", "you", "your", "with", "this", "that", "have", "from", "they", "was",
    "were", "what", "when", "where", "which", "who", "how", "can", "will", "would", "should", "could", "about", "into",
    "than", "then", "there", "their", "them", "also", "just", "like", "use", "using", "been",
];

pub fn rank(documents: &[Vec<String>], query: &str) -> Vec<(f64, usize)> {
    let count = documents.len() as f64;
    let mut frequency: HashMap<&str, usize> = HashMap::new();
    for doc in documents {
        let unique: HashSet<&str> = doc.iter().map(String::as_str).collect();
        for word in unique {
            *frequency.entry(word).or_default() += 1;
        }
    }
    let average = documents.iter().map(Vec::len).sum::<usize>() as f64 / count.max(1.0);
    let terms: HashSet<String> = words(query).into_iter().collect();
    let mut scored: Vec<(f64, usize)> = documents
        .iter()
        .enumerate()
        .map(|(index, doc)| {
            let length = doc.len() as f64;
            let mut score = 0.0;
            for term in &terms {
                let tf = doc.iter().filter(|w| *w == term).count() as f64;
                if tf == 0.0 {
                    continue;
                }
                let df = *frequency.get(term.as_str()).unwrap_or(&0) as f64;
                let idf = ((count - df + 0.5) / (df + 0.5) + 1.0).ln();
                score += idf * tf * 2.2 / (tf + 1.2 * (0.25 + 0.75 * length / average.max(1.0)));
            }
            (score, index)
        })
        .filter(|(score, _)| *score > 0.0)
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored
}
