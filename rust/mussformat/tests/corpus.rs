//! The conformance corpus of the repository (`../../corpus`): every case a reader must pass.

use std::fs;
use std::path::{Path, PathBuf};

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus")
}

fn names(dir: &Path, suffix: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(suffix).map(str::to_owned))
        .filter(|n| !n.contains('.'))
        .collect();
    names.sort();
    names
}

#[test]
fn the_corpus_is_there() {
    let root = corpus();
    assert!(names(&root.join("valid"), ".muss").len() > 20);
    assert!(fs::read_dir(root.join("invalid")).unwrap().count() > 100);
    assert!(!names(&root.join("algebra"), ".span.json").is_empty());
}
