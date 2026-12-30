//! Emit a prompt-only index. Answers and the final (evaluation) form never enter the index.
include!("src/term.rs");
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

// ------------------------=
// FUNC: main
// DESC: Fit topic document frequencies on training paraphrases and compile a compact read-only lexicon.
// ------------------=
fn main() {
    println!("cargo:rerun-if-changed=data/guide.tsv");
    println!("cargo:rerun-if-changed=src/term.rs");
    let mut counts = BTreeMap::<String, usize>::new();
    let mut topics = Vec::new();
    for line in include_str!("data/guide.tsv").lines() {
        let mut fields = line.split('\t');
        let group = fields.next().unwrap();
        assert!(matches!(group, "os" | "chat"));
        let mut phrases = fields.next().unwrap().split('|').collect::<Vec<_>>();
        phrases.pop().unwrap();
        assert!(!phrases.is_empty());
        let mut seen = BTreeSet::new();
        let mut forms = Vec::new();
        for phrase in phrases {
            let terms = phrase
                .split_ascii_whitespace()
                .map(|s| normalize(s.as_bytes()).to_vec())
                .map(|s| String::from_utf8(s).unwrap().to_ascii_lowercase())
                .collect::<Vec<_>>();
            assert!(terms.len() <= 20);
            seen.extend(terms.iter().cloned());
            forms.push((phrase, terms));
        }
        for term in seen {
            *counts.entry(term).or_default() += 1;
        }
        topics.push(forms);
    }
    let mut generated = String::from("static WORDS:&[(&[u8],u32)]=&[\n");
    let ids: BTreeMap<_, _> = counts.keys().enumerate().map(|(i, v)| (v, i)).collect();
    for (term, n) in &counts {
        let w = ((topics.len() as f64 / *n as f64).ln() * 100.).round() as u32;
        let weight = match term.as_str() {
            "a" | "an" | "the" | "i" | "my" | "me" | "to" | "how" | "can" | "please" | "is"
            | "it" | "of" | "in" | "what" | "do" | "for" | "on" => 1500,
            _ => w * w + 1,
        };
        writeln!(generated, "(b{term:?},{weight}),").unwrap();
    }
    generated.push_str("];\nstatic TOPICS:&[(&[u8],&[&[u16]])]=&[\n");
    for forms in topics {
        write!(generated, "(b{:?},&[", forms[0].0).unwrap();
        for (_, terms) in forms {
            let parts = terms.iter().map(|t| ids[t]).collect::<BTreeSet<_>>();
            write!(generated, "&{:?},", parts.into_iter().collect::<Vec<_>>()).unwrap();
        }
        generated.push_str("]),\n");
    }
    generated.push_str("];\n");
    std::fs::write(
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("anchors.rs"),
        generated,
    )
    .unwrap();

    println!("cargo:rerun-if-changed=data/dialogue.tsv");
    let topics = std::fs::read_to_string("data/dialogue.tsv").unwrap();
    let names: Vec<_> = topics
        .lines()
        .map(|line| line.split_once('\t').unwrap().0)
        .collect();
    let root = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(root.join("subjects.txt"), names.join("\n")).unwrap();

    // Include input phrases only. Never compile the example responses into the router.
    for (file, columns) in [("world", 1), ("inquiry", 1), ("exchanges", 3)] {
        let path = format!("data/{file}.tsv");
        println!("cargo:rerun-if-changed={path}");
        let input = std::fs::read_to_string(path).unwrap();
        let records = input
            .lines()
            .map(|row| {
                row.split('\t')
                    .step_by(2)
                    .take(columns)
                    .map(|q| {
                        if file == "exchanges" {
                            q
                        } else {
                            q.split('|').next().unwrap()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\t")
            })
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(root.join(format!("{file}.txt")), records).unwrap();
    }
}
