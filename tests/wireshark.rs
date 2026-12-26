/*
   OxiRush
   Copyright 2025-2026 Valentin D'Emmanuele

   Licensed under the Apache License, Version 2.0 (the "License");
   you may not use this file except in compliance with the License.
   You may obtain a copy of the License at

   http://www.apache.org/licenses/LICENSE-2.0

   Unless required by applicable law or agreed to in writing, software
   distributed under the License is distributed on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
   See the License for the specific language governing permissions and
   limitations under the License.
*/

//! Compares the fields of the S1AP corpus with TShark 4.6.4.
//!
//! Run `cargo test --features inspect --test wireshark -- --ignored --nocapture`.
//! Set `S1AP_WIRESHARK_CORPUS` to compare another TSV file and
//! `S1AP_WIRESHARK_OUTPUT` to keep the report in a directory of your choice.

#![cfg(feature = "inspect")]

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use oxirush_s1ap::inspect;
use oxirush_s1ap::s1ap::S1APPDU;
use oxirush_utils::tree::Value as Tree;
use serde_json::{Value, json};

/// The containers of a handover in the tree, decoded where the message says which
/// type their octets carry: TS 36.413 gives them by reference (§9.2.1.56, §9.2.1.57),
/// and they are the eNB's own when the HandoverType of the message is a handover
/// within E-UTRAN or to it from another system. This is the choice that Wireshark
/// makes from the same IE; for another HandoverType, or none, the octets stay.
fn containers(tree: &mut Tree) {
    let ies = tree
        .get("ies")
        .and_then(Tree::as_array)
        .cloned()
        .unwrap_or_default();
    let to_enb = ies.iter().any(|ie| {
        matches!(
            ie.get("HandoverType").and_then(Tree::as_str),
            Some("intralte" | "utrantolte" | "gerantolte" | "fivegs-to-eps")
        )
    });
    if !to_enb {
        return;
    }
    for (index, ie) in ies.iter().enumerate() {
        for (container, carried) in [
            (
                "Source-ToTarget-TransparentContainer",
                "SourceeNB-ToTargeteNB-TransparentContainer",
            ),
            (
                "Target-ToSource-TransparentContainer",
                "TargeteNB-ToSourceeNB-TransparentContainer",
            ),
        ] {
            if !ie.get(container).is_some_and(Tree::is_string) {
                continue;
            }
            let mut opened = tree.clone();
            if inspect::open(&mut opened, &format!("/s1ap/{index}/{carried}")).is_err() {
                continue;
            }
            // Octets that do not decode as the type keep their place in the tree
            let value = &opened["ies"][index][container][carried];
            if value.get("octets").is_none() {
                *tree = opened;
            }
        }
    }
}

/// Writes one JSON line per PDU. A failed decode is also a result for the comparison.
fn reading(octets: &[u8], pdu: Result<S1APPDU<'_>, oxirush_s1ap::Error>) -> String {
    let head = json!({"octets": hex::encode(octets)}).to_string();
    let head = head.trim_end_matches('}');
    match pdu {
        Ok(pdu) => {
            let check: Value = match pdu.check() {
                Ok(deviations) => deviations.iter().map(ToString::to_string).collect(),
                Err(error) => json!([format!("error: {error}")]),
            };
            let mut tree = pdu.to_tree();
            containers(&mut tree);
            format!("{head},\"check\":{check},\"tree\":{tree}}}")
        }
        Err(error) => format!("{head},\"error\":{}}}", json!(error.to_string())),
    }
}

#[test]
#[ignore = "requires TShark 4.6.4, Python 3 and the sibling oxirush-aper checkout"]
fn wireshark_reads_the_pdus_as_the_crate_does() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wireshark");
    let compare = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../oxirush-aper/protocols/tests/wireshark/compare.py");
    assert!(
        compare.is_file(),
        "missing comparison script {}",
        compare.display()
    );
    let corpus = std::env::var_os("S1AP_WIRESHARK_CORPUS")
        .map_or_else(|| here.join("corpus.tsv"), PathBuf::from);
    let output = std::env::var_os("S1AP_WIRESHARK_OUTPUT").map_or_else(
        || Path::new(env!("CARGO_TARGET_TMPDIR")).join("wireshark"),
        PathBuf::from,
    );
    std::fs::create_dir_all(&output).expect("the output directory");

    let rows = std::fs::read_to_string(&corpus).expect("the corpus");
    let mut lines = String::new();
    let mut decoded = 0;
    for (index, row) in rows.lines().enumerate() {
        if row.trim().is_empty() || row.starts_with('#') {
            continue;
        }
        let octets = row.split('\t').next_back().unwrap();
        let octets = hex::decode(octets)
            .unwrap_or_else(|error| panic!("invalid hex on line {}: {error}", index + 1));
        let pdu = S1APPDU::decode(&octets);
        decoded += usize::from(pdu.is_ok());
        writeln!(lines, "{}", reading(&octets, pdu)).unwrap();
    }
    assert!(
        decoded > 0,
        "no S1AP PDUs decoded from {}",
        corpus.display()
    );
    let mut comparison = Command::new("python3")
        .arg("-I")
        .arg(&compare)
        .arg("--protocol")
        .arg("s1ap")
        .arg("--corpus")
        .arg(&corpus)
        .arg("--crate")
        .arg("-")
        .arg("--mapping")
        .arg(here.join("mapping.tsv"))
        .arg("--known")
        .arg(here.join("known.tsv"))
        .arg("--output")
        .arg(&output)
        .stdin(Stdio::piped())
        .spawn()
        .expect("cannot start python3 for the Wireshark comparison");
    let written = comparison.stdin.take().unwrap().write_all(lines.as_bytes());
    let status = comparison.wait().expect("cannot wait for the comparison");
    assert!(
        status.success() && written.is_ok(),
        "Wireshark comparison failed, see {}",
        output.display()
    );
}
