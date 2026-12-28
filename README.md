# oxirush-s1ap

[![Crates.io](https://img.shields.io/crates/v/oxirush-s1ap.svg)](https://crates.io/crates/oxirush-s1ap)
[![Documentation](https://docs.rs/oxirush-s1ap/badge.svg)](https://docs.rs/oxirush-s1ap)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

Decode, build and check S1AP messages between an LTE base station (eNB) and the core
network's Mobility Management Entity (MME). The codec implements aligned PER for the
ASN.1 types in 3GPP TS 36.413 V19.2.0.

Each protocol data unit (PDU) carries one message. Its information elements (IEs)
have names and a criticality. For an unknown IE the criticality tells the receiver
to reject the message, ignore the IE, or ignore it and notify the sender.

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
        eNB_UE_S1AP_ID(7),
        Cause(CauseRadioNetwork::radio_connection_with_ue_lost),
    )?;
    let octets = "0012401500000300000002002a0008000200070002400202a0";
    assert_eq!(hex::encode(pdu.encode()?), octets);
    Ok(())
}
```

## Installation

Use Rust 1.88 or later. Version 0.7 is unreleased. The examples on this page use
these dependencies.

```toml
[dependencies]
oxirush-s1ap = { git = "https://github.com/linouxis9/oxirush-s1ap", features = ["tree", "sctp"] }
hex = "0.4"
tokio = { version = "1.36", features = ["macros", "rt"] }
```

No feature is enabled by default, and the typed API needs none. Tokio is only for `sctp`.

| Feature | Adds |
|---|---|
| `tree` | JSON trees, and edits by path |
| `sctp` | The module `connection`: S1AP over SCTP, on Linux |

The crate exports the crates that it uses: `oxirush_s1ap::aper` is the PER codec,
`oxirush_s1ap::identity` has the PLMN identities, and `oxirush_s1ap::tree` has the trees.
Take their types from there, so that Cargo uses one copy of them.

## Which function to use

| Task | API |
|---|---|
| Identify the message | `S1APPDU::decode()`, then `pdu.kind()` |
| Detect octets after the message | `S1APPDU::decode_with_faults()`. `decode()` ignores them |
| Read an IE | `pdu.ie::<ie::Cause>()`, or `pdu.opt_ie::<ie::Cause>()` if it can be absent |
| Read every occurrence of an IE | `pdu.ies::<ie::Cause>()` |
| Read several IEs by name | `extract_s1ap_ies!` |
| Read every IE, including unknown ones | `pdu.protocol_ies()` |
| Read or build a list of bearers | `pdu.items::<ie::E_RABSetupListBearerSURes>()`, or `from_items()` of the list |
| Decode a particular message | `pdu.decode_value::<InitialUEMessage>()` |
| Build a message | `build_s1ap!` |
| Change an IE | `pdu.put_ie::<ie::Cause>(value)` |
| Create a value with its mandatory fields | `new()` of its type, such as `TAI::new(network, 1)` |
| Create the identity of a node or a cell | `helpers` |
| Convert a PLMN, a TAI or an S-TMSI | `TAI::from(tai)`, with the types of `identity` |
| Check a message and choose the cause to answer | `pdu.check()` and `answer()` |
| Connect to an MME, or listen as one | `connection::Connection` and `connection::Listener`, with the feature `sctp` |
| Send a PDU over an SCTP socket of your own | `PPID`, `PORT`, and `pdu.stream(Sender::Enb, streams)` for its stream |
| Find the UE of a PDU | `pdu.ue_ids()` |
| Decode or encode a handover container | `oxirush_s1ap::decode()` and `oxirush_s1ap::encode()` |
| Read or edit a field by path | `pdu.select_at()` or `pdu.set_at()`, with the feature `tree` |

## Follow one UE from S1 setup to initial context setup

The eNB advertises its identity and tracking areas, and the MME answers. The eNB then
forwards the UE's NAS attach request in an INITIAL UE MESSAGE. The MME assigns its UE
ID and sends a downlink NAS message. After the security procedures of NAS, it sends the
UE context and the default bearer to the eNB.

The example omits the exchanges in between, and its security key is a placeholder.
Use [oxirush-nas](https://github.com/linouxis9/oxirush-nas) to read the NAS messages.

```rust
use oxirush_s1ap::helpers::*;
use oxirush_s1ap::identity::Plmn;
use oxirush_s1ap::{build_s1ap, ie, extract_s1ap_ies, s1ap::*};
use std::net::Ipv4Addr;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let network = Plmn::new("208", "93")?;

    // The eNB: its identity, its name and the tracking area it serves
    let enb = global_enb_id(network, 0x12345, 20)?;
    let cell = eutran_cgi(network, &enb.enb_id, 1)?;
    let area = SupportedTAsItem::new(1, vec![network.into()]);
    let request = build_s1ap!(S1SetupRequest,
        Global_ENB_ID(enb),
        eNBname("enb-1"),
        SupportedTAs(vec![area]),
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
    let served = ServedGUMMEIsItem::new(
        vec![network.into()],
        vec![MMEGroupID::from(1)],
        vec![MMECode::from(1)],
    );
    let response = build_s1ap!(S1SetupResponse,
        MMEname("mme-1"),
        ServedGUMMEIs(vec![served]),
        RelativeMMECapacity(255),
    )?;
    assert_eq!(response.to_string(), "S1SetupResponse (procedure 17, successful outcome)");

    // The eNB forwards an ATTACH REQUEST, with the cell the UE is in
    let attach = hex::decode("07410108298039000000001002e0e000040201d031")?;
    let initial = build_s1ap!(InitialUEMessage,
        eNB_UE_S1AP_ID(7u32),
        NAS_PDU(attach),
        TAI(TAI::new(network, 1)),
        EUTRAN_CGI(cell),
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
        MME_UE_S1AP_ID(1),
        eNB_UE_S1AP_ID(enb_id),
        NAS_PDU(authentication),
    )?;
    assert_eq!(
        downlink.to_string(),
        "DownlinkNASTransport (procedure 11, initiating message), MME-UE-S1AP-ID 1, \
         eNB-UE-S1AP-ID 7",
    );

    // After security mode completes, the MME sends the default bearer to the eNB.
    let priority = AllocationAndRetentionPriority::new(
        8,
        PreEmptionCapability::shall_not_trigger_pre_emption,
        PreEmptionVulnerability::not_pre_emptable,
    );
    let qos = ERABLevelQoSParameters::new(9, priority);
    let address = Ipv4Addr::new(10, 0, 0, 1);
    let protected = hex::decode(
        "27c90952d500deb5e3760a28f0eb1367191ed6608ca313644c686023d0b4d64b645aa108a8134e4a",
    )?;
    let bearer = ERABToBeSetupItemCtxtSUReq {
        nas_pdu: Some(protected.clone().into()),
        ..ERABToBeSetupItemCtxtSUReq::new(ERABID(5), qos, address, GTPTEID::from(1))
    };
    let bearers = ERABToBeSetupListCtxtSUReq::from_items([bearer])?;
    let rates = UEAggregateMaximumBitrate {
        ue_aggregate_maximum_bit_rate_dl: BitRate(100_000_000),
        ue_aggregate_maximum_bit_rate_ul: BitRate(50_000_000),
        ie_extensions: None,
    };
    let setup = build_s1ap!(InitialContextSetupRequest,
        MME_UE_S1AP_ID(1),
        eNB_UE_S1AP_ID(enb_id),
        uEaggregateMaximumBitrate(rates),
        E_RABToBeSetupListCtxtSUReq(bearers),
        UESecurityCapabilities(capabilities),
        SecurityKey([0; 32]),
    )?;

    // The eNB reads the two 16-bit masks. S1AP omits EEA0 and EIA0.
    let octets = setup.encode()?;
    let received = S1APPDU::decode(&octets)?;
    assert!(received.check()?.is_empty());
    let radio = received.ie::<ie::UESecurityCapabilities>()?;
    assert_eq!(radio.encryption_algorithms.0.as_octets(), [0xc0, 0]);
    assert_eq!(radio.integrity_protection_algorithms.0.as_octets(), [0xc0, 0]);

    // The request sets up one bearer, E-RAB 5, with QoS class (QCI) 9.
    for bearer in received.items::<ie::E_RABToBeSetupListCtxtSUReq>() {
        let bearer = bearer?;
        assert_eq!((bearer.e_rab_id.0, bearer.e_rab_level_qos_parameters.qci.0), (5, 9));
        let nas = bearer.nas_pdu.ok_or("missing NAS-PDU")?;
        assert_eq!(nas.0, protected);
    }
    Ok(())
}
```

## Connect to an MME

S1AP runs over SCTP, which Linux has in its kernel. A `Connection` sends each PDU on the
stream of its UE, and decodes what it receives. The PDU borrows from the buffer that you
pass to `recv()`.

```rust,no_run
use oxirush_s1ap::connection::{Connection, ConnectionError};
use oxirush_s1ap::{S1apPduKind, build_s1ap, s1ap::*};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mme = Connection::connect("10.0.0.2:36412".parse()?).await?;
    // Add the IEs of your eNB, as in the example above
    mme.send(&build_s1ap!(S1SetupRequest, eNBname("enb-1"))?).await?;

    let mut octets = Vec::new();
    loop {
        match mme.recv(&mut octets).await {
            Ok(Some(pdu)) if pdu.kind() == S1apPduKind::S1SetupResponse => println!("ready"),
            Ok(Some(pdu)) => println!("{pdu}"),
            // The MME shut the association down
            Ok(None) => return Ok(()),
            // The socket failed, as when the association is lost
            Err(ConnectionError::Io(error)) => return Err(error.into()),
            // A message that does not decode, or a restart of the MME. The association goes on
            Err(error) => eprintln!("{error}"),
        }
    }
}
```

An MME calls `Listener::bind()`, then `accept()` for each eNB. A `Connection` starts no
task and no timer, and does not match responses with requests. To send from one task and
receive in another, share it in an `Arc`. For options such as several local addresses or
a larger receive buffer, connect a socket of `connection::sctp` and pass it to
`Connection::new()`.

"Protocol not supported" means that the kernel has no SCTP: run `sudo modprobe sctp`.

[`examples/setup.rs`](examples/setup.rs) has an eNB and an MME that exchange the S1 setup
and one NAS message each way.

## Decode a PDU and read its IEs

Identify the protocol by the SCTP payload protocol identifier: `PPID` is 18 for S1AP and
60 for NGAP. Bytes of one protocol can decode as a message of the other.

`S1APPDU::decode` reads the envelope. It normally borrows the message bytes from the
receive buffer. Fragmented open types require a copy. To reuse the buffer, call
`into_owned()` on the PDU or on the fields you need to keep.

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
            let cause = pdu.ie::<ie::Cause>()?;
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
    assert_eq!(release, "release of MME UE 42, eNB UE 7: radioNetwork(user_inactivity)");
    let failure = receive(&hex::decode("401100080000010002400145")?)?;
    assert_eq!(failure, "S1SetupFailure is not handled here");
    Ok(())
}
```

If the message has no such IE, `ie()` returns an error that names both, and `opt_ie()`
returns `None`.

Reading selected IEs leaves the others undecoded. Use `check()` before acting on a
message. The macro reads the first occurrence of each requested IE. Choose the keyword
for each field separately.

| Keyword | Type | IE is missing | IE does not decode |
|-------|----|------------------------|-------------------------|
| `req` | `T` | Error `MissingIe` | Error `UndecodableIe` |
| `opt` | `Option<T>` | `None` | Error `UndecodableIe` |
| `lax` | `Option<T>` | `None` | `None` |

`req` and `opt` return errors from the enclosing function. A call with only `lax` fields
gives `None` for a missing IE, unreadable content and the wrong message. Use it only
when these cases can share a result.

An expression after `=>` converts the value. The macro checks at compile time that the
message can have the IE. Use `pdu.opt_ie::<T>()` to look for another one.

## Build a PDU

The macro uses the criticalities of the procedure and its IEs from TS 36.413. Write the IEs
in the order of the message's documentation.

| Syntax | Result |
|---|---|
| `Name(value)` | Adds the IE with the criticality of the specification |
| `OPT Name(option)` | Adds the IE only for `Some(value)` |
| `REJECT Name(value)`, `IGNORE ...`, `NOTIFY ...` | Adds the IE with this criticality, also one that the message cannot have |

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
    let wait = response.ie::<ie::TimeToWait>()?;
    assert_eq!(wait.seconds(), 5);
    Ok(())
}
```

| ASN.1 | Rust |
|---|---|
| `id-MME-UE-S1AP-ID` (an IE) | `MME_UE_S1AP_ID` |
| `Pre-emptionCapability` (a type) | `PreEmptionCapability` |
| `pLMNidentity` (a field) | `plmn_identity` |

## Build and read an E-RAB SETUP RESPONSE

`new()` takes the mandatory fields of a struct. The optional fields are `None`. To set
one, write `X { field: Some(value), ..X::new(mandatory) }`.

- A number, octets, an address, a `Plmn` or an alternative of a CHOICE converts to the type
  of its field, as in `TAI::new(network, 1)`. Another type of `identity`, such as
  a TAI, needs `into()`.
- Two arguments that take the same values, such as two numbers, need their types, as in
  `ERABID(6)` and `GTPTEID::from(9)`. The compiler then finds two arguments in the wrong
  order.
- A struct with two mandatory fields of one type, such as two bit rates, has no `new()`.
  Name its fields.

An E-RAB carries the UE's traffic. Each item of a list is an IE with its own criticality.
`from_items()` gives each item the one of the specification. `items()` returns the
recognized items. An absent list gives no items.

```rust
use oxirush_s1ap::{build_s1ap, ie, s1ap::*};
use std::net::Ipv4Addr;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The eNB receives the downlink of E-RAB 6 at 172.24.0.46, TEID 9
    let address = Ipv4Addr::new(172, 24, 0, 46);
    let bearer = ERABSetupItemBearerSURes::new(ERABID(6), address, GTPTEID::from(9));
    let response = build_s1ap!(ERABSetupResponse,
        MME_UE_S1AP_ID(7),
        eNB_UE_S1AP_ID(6),
        E_RABSetupListBearerSURes(ERABSetupListBearerSURes::from_items([bearer])?),
    )?;
    let octets = response.encode()?;
    // The octets of an eNB, from tests/wireshark/corpus.tsv
    assert_eq!(
        hex::encode(&octets),
        "20050022000003000040020007000840020006001c400f000027400a0c1fac18002e00000009",
    );

    let received = S1APPDU::decode(&octets)?;
    assert!(received.check()?.is_empty());
    for bearer in received.items::<ie::E_RABSetupListBearerSURes>() {
        let bearer = bearer?;
        assert_eq!((bearer.e_rab_id.0, u32::from(bearer.gtp_teid)), (6, 9));
        assert_eq!(bearer.transport_layer_address.ip_addresses(), (Some(address), None));
    }
    Ok(())
}
```

## Decode a handover container

Choose the type of the transparent container by the handover procedure and direction
(TS 36.413 §§9.2.1.56–57). This example reads a source-to-target container for LTE.
The RRC container stays opaque.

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

## Check a message and answer it

`check()` decodes the known IEs and compares them with the message definition. It
returns an empty list when it finds no deviations. `check_structure()` checks presence,
criticality, order and duplicates without decoding the values. Both return an error if
the list of IEs cannot be read.

Use `deviation.inner()` for the problem inside a list item or an extension. The outer
deviation has the place.

Pass the complete list of deviations to `answer()`. It returns a cause and a rejection
flag, or `None` if there is nothing to report. A rejection takes precedence over an
earlier notification (TS 36.413 §10.5).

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

The MME can send S1 SETUP FAILURE here because it received an initiating message.
Apply the rules of the procedure before you send anything:

- Handle a response that lacks a mandatory IE locally (§10.3.5).
- Never answer an ERROR INDICATION with another one (§10.5).
- A notification alone lets the procedure continue.

A transfer syntax error takes precedence over abstract syntax errors, even for an IE
with criticality `ignore` (§10.2). `Deviation::OutsideRoot` is a value of a later version:
the criticality of its IE decides.

## Edit a PDU as JSON

With the feature `tree`, call `to_tree()` to read several fields or edit several IEs.
Each value has a path, which starts with `/s1ap` and the name of the IE. An unchanged IE
keeps its value octets, position and criticality.

For repeated reads of one IE, parse a `tree::Path` once and use `select_at()`. The same
path works with `paths::select`, `set`, `insert`, `remove` and `open`.

A tree can contain keys and complete NAS messages. Keep it out of logs.

```rust
use oxirush_s1ap::{paths, s1ap::S1APPDU, tree};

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
    let paths: Vec<String> = paths::paths(&tree)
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
    paths::set(&mut tree, enb_id, tree!(9))?;
    assert_eq!(paths::select(&tree, enb_id)?, [&tree!(9)]);
    paths::set(&mut tree, "/s1ap/Cause/nas", tree!("Normal Release"))?;
    let edited = tree!({"message": "UEContextReleaseRequest", "ies": [
        {"MME-UE-S1AP-ID": 42},
        {"eNB-UE-S1AP-ID": 9},
        {"Cause": {"nas": "normal-release"}},
    ]});
    assert_eq!(S1APPDU::from_tree(&tree)?.to_tree(), edited);

    // A misspelt name is refused, and the tree stays as it was
    let before = tree.clone();
    let misspelt = paths::set(&mut tree, "/s1ap/Cause/radioNetwrok", tree!("unspecified"));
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

