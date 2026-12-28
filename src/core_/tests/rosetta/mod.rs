// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Rosetta conformance gate (RosettaHarnessAlignmentWorkOrder.md): the dectest,
// fptest, Intel and native corpora, through the core (dispatch) and the public
// API (wrapper). What runs is the shared data in resources/rosetta (shared.rs);
// every file's counts must equal expected.tsv (report.rs).

mod case;
mod dectest;
mod dispatch;
mod fptest;
mod intel;
mod native;
mod native_corpus;
mod report;
mod resource_load;
mod rosetta_coverage;
mod rosetta_native;
mod rosetta_parsers;
mod rosetta_runner;
mod run;
mod shared;
mod wrapper;
mod wrapper_rosetta;
