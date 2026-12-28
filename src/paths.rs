//! Read and edit PDUs as JSON trees.
//!
//! [`to_tree`] converts a PDU to a tree: the name of its message, and its IEs in order.
//! [`from_tree`] converts a tree to a PDU.
//!
//! ```json
//! {"message": "UEContextReleaseRequest",
//!  "ies": [{"MME-UE-S1AP-ID": 42}, {"eNB-UE-S1AP-ID": 7}, {"Cause": {"radioNetwork": "user-inactivity"}}]}
//! ```
//!
//! Each value of a tree has a path. The functions of this module take one:
//!
//! | To | Use |
//! |---|---|
//! | Read values | [`select`], [`paths`] |
//! | Edit a tree | [`set`], [`insert`], [`remove`] |
//! | Check a path before you have a message | [`check_path`] |
//! | Find the type at a path, or the names of its values | [`at`], [`enumerated_at`] |
//! | Decode the octets of a handover container in a tree | [`open`] |
//! | Convert one value instead of a PDU | [`value_tree`], [`value_from_tree`], [`tree_at`] |
//!
//! A tree is a [`Value`], and the macro [`tree!`](crate::tree!) writes one. It
//! implements `Serialize` and `Deserialize` of serde.
//!
//! Keep trees out of logs. They can contain keys, raw NAS payloads and private UE data.
//!
//! # Examples
//!
//! ## Edit a message
//!
//! This edit deliberately removes a mandatory IE and adds an unexpected one.
//!
//! ```
//! use oxirush_s1ap::{build_s1ap, paths, s1ap::*, tree};
//!
//! let pdu = build_s1ap!(UEContextReleaseRequest,
//!     MME_UE_S1AP_ID(1),
//!     eNB_UE_S1AP_ID(7),
//!     Cause(CauseRadioNetwork::user_inactivity),
//! )?;
//! let mut tree = pdu.to_tree();
//! let id = tree::Path::new("/s1ap/eNB-UE-S1AP-ID")?;
//! assert_eq!(paths::select(&tree, &id)?, [&tree!(7)]);
//! paths::set(&mut tree, &id, tree!(9))?;
//! assert_eq!(paths::select(&tree, &id)?, [&tree!(9)]);
//!
//! paths::set(&mut tree, "/s1ap/Cause", tree!({"nas": "normal-release"}))?;
//! paths::remove(&mut tree, "/s1ap/MME-UE-S1AP-ID")?;
//! let name = tree!({"eNBname": "enb-1", "criticality": "ignore"});
//! paths::insert(&mut tree, "/s1ap/-", name)?;
//! let edited = S1APPDU::from_tree(&tree)?.to_tree();
//! assert_eq!(
//!     edited["ies"],
//!     tree!([
//!         {"eNB-UE-S1AP-ID": 9},
//!         {"Cause": {"nas": "normal-release"}},
//!         {"eNBname": "enb-1", "criticality": "ignore"},
//!     ])
//! );
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The other values of the PDU keep their octets.
//!
//! ## Add an IE at a position
//!
//! ```
//! use oxirush_s1ap::{paths, s1ap::S1APPDU, tree};
//!
//! let bytes = hex::decode("0012401500000300000002002a000800020007000240020280")?;
//! let mut tree = S1APPDU::decode(&bytes)?.to_tree();
//!
//! // Add an IE at the end
//! let name = tree!({"eNBname": "enb-1", "criticality": "ignore"});
//! paths::insert(&mut tree, "/s1ap/-", name)?;
//!
//! // Add an unknown IE before another IE, by its number and its octets
//! let unknown = tree!({"60000": {"octets": "c0ffee"}, "criticality": "ignore"});
//! paths::insert(&mut tree, "/s1ap/Cause", unknown)?;
//!
//! // Remove an IE
//! paths::remove(&mut tree, "/s1ap/MME-UE-S1AP-ID")?;
//!
//! let edited = S1APPDU::from_tree(&tree)?.to_tree();
//! assert_eq!(edited["ies"], tree!([
//!     {"eNB-UE-S1AP-ID": 7},
//!     {"60000": {"octets": "c0ffee"}, "criticality": "ignore"},
//!     {"Cause": {"radioNetwork": "user-inactivity"}},
//!     {"eNBname": "enb-1", "criticality": "ignore"},
//! ]));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Read a repeated IE
//!
//! ```
//! use oxirush_s1ap::{paths, s1ap::S1APPDU, tree};
//!
//! // A message that has one IE twice
//! let mut tree = tree!({"message": "UEContextReleaseRequest", "ies": [
//!     {"MME-UE-S1AP-ID": 1},
//!     {"eNB-UE-S1AP-ID": 7},
//!     {"MME-UE-S1AP-ID": 2},
//! ]});
//!
//! // The name selects both, in order
//! let both = paths::select(&tree, "/s1ap/MME-UE-S1AP-ID")?;
//! assert_eq!(both, [&tree!(1), &tree!(2)]);
//!
//! // A position selects one. Its name can follow
//! paths::set(&mut tree, "/s1ap/2/MME-UE-S1AP-ID", tree!(3))?;
//!
//! // The name of another IE is an error
//! let error = paths::select(&tree, "/s1ap/2/eNB-UE-S1AP-ID").unwrap_err();
//! assert_eq!(error.kind(), tree::ErrorKind::Scalar);
//!
//! // `paths` uses positions for the repeated IE
//! let listed: Vec<String> = paths::paths(&tree).into_iter().map(|(path, _)| path).collect();
//! assert_eq!(listed, ["/s1ap/0", "/s1ap/eNB-UE-S1AP-ID", "/s1ap/2"]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Edit a list
//!
//! ```
//! use oxirush_s1ap::{paths, s1ap::S1APPDU, tree, tree::Value};
//!
//! // An IE that is a list of two items, which are IEs themselves
//! let mut tree = tree!({"message": "E-RABReleaseCommand", "ies": [
//!     {"E-RABToBeReleasedList": [
//!         {"E-RABItem": {"e-RAB-ID": 5, "cause": {"nas": "normal-release"}}},
//!         {"E-RABItem": {"e-RAB-ID": 6, "cause": {"nas": "normal-release"}}},
//!     ]},
//! ]});
//!
//! // Read one item by its position, then every item by its name
//! let select = |tree, path| -> Result<Vec<Value>, tree::Error> {
//!     Ok(paths::select(tree, path)?.into_iter().cloned().collect())
//! };
//! assert_eq!(select(&tree, "/s1ap/E-RABToBeReleasedList/1/e-RAB-ID")?, [tree!(6)]);
//! assert_eq!(select(&tree, "/s1ap/E-RABToBeReleasedList/E-RABItem/e-RAB-ID")?, [tree!(5), tree!(6)]);
//!
//! // The name can follow the position
//! assert_eq!(select(&tree, "/s1ap/E-RABToBeReleasedList/1/E-RABItem/e-RAB-ID")?, [tree!(6)]);
//!
//! // Add an item at the end, and remove the first one
//! let item = tree!({"E-RABItem": {"e-RAB-ID": 7, "cause": {"radioNetwork": "unspecified"}}});
//! paths::insert(&mut tree, "/s1ap/E-RABToBeReleasedList/-", item)?;
//! paths::remove(&mut tree, "/s1ap/E-RABToBeReleasedList/0")?;
//!
//! // Change the criticality of an item
//! let path = "/s1ap/E-RABToBeReleasedList/0/criticality";
//! paths::set(&mut tree, path, tree!("reject"))?;
//!
//! let edited = S1APPDU::from_tree(&tree)?.to_tree();
//! assert_eq!(edited["ies"], tree!([{"E-RABToBeReleasedList": [
//!     {"E-RABItem": {"e-RAB-ID": 6, "cause": {"nas": "normal-release"}}, "criticality": "reject"},
//!     {"E-RABItem": {"e-RAB-ID": 7, "cause": {"radioNetwork": "unspecified"}}},
//! ]}]));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Find the type at a path
//!
//! [`at`] returns the name of the type, and what its tree takes. For an extension
//! container, it also returns the IEs that it can have.
//!
//! ```
//! use oxirush_s1ap::tree::Takes;
//! use oxirush_s1ap::{Presence, paths, s1ap::*, tree};
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // The item of an E-RAB in the list of an INITIAL CONTEXT SETUP REQUEST
//!     let item = "/s1ap/E-RABToBeSetupListCtxtSUReq/0/E-RABToBeSetupItemCtxtSUReq";
//!     let at = paths::at(item)?;
//!     assert_eq!((at.name, at.ie), ("E-RABToBeSetupItemCtxtSUReq", Some(52)));
//!
//!     // A member of its value
//!     let qci = paths::at(&format!("{item}/e-RABlevelQoSParameters/qCI"))?;
//!     assert_eq!((qci.name, qci.takes), ("QCI", Takes::Number(255)));
//!
//!     // Its extension container can have five IEs, all optional
//!     let extensions = paths::at(&format!("{item}/iE-Extensions"))?;
//!     let ies = extensions.ies.ok_or("an extension container has IEs")?;
//!     assert_eq!(ies.len(), 5);
//!     assert!(ies.iter().all(|&(_, _, presence)| presence == Presence::Optional));
//!
//!     // Convert a tree to a value, and its octets to a tree
//!     let tree = tree!({
//!         "uEaggregateMaximumBitRateDL": 100_000_000,
//!         "uEaggregateMaximumBitRateUL": 50_000_000,
//!     });
//!     let value: UEAggregateMaximumBitrate = paths::value_from_tree(&tree)?;
//!     let octets = oxirush_s1ap::encode(&value)?;
//!     assert_eq!(hex::encode(&octets), "1805f5e1006002faf080");
//!     let path = "/s1ap/uEaggregateMaximumBitrate";
//!     assert_eq!(paths::tree_at(path, &octets)?, tree);
//!     Ok(())
//! }
//! ```
//!
//! ## List the names of an ENUMERATED
//!
//! ```
//! use oxirush_s1ap::paths;
//!
//! // The names that the value can have
//! let names = paths::enumerated_at("UEContextReleaseRequest", "/s1ap/Cause/nas")?;
//! assert_eq!(names.ok_or("not an ENUMERATED")?, [
//!     "normal-release",
//!     "authentication-failure",
//!     "detach",
//!     "unspecified",
//!     "csg-subscription-expiry",
//!     "uE-not-in-PLMN-serving-area",
//!     "iab-not-authorized",
//! ]);
//!
//! // This value is a CHOICE
//! let choice = paths::enumerated_at("UEContextReleaseRequest", "/s1ap/Cause");
//! assert_eq!(choice, Ok(None));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Check a path
//!
//! ```
//! use oxirush_s1ap::{paths, tree};
//!
//! // Paths that can select a value
//! let check = |path| paths::check_path("UEContextReleaseRequest", path);
//! assert_eq!(check("/s1ap/Cause/nas"), Ok(()));
//! assert_eq!(check("/s1ap/*/radioNetwork"), Ok(()));
//!
//! // A misspelt name
//! let error = check("/s1ap/Cause/radioNetwrok").unwrap_err();
//! assert_eq!(error.member(), Some("radioNetwrok"));
//! assert_eq!(
//!     error.to_string(),
//!     "\"radioNetwrok\" is not a member of Cause, which has radioNetwork, transport, nas, \
//!      protocol, misc at /s1ap/Cause/radioNetwrok",
//! );
//!
//! // An IE that the message cannot have
//! assert_eq!(check("/s1ap/GUMMEI-ID").unwrap_err().kind(), tree::ErrorKind::NoSuchMember);
//! ```
//!
//! [`S1ap::object_set`](crate::S1ap::object_set) returns the IEs that a message can
//! have.
//!
//! ## Edit a handover container
//!
//! [Octets that contain a type](#octets-that-contain-a-type) explains the names in this
//! example.
//!
//! ```
//! use oxirush_s1ap::{paths, s1ap::S1APPDU, tree};
//!
//! // Write the container as a value, under the name of its type
//! let name = "SourceeNB-ToTargeteNB-TransparentContainer";
//! let required = tree!({"message": "HandoverRequired", "ies": [
//!     {"MME-UE-S1AP-ID": 42},
//!     {"eNB-UE-S1AP-ID": 7},
//!     {"Source-ToTarget-TransparentContainer": {name: {
//!         "rRC-Container": "0102",
//!         "targetCell-ID": {"pLMNidentity": "208-93", "cell-ID": 4660},
//!         "uE-HistoryInformation": [{"uTRAN-Cell": "00"}],
//!     }}},
//! ]});
//!
//! // The tree of the PDU shows its octets
//! let mut tree = S1APPDU::from_tree(&required)?.to_tree();
//! assert_eq!(tree["ies"][2]["Source-ToTarget-TransparentContainer"], tree!("000201020002f83900012340200100"));
//!
//! // The path of a value in the container has the name of the type
//! let cell = format!("/s1ap/Source-ToTarget-TransparentContainer/{name}/targetCell-ID/cell-ID");
//! assert_eq!(paths::check_path("HandoverRequired", &cell), Ok(()));
//!
//! // The path is an error until `open` decodes the octets
//! assert_eq!(paths::select(&tree, &cell).unwrap_err().kind(), tree::ErrorKind::OctetsOnly);
//! paths::open(&mut tree, &cell)?;
//! assert_eq!(paths::select(&tree, &cell)?, [&tree!(4660)]);
//!
//! // Edit the container
//! paths::set(&mut tree, &cell, tree!(7))?;
//! let edited = S1APPDU::from_tree(&tree)?.to_tree();
//! assert_eq!(edited["ies"][2]["Source-ToTarget-TransparentContainer"], tree!("000201020002f83900000070200100"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Paths
//!
//! A path starts with `/s1ap`. Then it has the names and the positions of the tree:
//!
//! ```text
//! /s1ap/MME-UE-S1AP-ID = 1
//! /s1ap/Cause/radioNetwork = "user-inactivity"
//! /s1ap/Cause/criticality = "reject"
//! ```
//!
//! The first segment after `/s1ap` selects IEs of the message:
//!
//! | Segment | Selects |
//! |---|---|
//! | `eNB-UE-S1AP-ID` | The IE with this name. If the message has it twice, both |
//! | `0` | The IE at this position. The first one is 0 |
//! | `@id=85` | The IEs with this number |
//! | `*` | Every IE |
//! | `-` | The end of the message, for [`insert`] |
//!
//! The next segments go into the value:
//!
//! | Segment | Selects |
//! |---|---|
//! | A name | A member of a SEQUENCE, or an alternative of a CHOICE |
//! | `0`, `*` | An item of a list, or every item |
//! | The name of an IE | In a list of IEs, the IEs with this name |
//! | `criticality` | After an IE, its criticality. A tree has it only if it is not that of the specification |
//!
//! The name of an IE can follow its position: `/s1ap/0/MME-UE-S1AP-ID`. This is an error
//! if another IE is at this position. If the value has a member with the same name, the
//! path selects the member.
//!
//! The IEs in a list can follow the list by name or by position. These paths select
//! every item, and the second item:
//!
//! ```text
//! /s1ap/E-RABToBeReleasedList/E-RABItem/e-RAB-ID
//! /s1ap/E-RABToBeReleasedList/1/E-RABItem/e-RAB-ID
//! ```
//!
//! The JSON Encoding Rules have a segment `value` after an IE. A path here does not: write
//! `/s1ap/Cause/radioNetwork`, not `/s1ap/Cause/value/radioNetwork`.
//!
//! ## Names
//!
//! In a name, only letters and digits count, and case does not matter.
//! `/s1ap/eNB-UE-S1AP-ID`, `/S1AP/enb_ue_s1ap_id` and `/s1ap/enbues1apid` are the same
//! path. This is true for IEs, members, messages and the values of an ENUMERATED.
//!
//! ## Missing values and wrong names
//!
//! A path selects nothing in these cases:
//!
//! - The message does not have the IE. `select` does not say whether the message could
//!   have it: [`check_path`] does.
//! - The value does not have the optional member.
//! - The CHOICE has another alternative. For example, `/s1ap/Cause/nas` selects nothing
//!   if the cause is a `radioNetwork`.
//!
//! A name that the type cannot have is an error. The error lists the names that it can
//! have. After `*`, a name is an error only if no selected value can have it.
//!
//! # Values
//!
//! The form of a value depends on its ASN.1 type:
//!
//! | ASN.1 | JSON |
//! |---|---|
//! | `BOOLEAN` | `true` or `false` |
//! | `NULL` | `null` |
//! | `INTEGER` | A number of up to 64 bits |
//! | `ENUMERATED` | The name of the value |
//! | `OCTET STRING` | Hexadecimal digits |
//! | `BIT STRING` of one size | Hexadecimal digits. The last octet ends with zero bits |
//! | `BIT STRING` of several sizes | `{"value": "000004", "length": 22}`, with the length in bits |
//! | `BIT STRING` of one size with an extension marker | Hexadecimal digits for this size, and `value` and `length` for others |
//! | A character string | A string |
//! | `OBJECT IDENTIFIER` | A string, such as `"1.2.840"` |
//! | `SEQUENCE` | An object with the members that are present |
//! | `SEQUENCE OF` | A list |
//! | `CHOICE` | An object with one member, the alternative: `{"radioNetwork": "unspecified"}` |
//! | An open type | Hexadecimal digits. In the tree of a PDU, the decoded value |
//!
//! An optional `BIT STRING` whose size stands in the SEQUENCE always has `value` and
//! `length`, such as `dayofWeek` of `ScheduledCommunicationTime`.
//!
//! A tree is read strictly. Unknown members, integers outside their constraint, numbers
//! written as strings and bit strings with wrong octets are errors.
//!
//! ## Readable forms
//!
//! Some types have a shorter form in a tree:
//!
//! | Type | Form | Also read |
//! |---|---|---|
//! | `PLMNidentity` | `"208-93"`, the MCC and the MNC | The octets: `"02f839"` or `"0x134001"` |
//! | `TransportLayerAddress` | `"10.0.0.1"`, `"2001:db8::1"`, or both with a comma | |
//! | `IMSI` | Its digits | |
//! | `UEIdentityIndexValue`, `NB-IoT-UEIdentityIndexValue`, `extended-UEIdentityIndexValue` | A number of 10, 12 or 14 bits | |
//! | `TAC`, `FiveGSTAC`, `LAC`, `RAC`, `CI`, `GTP-TEID`, `M-TMSI`, `MME-Group-ID`, `MME-Code`, `Port-Number`, `CellIdentity`, `NRCellIdentity`, `UL-NAS-Count` | A number | Hexadecimal: `"0x1a"` |
//!
//! The form of the ASN.1 type is also read. A value without a readable form, such as an
//! address of 5 octets, is shown in that form.
//!
//! A PLMN or a number in a string of only decimal digits is an error, because the digits
//! could also be octets. For example, `"310410"` could be PLMN 310-410 or the octets
//! `31 04 10`. Write `"310-410"` or `"0x310410"`.
//!
//! # Errors
//!
//! The functions return [`tree::Error`](crate::tree::Error). `kind()` says what is wrong,
//! `at()` where, and `member()` the name that is unknown or missing.
//!
//! | Kind | Cause |
//! |---|---|
//! | `NoSuchMember` | S1AP has no message or IE with this name, or the type cannot have the member |
//! | `MissingMember` | The tree lacks a member that the type always has |
//! | `Value` | The tree does not have the form of its type |
//! | `OctetsOnly` | The path goes into octets that [`open`] has not decoded, or the IE has no type here. Write its octets |
//! | `NothingSelected` | An edit selects nothing |
//! | `Refused` | An edit removes something that is always present or adds outside a list, or a container needs the tables of the other protocol |
//! | `Path` | The path has a wrong syntax, or does not start with `/s1ap` |
//! | `Limit` | The path has more than 64 segments or 4096 octets, or selects more than 65,536 values |
//! | `NotAList`, `Scalar` | The path needs a list, or goes below a plain value |
//!
//! After an error, the tree is unchanged.
//!
//! # Octets that contain a type
//!
//! For some IEs, the ASN.1 has only an `OCTET STRING`, and the text of TS 36.413 says
//! what the octets contain. At a handover between eNBs:
//!
//! | IE | Its octets contain | Clause |
//! |---|---|---|
//! | `Source-ToTarget-TransparentContainer` | `SourceeNB-ToTargeteNB-TransparentContainer` | 9.2.1.56 |
//! | `Target-ToSource-TransparentContainer` | `TargeteNB-ToSourceeNB-TransparentContainer` | 9.2.1.57 |
//!
//! At a handover to 5GS, they contain types of TS 38.413. Call
//! `oxirush_ngap::paths::register()` once. Without it, the values inside
//! them cannot be read (`Refused`):
//!
//! | IE | Its octets contain | Clause |
//! |---|---|---|
//! | `Source-ToTarget-TransparentContainer` | `SourceNGRANNode-ToTargetNGRANNode-TransparentContainer` | 9.2.1.56 |
//! | `Target-ToSource-TransparentContainer` | `TargetNGRANNode-ToSourceNGRANNode-TransparentContainer` | 9.2.1.57 |
//!
//! A message does not say which type its container has. So a tree shows the octets, and
//! you name the type:
//!
//! - **To write one**, write the name of the type with its value, in place of the
//!   octets: `{"SourceeNB-ToTargeteNB-TransparentContainer": {"rRC-Container": "…",
//!   …}}`.
//! - **To read one**, write the name of the type after the IE:
//!   `/s1ap/Source-ToTarget-TransparentContainer/SourceeNB-ToTargeteNB-TransparentContainer/targetCell-ID`. First call [`open`] with this path, which decodes the octets in the tree. [`check_path`] and [`enumerated_at`] do not need this. [`at`]
//!   does not take such a path.
//!
//! Octets that do not decode are `{"octets": "…"}` under the name of the type. The
//! `rRC-Container` stays octets, because it contains an RRC message.
//!
//! [`to_tree`]: S1APPDU::to_tree
//! [`from_tree`]: S1APPDU::from_tree