The tree has the names of the ASN.1, in a JSON form of this crate. The module [`paths`]
describes paths, repeated IEs, wildcards, lists, ENUMERATED names and handover
containers.

## Write a message from its tree

Name the message and list its IEs in order. The message definition gives the procedure
code, the direction and the criticalities. An IE that the message cannot have needs a
`criticality`. Any IE can be written as its octets, right or wrong.

The tree implements serde's `Serialize` and `Deserialize`. To read JSON text, use
`text.parse::<tree::Value>()`.

```rust
use oxirush_s1ap::{paths, s1ap::S1APPDU, tree};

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
    let criticalities = paths::select(&tree, "/s1ap/*/criticality")?;
    assert_eq!(criticalities, [&tree!("ignore"), &tree!("reject")]);
    Ok(())
}
```

## Limits

- `ErrorKind::Limit` means that the decoder reached a local limit. It does not show that
  the sender made an error.
- `Debug` shows only the length of opaque octets. Treat trees and encoded PDUs as
  sensitive. They can contain subscriber identities and keys.
- The codec keeps no association, UE or procedure state.
- `check()` does not enforce conditions that depend on the procedure or the UE state.
- `check()` of a PDU does not look into handover containers. Decoding one is the check.
- Typed values drop unknown SEQUENCE additions when they are encoded again. Change one IE
  with `put_ie()` or the tree to keep the others.
