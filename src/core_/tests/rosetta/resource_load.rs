// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use super::shared;

#[test]
fn load_dq_add() {
    let path = shared::rosetta_root().join("dectest").join("dqAdd.decTest");
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("dqAdd.decTest not found: {e}"));
    assert!(!text.is_empty());
    assert!(text.contains("dqadd"));
}
