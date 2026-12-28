/*
   OxiRush
   Copyright 2025 Valentin D'Emmanuele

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

//! Decode, build and check S1AP messages, which an eNB and an MME exchange over SCTP
//! (3GPP TS 36.413, aligned PER).
//!
//! Each protocol data unit (PDU) carries one message. A message contains information
//! elements (IEs) such as a UE identifier or a cause. An IE's criticality says how
//! to handle an unknown IE. The receiver can reject the message, ignore the IE or
//! ignore it and notify the sender.
//!
//! ```rust
//! use oxirush_s1ap::{build_s1ap, extract_s1ap_ies, s1ap::*};
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // Decode a UE CONTEXT RELEASE REQUEST
//!     let bytes = hex::decode("0012401500000300000002002a000800020007000240020280")?;
//!     let pdu = S1APPDU::decode(&bytes)?;
//!     assert_eq!(
//!         pdu.to_string(),
//!         "UEContextReleaseRequest (procedure 18, initiating message), MME-UE-S1AP-ID 42, \
//!          eNB-UE-S1AP-ID 7",
//!     );
//!
//!     // Each mandatory IE must be present and decode successfully.
//!     extract_s1ap_ies!(pdu, UEContextReleaseRequest,
//!         req mme_id: u32 = MME_UE_S1AP_ID(id),
//!         req enb_id: u32 = eNB_UE_S1AP_ID(id),
//!         req cause: Cause = Cause(cause),
//!     );
//!     assert_eq!((mme_id, enb_id), (42, 7));
//!     assert_eq!(cause, Cause::radioNetwork(CauseRadioNetwork::user_inactivity));
//!
//!     // Build the same message with another cause, and encode it
//!     let pdu = build_s1ap!(UEContextReleaseRequest,
//!         MME_UE_S1AP_ID(42),
//!         eNB_UE_S1AP_ID(7),
//!         Cause(CauseRadioNetwork::radio_connection_with_ue_lost),
//!     )?;
//!     let octets = "0012401500000300000002002a0008000200070002400202a0";
//!     assert_eq!(hex::encode(pdu.encode()?), octets);
//!     Ok(())
//! }
//! ```
//!
//! The [README](https://github.com/linouxis9/oxirush-s1ap#readme) has an example of each
//! task.
//!
//! # Which function do I use?
//!
//! | To | Use |
//! |---|---|
//! | Read some IEs | [`extract_s1ap_ies!`], or [`S1APPDU::ie`](s1ap::S1APPDU::ie) for one |
//! | Keep or change a message | [`S1APPDU::decode_value`](s1ap::S1APPDU::decode_value): a struct with the list of its IEs. They stay octets until you read them |
//! | Read the IEs of any message, also unknown IEs | [`S1APPDU::protocol_ies`](s1ap::S1APPDU::protocol_ies) |
//! | Read or build a list, such as E-RABs | [`S1APPDU::items`](s1ap::S1APPDU::items), and `from_items` of the list |
//! | Build a message | [`build_s1ap!`] |
//! | Create an identity, such as a PLMN or a cell | [`helpers`] |
//! | Change or add an IE | [`S1APPDU::put_ie`](s1ap::S1APPDU::put_ie) |
//! | Decode the octets of a handover container | [`decode`] and [`encode`] |
//! | Find deviations and choose a protocol cause | [`S1APPDU::check`](s1ap::S1APPDU::check) and [`answer`] |
//! | Find encoding errors of a peer | [`S1APPDU::check`](s1ap::S1APPDU::check), and [`aper::decode_with_faults`] for the octets around the message |
//! | Print or edit a message as JSON (feature `tree`) | [`S1APPDU::to_tree`](s1ap::S1APPDU::to_tree) and [`paths`] |
//!
//! # Errors
//!
//! Match on [`ErrorKind`]. [`Error::ie`] identifies the affected IE when known.
//! [`ErrorKind::Limit`] means that the value exceeds a local decoder limit.
//! This error alone does not establish a fault at the peer.
//!
//! ```
//! use oxirush_s1ap::{ErrorKind, s1ap::*};
//!
//! // Read a UE CONTEXT RELEASE REQUEST as an S1 SETUP REQUEST
//! let bytes = hex::decode("0012401500000300000002002a000800020007000240020280").unwrap();
//! let pdu = S1APPDU::decode(&bytes).unwrap();
//! let wrong = pdu.decode_value::<S1SetupRequest>().unwrap_err();
//! assert_eq!(wrong.kind(), ErrorKind::WrongMessage);
//! assert_eq!(
//!     wrong.to_string(),
//!     "the message of this PDU is UEContextReleaseRequest, not S1SetupRequest: \
//!      kind() says which message a PDU holds",
//! );
//!
//! // The octets end too early
//! let short = S1APPDU::decode(&bytes[..10]).unwrap_err();
//! assert_eq!(short.kind(), ErrorKind::Decode);
//! assert_eq!(
//!     short.to_string(),
//!     "these octets do not decode as S1AP-PDU: the octets end before the value does, in its field `value`",
//! );
//! ```
//!
//! Decoding a PDU reads the outer envelope. A message can still lack a mandatory IE
//! or contain an invalid value. [`S1APPDU::check`](s1ap::S1APPDU::check) reports those
//! [deviations](Deviation). A receiver must also enforce the rules of the procedure.
//!
//! # Borrowed and owned values
//!
//! A decoded value borrows its octets from the buffer. For example, a NAS-PDU is a slice
//! of the received PDU. The type of such a value has a lifetime, such as `NASPDU<'a>`. A
//! type without octets has none, such as `Cause`.
//!
//! | To | Write |
//! |---|---|
//! | Read a message | `let pdu = S1APPDU::decode(&octets)?;`, then `pdu.decode_value()?`. The message borrows from `pdu`, so keep `pdu` in a variable |
//! | Keep a value after the PDU is dropped | `value.into_owned()`. In a struct, the type is `NASPDU<'static>` |
//! | Keep a PDU after the buffer is dropped | `pdu.into_owned()`, an `S1APPDU<'static>` |
//! | Create a value that owns its octets | `NASPDU::from(vec)`, a `NASPDU<'static>` |
//!
//! ```
//! use oxirush_s1ap::{Error, build_s1ap, extract_s1ap_ies, s1ap::*};
//!
//! // What a program keeps of a UE after the first message.
//! struct Ue {
//!     enb_id: u32,
//!     // `'static`: the struct owns the octets
//!     nas: NASPDU<'static>,
//! }
//!
//! fn admit(pdu: &S1APPDU<'_>) -> Result<Ue, Error> {
//!     // `nas` borrows from `pdu`
//!     extract_s1ap_ies!(pdu, InitialUEMessage,
//!         req enb_id: u32 = eNB_UE_S1AP_ID(id),
//!         req nas: NASPDU = NAS_PDU(nas),
//!     );
//!     // Copy the octets
//!     Ok(Ue { enb_id, nas: nas.into_owned() })
//! }
//!
//! use oxirush_s1ap::helpers::{eutran_cgi, plmn, tai};
//! let network = plmn("208", "93")?;
//! let enb = ENBID::macroENB_ID(oxirush_s1ap::Bits::new(0x12345, 20)?);
//! let attach = hex::decode("07410108298039000000001002e0e000040201d031").unwrap();
//! let pdu = build_s1ap!(InitialUEMessage,
//!     eNB_UE_S1AP_ID(7),
//!     NAS_PDU(attach.clone()),
//!     TAI(tai(network, [0, 1])),
//!     EUTRAN_CGI(eutran_cgi(network, &enb, 1)?),
//!     RRC_Establishment_Cause(RRCEstablishmentCause::mo_Signalling),
//! )?;
//! assert!(pdu.check()?.is_empty());
//! let ue = admit(&pdu)?;
//! drop(pdu);
//! assert_eq!(ue.enb_id, 7);
//! assert_eq!(ue.nas.0.as_ref(), attach.as_slice());
//! # Ok::<(), Error>(())
//! ```
//!
//! Messages implement `Send` and can be held across an `.await`.
//!
//! # Names
//!
//! The names come from the ASN.1 of the specification:
//!
//! | ASN.1 | Rust |
//! |---|---|
//! | `id-MME-UE-S1AP-ID` (an IE) | [`ie::MME_UE_S1AP_ID`] |
//! | `Pre-emptionCapability` (a type) | `PreEmptionCapability` |
//! | `pLMNidentity`, `iE-Extensions`, `eNB-ID`, `gTP-TEID` (fields) | `plmn_identity`, `ie_extensions`, `enb_id`, `gtp_teid` |
//! | `radioNetwork` (an alternative) | `radioNetwork` |
//! | `om-intervention` (a value) | `om_intervention` |
//!
//! In the name of a field, an abbreviation is one word: `eNBX2TransportLayerAddresses`
//! is `enb_x2_transport_layer_addresses`, and `protocolIEs` is `protocol_ies`. A tree
//! has the names of the ASN.1.
//!
//! The documentation of a type shows its ASN.1. That of a message lists its IEs.
//!
//! A later version of the specification can add alternatives and values to some types.
//! These enums are `#[non_exhaustive]`, so a `match` needs a `_` arm.
//!
//! # Types
//!
//! | ASN.1 | Rust |
//! |---|---|
//! | `INTEGER` | The smallest unsigned or signed integer that fits: `MMEUES1APID(pub u32)` |
//! | `INTEGER` with an extension marker | `u64` or `i64`: `ERABID(pub u64)` |
//! | `OCTET STRING` of one size | An array: `TAC(pub [u8; 2])` |
//! | Another `OCTET STRING`, and an open type | [`Octets`]: `NASPDU<'a>(pub Octets<'a>)` |
//! | `BIT STRING` of up to 64 bits | [`Bits`], a number with a length: `CellIdentity::new(0x1234507)?` |
//! | Another `BIT STRING`, or one with an extension marker | [`BitString`]: `SecurityKey`, `TransportLayerAddress`, `EncryptionAlgorithms` |
//! | A character string | `Cow<'a, str>`: `MMEname<'a>` |
//! | `ENUMERATED`, `CHOICE` | An enum |
//! | `SEQUENCE` | A struct |
//! | `SEQUENCE OF` | A struct with a `Vec` |
//!
//! Rust integer bindings hold at most 64 bits. An extensible ASN.1 integer can be
//! larger. Reading a larger value returns [`ErrorKind::Limit`].
//!
//! Use [`aper`] for the aligned PER codec, [`identity`] for 3GPP identities and
//! [oxirush-nas](https://docs.rs/oxirush-nas) to decode a NAS-PDU.
// The links to the items of the feature `tree` are checked in a build with this feature.
#![cfg_attr(not(feature = "tree"), allow(rustdoc::broken_intra_doc_links))]
#![forbid(unsafe_code)]
#![cfg_attr(docsrs, feature(doc_cfg))]

extern crate alloc;

pub mod helpers;
pub mod macros;
#[cfg(feature = "tree")]
pub mod paths;
#[cfg(feature = "tree")]
mod tree_registry;
// The bindings are formatted where they are generated, by the rustfmt of the toolchain
// that the generator runs with: a later one breaks some of their long lines otherwise.
/// The types of TS 36.413, generated from its ASN.1 modules.
///
/// Start at [`S1APPDU`](s1ap::S1APPDU). [`decode`] and [`encode`] also work on each type
/// alone:
///
/// ```
/// use oxirush_s1ap::{decode, encode, s1ap::MMEUES1APID};
///
/// // `MME-UE-S1AP-ID ::= INTEGER (0..4294967295)`
/// let octets = encode(&MMEUES1APID(42))?;
/// assert_eq!(octets, [0x00, 0x2a]);
/// assert_eq!(decode::<MMEUES1APID>(&octets)?, MMEUES1APID(42));
/// # Ok::<(), oxirush_s1ap::Error>(())
/// ```
#[rustfmt::skip]
pub mod s1ap;
#[doc(hidden)]
pub mod registry;
mod transport;

oxirush_aper::__pdu! {
    pdu S1APPDU, protocol S1ap, name oxirush_s1ap, bindings s1ap,
    specification "TS 36.413", construction "9.3.0", diagnostics "9.2.1.21",
    release "0012401500000300000002002a000800020007000240020280",
    display "UEContextReleaseRequest (procedure 18, initiating message), MME-UE-S1AP-ID 42, eNB-UE-S1AP-ID 7",
    ue MME_UE_S1AP_ID eNB_UE_S1AP_ID,
    pair UE_S1AP_IDs UES1APIDs uE_S1AP_ID_pair(mme_ue_s1ap_id, enb_ue_s1ap_id) mME_UE_S1AP_ID
}

/// The aligned PER codec behind this crate, in the version that it uses.
pub use oxirush_aper as aper;
/// 3GPP identities, from the version of `oxirush-utils` that this crate uses.
///
/// A `PLMNidentity` converts to and from [`identity::Plmn`], which has the MCC and the
/// MNC.
pub use oxirush_utils::identity;
/// JSON trees, from the version of `oxirush-utils` that this crate uses.
///
/// [`tree::Value`] is a JSON value that keeps the order of its members. The macro
/// [`tree!`] writes one, as `serde_json::json!` does.
///
/// To read and edit the tree of a PDU, use [`paths`]. The functions of this module take
/// plain paths, such as `/ies/0`.
///
/// With the matching `oxirush-aper` 0.5 checkout, reuse a parsed S1AP
/// path for reads and edits. The [`tree::Tree`] implementation reads and
/// writes the same message tree as [`s1ap::S1APPDU::to_tree`].
///
/// ```
/// use oxirush_s1ap::{paths, s1ap::S1APPDU, tree};
///
/// let mut message = tree!({"message": "UEContextReleaseRequest", "ies": [
///     {"MME-UE-S1AP-ID": 42},
///     {"eNB-UE-S1AP-ID": 7},
///     {"Cause": {"radioNetwork": "user-inactivity"}},
/// ]});
/// let enb_id = tree::Path::new("/s1ap/eNB-UE-S1AP-ID")?;
/// paths::set(&mut message, &enb_id, tree!(9))?;
/// assert_eq!(paths::select(&message, &enb_id)?, [&tree!(9)]);
/// let pdu: S1APPDU<'static> = tree::from_value(&message)?;
/// assert_eq!(pdu.to_tree(), message);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "tree")]
pub use oxirush_utils::tree;

pub use oxirush_aper::check::answer;
pub use oxirush_aper::protocol::{Ie, Message};
pub use oxirush_aper::{
    AsnType, BitString, Bits, Criticality, Decode, Direction, Encode, Error, ErrorKind, Fault,
    Faults, ObjectSet, Octets, OwnedOctets, Presence, decode, encode,
};
/// A difference between a PDU and its specification. `check()` of a PDU returns a list of
/// them.
///
/// ```
/// use oxirush_s1ap::{Deviation, build_s1ap, s1ap::*};
///
/// // An INITIAL UE MESSAGE with only one of its IEs
/// let pdu = build_s1ap!(InitialUEMessage, eNB_UE_S1AP_ID(7))?;
/// let deviations: Vec<Deviation> = pdu.check()?;
/// assert!(matches!(deviations[0], Deviation::MissingIe { id: 26, .. }));
/// assert_eq!(deviations[0].to_string(), "NAS-PDU (IE 26) is mandatory, and the message does not have it");
/// # Ok::<(), oxirush_s1ap::Error>(())
/// ```
pub use registry::Deviation;
pub use registry::S1ap;
/// The IEs of S1AP, by the names that the macros use.
///
/// Each is a type to name an IE with, such as in `pdu.ie::<ie::Cause>()`. It implements
/// [`Ie`], which has the number of the IE and the type of its value.
pub use registry::ie;
pub use s1ap::S1apPduKind;

pub use transport::{PORT, PPID, Sender, UeIds};

/// Compiles and runs the examples of the README.
#[cfg(all(doctest, feature = "tree"))]
#[doc = include_str!("../README.md")]
struct Readme;