- RRC containers stay opaque. `paths::open` decodes a handover container. Call
  `oxirush_ngap::paths::register()` first for the containers of NGAP.
- Bound the size of received PDUs. A tree of many small IEs takes far more memory than
  the octets.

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

## Tests

```sh
cargo test --all-features
cargo run --example s1ap_build_pdu
cargo run --example s1ap_extract_ies
cargo run --example s1ap_tree --features tree
cargo run --example setup --features sctp
```

The tests run the examples of this page, and compile the one of SCTP. Without SCTP in the
kernel, the tests of `connection` skip.

The fixtures include messages from pycrate
0.8.1 and PDUs from a lab run with the MME of Open5GS.
[CONTRIBUTING.md](CONTRIBUTING.md) describes the comparisons with other decoders and the
fuzz targets. Report security issues privately as [SECURITY.md](SECURITY.md) says.

## License

Copyright 2025-2026 Valentin D'Emmanuele. Licensed under the
[Apache License, Version 2.0](LICENSE).

## Related crates

- [oxirush-sctp](https://github.com/linouxis9/oxirush-sctp) has the SCTP sockets of `connection`.
- [oxirush-nas](https://github.com/linouxis9/oxirush-nas) decodes NAS payloads.
- [oxirush-ngap](https://github.com/linouxis9/oxirush-ngap) handles 5G signalling.

See the [crate index](https://docs.rs/oxirush) for other protocols.

[`paths`]: https://docs.rs/oxirush-s1ap/latest/oxirush_s1ap/paths/index.html
