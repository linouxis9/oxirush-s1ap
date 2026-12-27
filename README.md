# oxirush-s1ap

[![Crates.io](https://img.shields.io/crates/v/oxirush-s1ap.svg)](https://crates.io/crates/oxirush-s1ap)
[![Documentation](https://docs.rs/oxirush-s1ap/badge.svg)](https://docs.rs/oxirush-s1ap)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

Decode, build and check S1AP messages in Rust. An LTE base station (eNB) and a mobility
management entity (MME) exchange these messages over SCTP (3GPP TS 36.413 V19.2.0, aligned PER).

A protocol data unit (PDU) carries one message. Each message contains information elements
(IEs), such as the two identifiers for a user equipment (UE) connection.

```rust
use oxirush_s1ap::{build_s1ap, extract_s1ap_ies, s1ap::*};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Decode a UE CONTEXT RELEASE REQUEST
    let bytes = hex::decode("0012401500000300000002002a000800020007000240020280")?;
    let pdu = S1APPDU::decode(&bytes)?;
    assert_eq!(
        pdu.to_string(),
        "UEContextReleaseRequest (procedure 18, initiating message), MME-UE-S1AP-ID 42, \
         eNB-UE-S1AP-ID 7",
    );

    // All three IEs are mandatory. Each must be present and decode successfully.
    extract_s1ap_ies!(pdu, UEContextReleaseRequest,
        req mme_id: u32 = MME_UE_S1AP_ID(id),
        req enb_id: u32 = eNB_UE_S1AP_ID(id),
        req cause: Cause = Cause(cause),
    );
    assert_eq!((mme_id, enb_id), (42, 7));
    assert_eq!(cause, Cause::radioNetwork(CauseRadioNetwork::user_inactivity));

    // Build the same message with another cause, and encode it
    let pdu = build_s1ap!(UEContextReleaseRequest,
        MME_UE_S1AP_ID(42u32),
        eNB_UE_S1AP_ID(7u32),
        Cause(CauseRadioNetwork::radio_connection_with_ue_lost),
    )?;
    let octets = "0012401500000300000002002a0008000200070002400202a0";
    assert_eq!(hex::encode(pdu.encode()?), octets);
    Ok(())
}
```

## Installation

Version 0.7 is unreleased. The examples below use the Git version and Rust 1.88 or later.

```toml
[dependencies]
oxirush-s1ap = { git = "https://github.com/linouxis9/oxirush-s1ap", features = ["inspect"] }
hex = "0.4" # for the examples of this page
```

No features are enabled by default. Enable `inspect` to read and edit JSON trees.
Use `oxirush_s1ap::aper`, `oxirush_s1ap::identity` and, with `inspect`,
`oxirush_s1ap::tree` for the versions that this crate uses.

Parsed paths in `inspect` and the `tree::Tree` implementation require the matching
`oxirush-aper` 0.5 checkout. If you depend directly on a shared Git crate, copy
both its URL and revision from [`Cargo.toml`](Cargo.toml) so Cargo uses one copy
of its types.

## Which function do I use?

| Task | API |
|---|---|
| Read one IE or a group of IEs | `pdu.ie::<ie::Cause>()` or `extract_s1ap_ies!` |
| Read every IE, including unknown ones | `pdu.protocol_ies()` |
| Read or build a list of bearers | `pdu.items::<ie::E_RABSetupListBearerSURes>()` or the list's `from_items` |
| Build a message | `build_s1ap!` and the `helpers` module |
| Change an IE | `pdu.put_ie::<ie::Cause>(value)` |
| Find deviations and select a protocol cause | `pdu.check()` and `answer()` |
| Check the outer encoding, including trailing octets | `aper::decode_with_faults::<S1APPDU>` |
| Read or edit a JSON tree | `pdu.to_tree()` and [`inspect`] |

## Answer an eNB, from S1 SETUP to INITIAL CONTEXT SETUP

The base station (eNB) sets up the S1 interface and forwards the phone's ATTACH REQUEST.
The MME sends an AUTHENTICATION REQUEST, then sets up the default bearer after NAS security starts.
The example omits the intermediate exchanges.

S1AP carries NAS messages as bytes. The protected ATTACH ACCEPT comes from
[`protected_attach_accept_keeps_the_inner_message`](https://github.com/linouxis9/oxirush-nas/blob/79107315a4306891723ca95bc07f78aa948809b5/src/nas_eps/security.rs)
in oxirush-nas. That test verifies the message at the receiver. This example checks that S1AP
forwards the same bytes. The security key here is a placeholder for the codec example.

```rust
use oxirush_s1ap::helpers::*;
use oxirush_s1ap::{Bits, build_s1ap, ie, extract_s1ap_ies, s1ap::*};
use std::net::Ipv4Addr;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let network = plmn("208", "93")?;

    // The eNB: its identity, its name and the tracking area it serves
    let enb_id = ENBID::macroENB_ID(Bits::new(0x12345, 20)?);
    let enb = GlobalENBID { plmn_identity: network, enb_id: enb_id.clone(), ie_extensions: None };
    let area = SupportedTAsItem {
        tac: TAC([0, 1]),
        broadcast_plmns: BPLMNs(vec![network]),
        ie_extensions: None,
    };
    let request = build_s1ap!(S1SetupRequest,
        Global_ENB_ID(enb),
        eNBname("enb-1"),
        SupportedTAs(SupportedTAs(vec![area])),
        DefaultPagingDRX(PagingDRX::v128),
    )?;

    // The MME reads it, and answers with its name and its GUMMEIs
    let octets = request.encode()?;
    let received = S1APPDU::decode(&octets)?;
    extract_s1ap_ies!(received, S1SetupRequest,
        opt name: String = eNBname(name) => name.0.into_owned(),
        req areas: SupportedTAs = SupportedTAs(areas),
    );
    assert_eq!(received.to_string(), "S1SetupRequest (procedure 17, initiating message)");
    assert_eq!((name.as_deref(), areas.0.len()), (Some("enb-1"), 1));
    let served = ServedGUMMEIsItem {
        served_plmns: ServedPLMNs(vec![network]),
        served_group_ids: ServedGroupIDs(vec![MMEGroupID([0, 1])]),
        served_mmecs: ServedMMECs(vec![MMECode([1])]),
        ie_extensions: None,
    };
    let response = build_s1ap!(S1SetupResponse,
        MMEname("mme-1"),
        ServedGUMMEIs(ServedGUMMEIs(vec![served])),
        RelativeMMECapacity(RelativeMMECapacity(255)),
    )?;
    assert_eq!(response.to_string(), "S1SetupResponse (procedure 17, successful outcome)");

    // The eNB forwards an ATTACH REQUEST, with the cell the UE is in
    let attach = hex::decode("07410108298039000000001002e0e000040201d031")?;
    let initial = build_s1ap!(InitialUEMessage,
        eNB_UE_S1AP_ID(7u32),
        NAS_PDU(attach),
        TAI(tai(network, [0, 1])),
        EUTRAN_CGI(eutran_cgi(network, &enb_id, 1)?),
        RRC_Establishment_Cause(RRCEstablishmentCause::mo_Signalling),
    )?;

    // The MME reads the two IEs it needs, in place in the received octets
    let octets = initial.encode()?;
    let received = S1APPDU::decode(&octets)?;
    extract_s1ap_ies!(received, InitialUEMessage,
        req enb_id: u32 = eNB_UE_S1AP_ID(id),
        req nas: NASPDU = NAS_PDU(nas),
    );
    assert_eq!(
        received.to_string(),
        "InitialUEMessage (procedure 12, initiating message), eNB-UE-S1AP-ID 7",
    );
    // In this fixture, the two UE network capability octets follow the mobile identity.
    // Use a NAS decoder to locate the IE in other requests.
    let advertised = &nas.0[13..15];
    assert_eq!(advertised, [0xe0, 0xe0]);
    let capabilities = ue_security_capabilities(advertised);

    // It gives the UE an MME UE S1AP ID, and answers with an AUTHENTICATION REQUEST
    let authentication = hex::decode(
        "07520023553cbe9637a89d218ae64dae47bf3510aa689c648350b9b9a4a8043ac07aa7e0",
    )?;
    let downlink = build_s1ap!(DownlinkNASTransport,
        MME_UE_S1AP_ID(1u32),
        eNB_UE_S1AP_ID(enb_id),
        NAS_PDU(authentication),
    )?;
    assert_eq!(
        downlink.to_string(),
        "DownlinkNASTransport (procedure 11, initiating message), MME-UE-S1AP-ID 1, \
         eNB-UE-S1AP-ID 7",
    );

    // After security mode completes, the MME sends the default bearer to the eNB.
    let priority = AllocationAndRetentionPriority {
        priority_level: PriorityLevel(8),
        pre_emption_capability: PreEmptionCapability::shall_not_trigger_pre_emption,
        pre_emption_vulnerability: PreEmptionVulnerability::not_pre_emptable,
        ie_extensions: None,
    };
    let protected = hex::decode(
        "27c90952d500deb5e3760a28f0eb1367191ed6608ca313644c686023d0b4d64b645aa108a8134e4a",
    )?;
    let bearer = ERABToBeSetupItemCtxtSUReq {
        e_rab_id: ERABID(5),
        e_rab_level_qos_parameters: ERABLevelQoSParameters {
            qci: QCI(9),
            allocation_retention_priority: priority,
            gbr_qos_information: None,
            ie_extensions: None,
        },
        transport_layer_address: Ipv4Addr::new(10, 0, 0, 1).into(),
        gtp_teid: GTPTEID([0, 0, 0, 1]),
        nas_pdu: Some(NASPDU::from(protected.clone())),
        ie_extensions: None,
    };
    let bearers = ERABToBeSetupListCtxtSUReq::from_items([bearer])?;
    let rates = UEAggregateMaximumBitrate {
        ue_aggregate_maximum_bit_rate_dl: BitRate(100_000_000),
        ue_aggregate_maximum_bit_rate_ul: BitRate(50_000_000),
        ie_extensions: None,
    };
    let setup = build_s1ap!(InitialContextSetupRequest,
        MME_UE_S1AP_ID(1u32),
        eNB_UE_S1AP_ID(enb_id),
        uEaggregateMaximumBitrate(rates),
        E_RABToBeSetupListCtxtSUReq(bearers),
        UESecurityCapabilities(capabilities),
        SecurityKey([0u8; 32]),
    )?;

    // The eNB reads the two 16-bit masks. S1AP omits EEA0 and EIA0.
    let octets = setup.encode()?;
    let received = S1APPDU::decode(&octets)?;
    assert!(received.check()?.is_empty());
    let radio = received.ie::<ie::UESecurityCapabilities>().ok_or("missing capabilities")??;
    assert_eq!(radio.encryption_algorithms.0.as_octets(), [0xc0, 0]);
    assert_eq!(radio.integrity_protection_algorithms.0.as_octets(), [0xc0, 0]);

    // The request sets up one bearer, E-RAB 5, with QoS class (QCI) 9.
    let mut items = received.items::<ie::E_RABToBeSetupListCtxtSUReq>();
    let bearer = items.next().ok_or("missing bearer")??;
    assert!(items.next().is_none());
    assert_eq!((bearer.e_rab_id.0, bearer.e_rab_level_qos_parameters.qci.0), (5, 9));
    let nas = bearer.nas_pdu.ok_or("missing NAS-PDU")?;
    assert_eq!(&nas.0[..], protected.as_slice());
    Ok(())
}
```

## Decode a PDU and read its IEs

`decode` reads the envelope of a PDU: its direction, its procedure, its
criticality and the octets of its message. An IE is decoded when you read
it: an IE that does not decode fails only the read that asks for it.

```rust
use oxirush_s1ap::{S1apPduKind, extract_s1ap_ies, ie, s1ap::*};

fn receive(octets: &[u8]) -> Result<String, Box<dyn std::error::Error>> {
    // The PDU borrows unfragmented values from `octets`.
    let pdu = S1APPDU::decode(octets)?;
    let handled = match pdu.kind() {
        S1apPduKind::UEContextReleaseRequest => {
            // Only the IEs that a field asks for are decoded
            extract_s1ap_ies!(pdu, UEContextReleaseRequest,
                req mme_id: u32 = MME_UE_S1AP_ID(id),
                req enb_id: u32 = eNB_UE_S1AP_ID(id),
            );
            // One IE, by its marker type
            let cause = pdu.ie::<ie::Cause>().transpose()?;
            format!("release of MME UE {mme_id}, eNB UE {enb_id}: {cause:?}")
        }
        S1apPduKind::Other { direction, procedure_code } => {
            format!("procedure {procedure_code} has no {direction}")
        }
        kind => format!("{kind:?} is not handled here"),
    };
    Ok(handled)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A UE CONTEXT RELEASE REQUEST, then an S1 SETUP FAILURE
    let release = receive(&hex::decode("0012401500000300000002002a000800020007000240020280")?)?;
    assert_eq!(release, "release of MME UE 42, eNB UE 7: Some(radioNetwork(user_inactivity))");
    let failure = receive(&hex::decode("401100080000010002400145")?)?;
    assert_eq!(failure, "S1SetupFailure is not handled here");
    Ok(())
}
```

`pdu.decode_value()` returns the message and its encoded IEs. The extractor reads the
first occurrence of each requested IE. Use `ies::<T>()` to read every occurrence.
An expression after `=>` converts the decoded value.

| Field | Type | Missing IE | IE fails to decode |
|---|---|---|---|
| `req` | `T` | `MissingIe` | Error |
| `opt` | `Option<T>` | `None` | Error |
| `lax` | `Option<T>` | `None` | `None` |

Use `lax` for best-effort reads such as a trace summary. It hides errors regardless of
the IE's criticality. Check the message separately when deciding how to respond.

## Build a PDU

An IE name drops the ASN.1 prefix `id-` and replaces each hyphen with an underscore.
For example, `id-MME-UE-S1AP-ID` becomes `MME_UE_S1AP_ID`.

| Syntax | Result |
|---|---|
| `Name(value)` | Use the criticality assigned by the message's ASN.1 object set |
| `OPT Name(option)` | Add the IE only for `Some(value)` |
| `REJECT Name(value)`, `IGNORE ...`, `NOTIFY ...` | Set the criticality explicitly |

```rust
use oxirush_s1ap::{build_s1ap, ie, s1ap::*};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let wait = Some(TimeToWait::v5s);
    let response = build_s1ap!(S1SetupFailure,
        Cause(CauseMisc::control_processing_overload),
        OPT TimeToWait(wait),
    )?;
    assert!(response.check()?.is_empty());
    assert_eq!(response.kind().initiating(), Some(S1apPduKind::S1SetupRequest));
    let wait = response.ie::<ie::TimeToWait>().ok_or("missing retry interval")??;
    assert_eq!(wait.seconds(), 5);
    Ok(())
}
```

## Read each bearer in an E-RAB SETUP RESPONSE

An E-RAB carries the phone's traffic. Each list item has its own identifier and criticality.
`items` returns the recognized items. An absent list produces an empty iterator.

```rust
use oxirush_s1ap::{ie, s1ap::S1APPDU};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Captured E-RAB SETUP RESPONSE from tests/wireshark/corpus.tsv.
    let wire = hex::decode(
        "20050022000003000040020007000840020006001c400f000027400a0c1fac18002e00000009",
    )?;
    let pdu = S1APPDU::decode(&wire)?;
    assert!(pdu.check()?.is_empty());
    let mut items = pdu.items::<ie::E_RABSetupListBearerSURes>();
    let bearer = items.next().ok_or("missing setup item")??;
    assert_eq!(bearer.e_rab_id.0, 6);
    assert_eq!(bearer.gtp_teid.0, [0, 0, 0, 9]);
    assert!(items.next().is_none());
    Ok(())
}
```

## Decode a handover container

For a handover within LTE, the source eNB encodes the target cell and UE history in
`Source-ToTarget-TransparentContainer` (TS 36.413 §9.2.1.56).

```rust
use oxirush_s1ap::s1ap::SourceeNBToTargeteNBTransparentContainer;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let octets = hex::decode("000201020002f83900012340200100")?;
    let container: SourceeNBToTargeteNBTransparentContainer = oxirush_s1ap::decode(&octets)?;
    assert_eq!(container.target_cell_id.cell_id.0.value(), 0x1234);
    assert_eq!(oxirush_s1ap::encode(&container)?, octets);
    Ok(())
}
```

## Diagnose an S1 SETUP REQUEST

`check` reports deviations from the message's object set. For this initiating request,
`answer` chooses a rejecting error ahead of an error that only requires notification.
The MME reports the errors in an S1 SETUP FAILURE when it rejects this request.

Responses, transfer syntax errors and ERROR INDICATION have separate rules (TS 36.413 §§10.2–10.5).
Never answer an ERROR INDICATION with another ERROR INDICATION.

```rust
use oxirush_s1ap::{answer, build_s1ap, s1ap::*};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // TimeToWait is unexpected. Global-ENB-ID and SupportedTAs are missing.
    let request = build_s1ap!(S1SetupRequest,
        DefaultPagingDRX(PagingDRX::v128),
        NOTIFY TimeToWait(TimeToWait::v5s),
    )?;
    let octets = request.encode()?;
    let received = S1APPDU::decode(&octets)?;
    let deviations = received.check()?;
    assert_eq!(deviations.len(), 3);
    assert_eq!(
        answer(&deviations[..1]),
        Some((CauseProtocol::abstract_syntax_error_ignore_and_notify, false)),
    );
    let (cause, rejected) = answer(&deviations).ok_or("no cause")?;
    assert!(rejected);
    assert_eq!(cause, CauseProtocol::abstract_syntax_error_reject);
    let failure = build_s1ap!(S1SetupFailure,
        Cause(Cause::protocol(cause)),
        CriticalityDiagnostics(received.criticality_diagnostics_for_response(&deviations)),
    )?;
    assert_eq!(failure.to_string(), "S1SetupFailure (procedure 17, unsuccessful outcome)");
    assert!(failure.check()?.is_empty());
    Ok(())
}
```

`check_structure()` checks IE presence, order, multiplicity and criticality.
`check()` also checks known values, including assigned extensions. Use
`Deviation::inner()` to inspect the fault inside a list item.

A transfer syntax error takes precedence over abstract syntax errors.
`ErrorKind::Limit` reports a local decoder limit. It does not show that the
peer sent an invalid message.

## Edit a PDU as JSON

With the `inspect` feature, [`inspect`] reads and edits a PDU as a JSON tree.
A path starts with `/s1ap` followed by the IE name. Pass a string or parse
a `tree::Path` once for repeated reads and edits. The `tree::Tree` implementation
of `S1APPDU` uses the same message tree as `S1APPDU::to_tree`.

A tree can contain key material and complete NAS messages. Keep it out of logs.

```rust
use oxirush_s1ap::{inspect, s1ap::S1APPDU, tree};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A UE CONTEXT RELEASE REQUEST, as a tree
    let bytes = hex::decode("0012401500000300000002002a000800020007000240020280")?;
    let mut tree = S1APPDU::decode(&bytes)?.to_tree();
    assert_eq!(tree, tree!({"message": "UEContextReleaseRequest", "ies": [
        {"MME-UE-S1AP-ID": 42},
        {"eNB-UE-S1AP-ID": 7},
        {"Cause": {"radioNetwork": "user-inactivity"}},
    ]}));

    // Each value with the path that selects it
    let paths: Vec<String> = inspect::paths(&tree)
        .iter()
        .map(|(path, value)| format!("{path} = {value}"))
        .collect();
    assert_eq!(paths, [
        "/s1ap/MME-UE-S1AP-ID = 42",
        "/s1ap/eNB-UE-S1AP-ID = 7",
        r#"/s1ap/Cause/radioNetwork = "user-inactivity""#,
    ]);

    // Set a value, and pick another alternative of a CHOICE
    let enb_id = "/s1ap/eNB-UE-S1AP-ID";
    inspect::set(&mut tree, enb_id, tree!(9))?;
    assert_eq!(inspect::select(&tree, enb_id)?, [&tree!(9)]);
    inspect::set(&mut tree, "/s1ap/Cause/nas", tree!("Normal Release"))?;
    let edited = tree!({"message": "UEContextReleaseRequest", "ies": [
        {"MME-UE-S1AP-ID": 42},
        {"eNB-UE-S1AP-ID": 9},
        {"Cause": {"nas": "normal-release"}},
    ]});
    assert_eq!(S1APPDU::from_tree(&tree)?.to_tree(), edited);

    // A misspelt name is refused, and the tree stays as it was
    let before = tree.clone();
    let misspelt = inspect::set(&mut tree, "/s1ap/Cause/radioNetwrok", tree!("unspecified"));
    let error = misspelt.unwrap_err();
    assert_eq!(
        error.to_string(),
        "\"radioNetwrok\" is not a member of Cause, which has radioNetwork, transport, nas, \
         protocol, misc at /s1ap/Cause/radioNetwrok",
    );
    assert_eq!(tree, before);
    Ok(())
}
```

The tree is the crate's own JSON, with the names of the specification, and
not the JSON Encoding Rules (ITU-T X.697).
[The `inspect` module](https://docs.rs/oxirush-s1ap/latest/oxirush_s1ap/inspect/)
has the rules of the paths and more examples: adding and removing IEs,
repeated IEs, list items, ENUMERATED names, handover containers, and
`inspect::at`, which names the type at a path and what its tree takes.

The three paging indexes are unsigned numbers in the message tree.
The wire encoding uses the fixed widths in TS 36.413 §§9.2.3.10, 9.2.3.46 and 9.2.3.47.

| Paging IE | Range in the tree | Bits on the wire |
|---|---:|---:|
| `UEIdentityIndexValue` | 0–1023 | 10 |
| `NB-IoT-UEIdentityIndexValue` | 0–4095 | 12 |
| `extended-UEIdentityIndexValue` | 0–16383 | 14 |

## Write a message from its tree

A tree names the message, in any case, and lists its IEs. The name gives the
direction, the procedure code and the criticalities. An IE can also be
written as its octets, whatever they are, to send a broken message on
purpose. A tree implements `Serialize` and `Deserialize`, so any format of
serde writes it and reads it back.

```rust
use oxirush_s1ap::{inspect, s1ap::S1APPDU, tree};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let request = tree!({
        "message": "ue context release request",
        "ies": [
            {"MME-UE-S1AP-ID": 42},
            {"eNB-UE-S1AP-ID": 7},
            {"Cause": {"radioNetwork": "user-inactivity"}},
            // An IE that the message does not have says its criticality
            {"eNBname": "enb-1", "criticality": "ignore"},
            // An IE that no release has, as its octets
            {"65000": {"octets": "c0ffee"}, "criticality": "reject"},
        ],
    });
    let pdu = S1APPDU::from_tree(&request)?;
    assert_eq!(
        hex::encode(pdu.encode()?),
        "0012402700000500000002002a000800020007000240020280003c40070200656e622d31fde80003c0ffee",
    );

    // The name gave the procedure and the criticalities, which the tree writes
    // where the message does not assign them
    assert_eq!(
        pdu.to_string(),
        "UEContextReleaseRequest (procedure 18, initiating message), MME-UE-S1AP-ID 42, \
         eNB-UE-S1AP-ID 7",
    );
    let tree = pdu.to_tree();
    let criticalities = inspect::select(&tree, "/s1ap/*/criticality")?;
    assert_eq!(criticalities, [&tree!("ignore"), &tree!("reject")]);
    Ok(())
}
```

## Limits

- The application manages SCTP, procedure state and conditional IE requirements.
- A decoded PDU preserves opaque extension data. Rebuilding a typed value can discard
  additions unknown to the bindings.
- RRC and most inter-system handover containers stay opaque. Call
  `oxirush_ngap::inspect::register()` to open supported NG-RAN containers.
- Bound incoming PDU sizes before allocating trees. Memory use depends on the IE types,
  lengths and nesting.

## Performance

| Codec, on six common PDUs | Decoding, every IE as its type | Encoding |
|---|---|---|
| This crate | 185 to 552 ns | 161 to 385 ns |
| rasn 0.29 | 4.0–8.1× slower | 11–15× slower |
| hampi 0.7.2 | 5.5–13× slower | 12–22× slower |
| asn1c (Open5GS 2.8.0) | 9.0–22× slower | 9.6–19× slower |
| pycrate 0.8.1 | 370–880× slower | 470–770× slower |

Medians of ten rounds in turns on one core of an Intel Xeon E5-2680 v4 (a
KVM guest, Linux 7.0, Rust 1.100.0), on 2026-11-15. This crate was at
version 0.6.0; the next version is not measured yet.

A cell of another codec says how much slower it is than this crate on the six
PDUs. The medians differ by more than 10 %, and the ten times of another codec
never overlap those of this crate.
[`benches/README.md`](benches/README.md) has each PDU, the readers and the
checks, the method and the command.

## Tests and fuzzing

```sh
cargo test --all-features
cargo run --example s1ap_build_pdu
```

The Rust examples above run as documentation tests. The test corpus includes pycrate
vectors and messages captured from an Open5GS MME in a lab.
[CONTRIBUTING.md](CONTRIBUTING.md) explains how to regenerate the bindings, check the
fixtures with TShark and run the fuzz targets.
[SECURITY.md](SECURITY.md) explains how to report a vulnerability.

## Related crates

Use [oxirush-nas](https://github.com/linouxis9/oxirush-nas) to read the carried NAS message,
[oxirush-ngap](https://github.com/linouxis9/oxirush-ngap) for 5G access signalling and
[oxirush-sctp](https://github.com/linouxis9/oxirush-sctp) for the transport.

## License

Copyright 2025-2026 Valentin D'Emmanuele. Licensed under the Apache License,
Version 2.0: see [LICENSE](LICENSE).

[`inspect`]: https://docs.rs/oxirush-s1ap/latest/oxirush_s1ap/inspect/index.html