// The tables, the paths and the functions of the module, which oxirush-aper writes for
// both protocols.
oxirush_aper::__paths! {
    bindings s1ap, pdu S1APPDU, any crate::s1ap::ErrorIndication<'a>
}

use crate::s1ap::S1APPDU;
use oxirush_aper::Octets;
use oxirush_aper::json::{self, Tree};
use oxirush_aper::protocol::Pdu;

/// The tree of a PDU (feature `tree`).
impl S1APPDU<'_> {
    /// Converts this PDU to a tree: the name of its message, and its IEs in order.
    ///
    /// ```json
    /// {"message": "UEContextReleaseRequest",
    ///  "ies": [{"MME-UE-S1AP-ID": 42}, {"eNB-UE-S1AP-ID": 7}, {"Cause": {"radioNetwork": "user-inactivity"}}]}
    /// ```
    ///
    /// ```
    /// use oxirush_s1ap::{paths, s1ap::S1APPDU, tree};
    ///
    /// // A UE CONTEXT RELEASE REQUEST
    /// let octets = hex::decode("0012401500000300000002002a000800020007000240020280")?;
    /// let pdu = S1APPDU::decode(&octets)?;
    /// let tree = pdu.to_tree();
    /// assert_eq!(tree["message"], tree!("UEContextReleaseRequest"));
    /// assert_eq!(paths::select(&tree, "/s1ap/Cause/radioNetwork")?, [&tree!("user-inactivity")]);
    ///
    /// // Convert it back
    /// assert_eq!(S1APPDU::from_tree(&tree)?.encode()?, octets);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # IEs
    ///
    /// - An IE is an object with its name and its value. An unknown IE has its number
    ///   and its octets: `{"60000": {"octets": "c0ffee"}}`.
    /// - [Values](crate::paths#values) describes the forms of the values.
    /// - An IE is `{"octets": "…"}` if its value does not decode, has additions of a
    ///   later version or is not in the canonical form. [`from_tree`](Self::from_tree)
    ///   then writes the same octets again.
    /// - `"criticality"` stands beside an IE only if it is not that of the
    ///   specification.
    /// - IEs inside a value, such as the items of a list, have the same form:
    ///
    /// ```json
    /// {"E-RABToBeReleasedList": [{"E-RABItem": {"e-RAB-ID": 5, "cause": {"nas": "normal-release"}}}]}
    /// ```
    ///
    /// IEs beyond 64 levels of nesting remain opaque.
    ///
    /// # Unusual messages
    ///
    /// An unknown procedure has its code, its direction and its criticality:
    ///
    /// ```json
    /// {"procedure_code": 200, "direction": "InitiatingMessage", "ies": [], "criticality": "ignore"}
    /// ```
    ///
    /// A message without a list of IEs, such as the private message, has its octets:
    /// `{"message": "PrivateMessage", "octets": "…"}`. So has a message that does not
    /// decode.
    ///
    /// # Memory
    ///
    /// Bound the size of received PDUs before building trees. Many small IEs take far
    /// more memory as a tree than as octets.
    pub fn to_tree(&self) -> Value {
        let (direction, code) = (self.direction(), self.procedure_code());
        let criticality = self.criticality().to_tree();
        shared::tree(&TABLES, direction, code, criticality, self.value())
    }

    /// Creates a PDU from a tree, as [`to_tree`](Self::to_tree) returns one.
    ///
    /// The IEs are encoded in the order of the tree.
    ///
    /// ```
    /// use oxirush_s1ap::{s1ap::S1APPDU, tree};
    ///
    /// let request = tree!({"message": "UEContextReleaseRequest", "ies": [
    ///     {"MME-UE-S1AP-ID": 42},
    ///     {"eNB-UE-S1AP-ID": 7},
    ///     {"Cause": {"radioNetwork": "user-inactivity"}},
    /// ]});
    /// let octets = S1APPDU::from_tree(&request)?.encode()?;
    /// assert_eq!(hex::encode(octets), "0012401500000300000002002a000800020007000240020280");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// The specification gives the procedure code, the direction and the criticalities.
    /// You can also write:
    ///
    /// | Write | To |
    /// |---|---|
    /// | `"criticality"` beside the message or an IE | Replace that of the specification |
    /// | `{"octets": "…"}` as the value of an IE | Send these octets, right or wrong |
    /// | `"octets"` in place of `"ies"` | Send these octets as the message |
    /// | `"procedure_code"` and `"direction"` in place of `"message"` | Send an unknown procedure |
    ///
    /// `"criticality"` is required where the specification has none: for an IE that the
    /// message cannot have, for an extension that its type cannot have, and for an unknown
    /// procedure.
    ///
    /// # Errors
    ///
    /// - `NoSuchMember`: no message or IE has this name, or a value has an unknown member.
    /// - `MissingMember`: a value lacks a member that its type requires.
    /// - `Value`: the tree has another form, a value is not of its type, or a
    ///   criticality is missing.
    pub fn from_tree(tree: &Value) -> Result<S1APPDU<'static>, Error> {
        let parts = shared::tree_parts(&TABLES, tree)?;
        let criticality = json::from_value(&parts.criticality)?;
        let value = Octets::owned(parts.message);
        Ok(S1APPDU::__of(
            parts.direction,
            parts.code,
            criticality,
            value,
        ))
    }

    /// Returns the values at `path` in the [tree](Self::to_tree) of this PDU.
    ///
    /// The result is empty if the message does not decode.
    ///
    /// Naming an IE lets the decoder skip unrelated IE values. A wildcard or
    /// position at the IE level requires decoding the entire list. Each call
    /// returns owned values. For several paths, use [`select`] on one tree.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`select`].
    ///
    /// # Examples
    ///
    /// ```
    /// use oxirush_s1ap::{paths, s1ap::S1APPDU, tree};
    ///
    /// // A UE CONTEXT RELEASE REQUEST
    /// let octets = hex::decode("0012401500000300000002002a000800020007000240020280")?;
    /// let mut pdu = S1APPDU::decode(&octets)?;
    /// let cause = tree::Path::new("/s1ap/Cause/radioNetwork")?;
    /// assert_eq!(pdu.select_at(&cause)?, [tree!("user-inactivity")]);
    ///
    /// pdu.set_at(&cause, tree!("unspecified"))?;
    /// assert_eq!(pdu.select_at(&cause)?, [tree!("unspecified")]);
    /// assert_eq!(paths::select(&pdu.to_tree(), "/s1ap/MME-UE-S1AP-ID")?, [&tree!(42)]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn select_at(&self, path: &crate::tree::Path) -> Result<Vec<Value>, Error> {
        let (direction, code) = (self.direction(), self.procedure_code());
        let criticality = self.criticality().to_tree();
        let tree = match shared::named_ie(&TABLES, path) {
            Some(ie) => {
                shared::tree_with_ie_alone(&TABLES, direction, code, criticality, self.value(), ie)
            }
            None => shared::tree(&TABLES, direction, code, criticality, self.value()),
        };
        Ok(shared::select(&TABLES, &tree, path)?
            .into_iter()
            .cloned()
            .collect())
    }

    /// Sets the value at `path` in the [tree](Self::to_tree) of this PDU.
    ///
    /// A named IE can be edited without decoding unrelated values. The other
    /// IEs keep their value octets, order and criticality. See [`set`] for the
    /// accepted values.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`set`] and [`from_tree`](Self::from_tree).
    /// On error the PDU remains unchanged.
    pub fn set_at(
        &mut self,
        path: &crate::tree::Path,
        value: impl Into<Value>,
    ) -> Result<(), Error> {
        let mut tree = self.tree_for(path);
        shared::set(&TABLES, &mut tree, path, value.into())?;
        *self = S1APPDU::from_tree(&tree)?;
        Ok(())
    }

    // The tree of this PDU for an edit at `path`. Only the IE that `path` names is
    // decoded, or every IE if it names none.
    fn tree_for(&self, path: &crate::tree::Path) -> Value {
        let (direction, code) = (self.direction(), self.procedure_code());
        let criticality = self.criticality().to_tree();
        match shared::named_ie(&TABLES, path) {
            Some(ie) => shared::tree_of_ie(&TABLES, direction, code, criticality, self.value(), ie),
            None => shared::tree(&TABLES, direction, code, criticality, self.value()),
        }
    }
}
