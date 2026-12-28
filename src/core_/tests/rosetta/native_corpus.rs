// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The native corpus files a Rosetta runner runs: every file in
// resources/rosetta/native.index, minus this port's lines in
// resources/rosetta/native.exclude (NativeCorpusExclusionWorkOrder.md). Ports
// never list native/ themselves, so excluding or re-enabling a file is a change
// in decimal128-resources only.
//
// native.exclude lines: `<port>[:<runner>] <file> <reason>`, `#` comments. A
// line without a runner applies to every runner of the port. Errors (D-4): an
// exclusion of ours naming a file not in the index, an exclusion with no
// reason, an index entry with no file on disk. Mirrors the Swift reference
// (Tests/Decimal128Tests/rosetta/NativeCorpus.swift).

use std::path::{Path, PathBuf};

pub const PORT: &str = "rust";

#[derive(Debug, PartialEq)]
pub struct Exclusion {
    pub file: String,
    pub reason: String,
}

#[derive(Debug, Default)]
pub struct Selection {
    pub run: Vec<String>,
    pub excluded: Vec<Exclusion>,
}

/// Lines that are not blank or `#` comments, trimmed, with 1-based numbers.
fn content_lines(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    for (i, raw) in text.split('\n').enumerate() {
        let t = raw.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        out.push((i + 1, t));
    }
    out
}

/// The selection for `port`/`runner` from the two files' text. Pure: no disk
/// access.
pub fn select(index: &str, exclude: &str, port: &str, runner: &str) -> Result<Selection, String> {
    let mut files: Vec<String> = Vec::new();
    for (_, t) in content_lines(index) {
        files.push(t.to_string());
    }
    let mut sel = Selection::default();
    let mut excluded: Vec<String> = Vec::new();
    for (n, t) in content_lines(exclude) {
        let mut parts = t.splitn(2, [' ', '\t']);
        let scope = parts.next().unwrap_or("");
        let rest = parts.next().unwrap_or("").trim_start();
        let (line_port, line_runner) = match scope.split_once(':') {
            Some((p, r)) => (p, r),
            None => (scope, ""),
        };
        if (line_port != port) || (!line_runner.is_empty() && (line_runner != runner)) {
            continue; // another port's or another runner's line
        }
        let mut parts = rest.splitn(2, [' ', '\t']);
        let file = parts.next().unwrap_or("");
        let reason = parts.next().unwrap_or("").trim();
        if file.is_empty() || reason.is_empty() {
            return Err(format!("native.exclude:{n}: exclusion has no reason"));
        }
        if !files.iter().any(|f| f == file) {
            return Err(format!(
                "native.exclude:{n}: {file} is not in native.index (stale exclusion)"
            ));
        }
        if !excluded.iter().any(|f| f == file) {
            excluded.push(file.to_string());
            sel.excluded.push(Exclusion {
                file: file.to_string(),
                reason: reason.to_string(),
            });
        }
    }
    for f in files {
        if !excluded.contains(&f) {
            sel.run.push(f);
        }
    }
    Ok(sel)
}

/// The paths to run for one of this port's runners (`core` or `wrapper`), read
/// from `<rosetta>/native.index` and `native.exclude`; checks every indexed file
/// exists and prints each exclusion with its reason (D-6). Panics on any error,
/// like the corpus readers.
pub fn files(rosetta: &Path, runner: &str) -> Vec<PathBuf> {
    let read = |name: &str| {
        let p = rosetta.join(name);
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("cannot read {}: {e}", p.display()))
    };
    let sel = select(&read("native.index"), &read("native.exclude"), PORT, runner)
        .unwrap_or_else(|e| panic!("{e}"));
    let mut paths = Vec::new();
    for f in &sel.run {
        let p = rosetta.join("native").join(f);
        if !p.is_file() {
            panic!("native.index lists {f}, which is not in native/");
        }
        paths.push(p);
    }
    if paths.is_empty() {
        panic!("native.index selects no files for {PORT}:{runner}");
    }
    println!(
        "native {runner}: {} files, {} excluded",
        sel.run.len(),
        sel.excluded.len()
    );
    for e in &sel.excluded {
        println!("    excluded {}: {}", e.file, e.reason);
    }
    paths
}

/// The file name of a native corpus path (`transcendental_sweep.txt`), for messages and
/// the per-file counts.
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "# header comment\nadd.txt\npow.txt\n\npown.txt\n";

    fn run(exclude: &str, runner: &str) -> Vec<String> {
        select(INDEX, exclude, "rust", runner).unwrap().run
    }

    #[test]
    fn no_exclusions_runs_the_index_in_order() {
        let sel = select(INDEX, "# nothing excluded\n", "rust", "core").unwrap();
        assert_eq!(sel.run, ["add.txt", "pow.txt", "pown.txt"]);
        assert!(sel.excluded.is_empty());
    }

    #[test]
    fn port_wide_exclusion_applies_to_every_runner() {
        for runner in ["core", "wrapper"] {
            let sel = select(
                INDEX,
                "rust  pow.txt  still on D38; remove at the D48 switch\n",
                "rust",
                runner,
            )
            .unwrap();
            assert_eq!(sel.run, ["add.txt", "pown.txt"]);
            assert_eq!(
                sel.excluded,
                [Exclusion {
                    file: "pow.txt".into(),
                    reason: "still on D38; remove at the D48 switch".into()
                }]
            );
        }
    }

    #[test]
    fn runner_exclusion_applies_to_that_runner_only() {
        let ex = "rust:wrapper pown.txt not exposed on the wrapper\n";
        assert_eq!(run(ex, "wrapper"), ["add.txt", "pow.txt"]);
        assert_eq!(run(ex, "core"), ["add.txt", "pow.txt", "pown.txt"]);
    }

    #[test]
    fn other_ports_lines_are_ignored() {
        let ex = "kotlin pow.txt a Kotlin reason\nrustc pow.txt a longer name is another port\nc gone.txt another port's stale line is not ours to report\n";
        assert_eq!(run(ex, "core"), ["add.txt", "pow.txt", "pown.txt"]);
    }

    #[test]
    fn stale_exclusion_fails() {
        let e = select(
            INDEX,
            "# comment\nrust gone.txt removed long ago\n",
            "rust",
            "core",
        )
        .unwrap_err();
        assert_eq!(
            e,
            "native.exclude:2: gone.txt is not in native.index (stale exclusion)"
        );
    }

    #[test]
    fn exclusion_without_reason_fails() {
        let e = select(INDEX, "rust:core pow.txt\n", "rust", "core").unwrap_err();
        assert_eq!(e, "native.exclude:1: exclusion has no reason");
    }

    #[test]
    fn real_index_loads_and_every_file_exists() {
        let paths = files(&super::super::shared::rosetta_root(), "core");
        let names: Vec<String> = paths.iter().map(|p| file_name(p)).collect();
        assert!(names.iter().any(|n| n == "transcendental_pown.txt"));
    }
}
