# Changelog

oxirush-s1ap needs an exact version of oxirush-aper. Update oxirush-aper, oxirush-ngap and
oxirush-s1ap together.

## 0.7.0 - unreleased

### Security

- `Debug` shows opaque octets by length. Trees and explicitly encoded bytes still contain
  the payload.
- Invalid hexadecimal input reports the length without quoting the supplied value.
- Earlier releases could print key material in diagnostics. Check any logs produced by
  those versions.

### Added

- Use `from_items()` to build lists of single containers. The list supplies each item's
  identifier and criticality. Use `items()` to read typed list items.
- `check()` reports list and extension deviations with their enclosing fields.
  `Deviation::inner()` returns the underlying fault.
- `answer()` returns the protocol cause and whether to reject the message.
- `ErrorKind::Limit` distinguishes local decoding limits from invalid input.
  `ErrorKind::UnexpectedIe` and `ErrorIe::list` identify unexpected list items.
- `put_ie::<T>(value)` inserts or replaces an IE. `OPT Name(option)` in `build_s1ap!`
  writes the IE for `Some(value)`.
- Convert an IPv4 address, an IPv6 address or a pair into `TransportLayerAddress`.
  Read the addresses with `ip_addresses()`.
- With the feature `tree`, `select_at()` and `set_at()` take a parsed `tree::Path`.
- `S1apPduKind::initiating()` identifies the initiating message for an outcome.
- The feature `sctp` adds the module `connection`. A `Connection` sends and receives PDUs over
  SCTP on Linux, and a `Listener` accepts the associations of eNBs. Both take a socket of your own with
  `new()`.
- `PPID` and `PORT` are the SCTP numbers of S1AP. `stream()` of a PDU returns its SCTP stream:
  stream 0, or the stream of its UE.
- `ue_ids()` returns the MME UE S1AP ID and the eNB UE S1AP ID of a PDU, and
  `is_ue_associated()` whether it uses UE-associated signalling. In a PATH SWITCH REQUEST, the first
  one is the Source MME UE S1AP ID. The text of the PDU shows it too.
- `Error::is_of_later_version()` identifies an unknown addition to an extensible type.
- Message documentation lists IE names and types.
- `new()` of a struct takes its mandatory fields. Write `TAI::new(network, 1)` instead of a literal
  with `ie_extensions: None`, and `X { field: Some(value), ..X::new(mandatory) }` to set an optional
  field. A list takes an array, a `Vec` or its own type: `SupportedTAsItem::new(1, [network.into()])`.
  Two arguments that take the same values, such as two numbers, need their types, as in
  `ERABID(6)` and `GTPTEID::from(9)`. A struct with two mandatory fields of one type, or with
  two plain numbers, has no `new()`.
- `helpers::global_enb_id(plmn, id, length)` creates the identity of an eNB, and picks the kind of eNB ID by
  its length. Write it instead of a `GlobalENBID` with `ENBID::macroENB_ID(Bits::new(id, 20)?)`.
- `TAI`, `STMSI` and `GUMMEI` convert from `TaiEps`, `STmsiEps` and `Gummei` of `identity`, and
  back. An IE of `build_s1ap!` takes these types too.
- `ERABID` converts from the `EpsBearerId` of `identity`, and back with `try_from()`.
- `GTPTEID` and `MTMSI` convert from and to `u32`, `TAC` and `MMEGroupID` from and to `u16`, and
  `MMECode` from and to `u8`. Write `GTPTEID::from(1)` instead of `GTPTEID([0, 0, 0, 1])`, and
  `u32::from(teid)` instead of `u32::from_be_bytes(teid.0)`.

### Breaking changes

- A tree reads and writes paging indexes as numbers. The ranges are
  0–1023 for `UEIdentityIndexValue`, 0–4095 for `NB-IoT-UEIdentityIndexValue`
  and 0–16383 for `extended-UEIdentityIndexValue`. Their APER bits are unchanged.
- `build_s1ap!` and `Ie::field_of` require a defined IE. To send an unexpected one,
  specify a criticality with `IGNORE TimeToWait(value)` or `ie::TimeToWait::field(criticality, value)`.
- `ie::<T>()` returns the value, or an error of the kind `MissingIe` that names the message
  and the IE. For an IE that can be absent, `opt_ie::<T>()` returns an `Option`.
  Write `pdu.ie::<T>()?` instead of `pdu.ie::<T>().ok_or(..)??`, and `pdu.opt_ie::<T>()?`
  instead of `pdu.ie::<T>().transpose()?`.
- `extract_s1ap_ies!` requires a defined IE. Use `pdu.opt_ie::<T>()` to read another one.
- `helpers` has no `plmn` and no `tai`. Write `Plmn::new("208", "93")?`, with the `Plmn` of `identity`,
  instead of `plmn("208", "93")?`, and `TAI::new(network, 1)` instead of `tai(network, [0, 1])`. The
  other helpers take a `Plmn` or a `PLMNidentity`.
- `helpers` has no `gummei`. Write `Gummei::new(network, 1, 1).into()`, with the `Gummei` of
  `identity`, instead of `gummei(network, 1, 1)`. An IE takes the `Gummei` itself.
- The feature `inspect` is `tree`, and the module `inspect` is `paths`.
  Write `features = ["tree"]` and `paths::select`.
- The functions of trees and paths return `tree::Error`. `kind()` says what is
  wrong, `at()` where, and `member()` the name.
- `ErrorKind` has no `Path`, `Value`, `UnknownMessage` and `UnknownIe`.
  Match on `tree::ErrorKind`.
- `paths::set` and `insert` take any value that converts to a tree, such as a number. `set` with
  `-` or the index after the last item adds to a list, as `insert` does.
- `aper::Reader::finish()` takes `&mut self` and returns `()`. Check `rest()` first to reject
  trailing octets.
- Use oxirush-utils 0.6 when depending on it directly.
- `items::<L>()` returns an error for an unexpected item with criticality `reject`.
  Name the item IE in the iterator type, as in `Items<'_, ie::E_RABToBeSetupItemCtxtSUReq>`.
- Remove the lifetime and calls to `into_owned()` on `MDTConfiguration`, `MDTMode` and `SourceNodeID`.
- Decoding accepts trailing octets. Use `check()` for a message or IE and
  `S1APPDU::decode_with_faults()` for the outer PDU.

### Changed

- `to_tree()` omits an extension's criticality when it matches the ASN.1 assignment.
- Run the Wireshark comparison explicitly with
  `cargo test --features tree --test wireshark -- --ignored`.

### Fixed

- A malformed assigned extension or spare root index produces a transfer syntax error.
  An unknown extensible alternative produces `Deviation::OutsideRoot`.
- `check()` validates assigned extension values, their order and the contents of CHOICE additions.
- `from_tree()` can write opaque NGAP handover containers without registering NGAP.
- An extension integer that does not fit in its `u64` or `i64` is a value of a later version.
  `check()` reports `Deviation::OutsideRoot`, and the criticality of the IE decides.
- `check()` reports a mandatory extension that is missing.
- `helpers::eutran_cgi()` rejects an eNB ID with the wrong bit length.
- The generator keeps the 256-cell aggressor list distinct from the 65,535-cell warning list.

## 0.6.0 - 2026-11-16

It uses oxirush-aper 0.4.0 and oxirush-utils 0.3. Trees are about four times as fast.

### Added

- `inspect::at(path)`: the type of the value at a path, and what its tree takes.
  `inspect::tree_at(path, octets)` returns the tree of octets of that type.
- `inspect::value_tree` and `inspect::value_from_tree`: the tree of one value.
- `encode_into` of a PDU: it appends the octets to a buffer. `encode` allocates once.

### Changed

- **Breaking:** `helpers::ue_security_capabilities` takes the EEA and EIA octets of the NAS IE UE
  network capability (TS 24.301 §9.9.3.34).
- **Breaking:** the types of the messages and the IEs do not implement `tree::Tree`. Use
  `inspect::value_tree` and `inspect::value_from_tree`.

### Removed

- **Breaking:** the feature `serde`. A tree implements `Serialize` and `Deserialize`.

### Migration from 0.5

| 0.5 | 0.6 |
|-----|-----|
| `ue_security_capabilities(0xe0, 0xe0)` | `ue_security_capabilities(&[0xf0, 0xf0])` |
| `value.to_tree()`, `T::from_tree(&tree)` for a type without a lifetime | `inspect::value_tree(&value)?`, `inspect::value_from_tree::<T>(&tree)?` |
| `Message::from_tree(&tree)` | `S1APPDU::from_tree(&tree)?`, then `decode_value::<Message>()?` |
| `features = ["serde"]`, `serde_json::to_string(&pdu)` | `serde_json::to_string(&pdu.to_tree())` |

## 0.5.0 - 2026-11-09

It uses oxirush-aper 0.3.0.

### Added

- `aper::check::answer` and `Deviation::rejects`: the cause to answer a message with, and whether
  to reject the message.
- `TimeToWait::seconds()` (TS 36.413 §9.2.1.61).

### Changed

- **Breaking:** `value` after the name of an IE is an error in a path of `inspect`. Write
  `/s1ap/MME-UE-S1AP-ID`, not `/s1ap/MME-UE-S1AP-ID/value`. The `value` of a bit string stays.

## 0.4.1 - 2026-11-08

It uses oxirush-aper 0.2.1.

### Added

- `Deviation::ExtensionAdditions`: a message has additions of a later version after its IEs.

### Fixed

- `set_protocol_ies()` keeps the extension additions of the message. It removed them.
- Every path of `inspect::paths` selects its value. Two did not: an IE without a name inside a
  value, and an IE inside a list with the same name.

## 0.4.0 - 2026-11-08

It uses oxirush-aper 0.2.0 and oxirush-utils 0.2.0. A PDU has one form as JSON, its tree.

### Added

- The handover containers of a handover to 5GS (TS 36.413 §9.2.1.56 and §9.2.1.57), in a tree. Call
  `oxirush_ngap::inspect::register()` first.
- `message.set_ie::<ie::X>(value)` changes an IE. `ie::X::field` and `ie::X::field_of` create one.
- `S1ap::object_sets()`, `object_set(direction, code)` and `object_set_named(name)`: the messages of
  the specification with their IEs. `S1ap::ie_names()` and `S1ap::item_criticality(id)`.
- `oxirush_s1ap::decode` and `encode`, for any type of the specification.

### Changed

- **Breaking:** `build_s1ap!` takes only the message. A criticality before it is that of the PDU.
- **Breaking:** a variant of `S1apPduKind` has the name of its message.
- **Breaking:** a path of `inspect` goes into the tree of a PDU, not into its view.
- **Breaking:** `Criticality` is the type of oxirush-aper: `Criticality::Reject`. The direction of a
  PDU is a `Direction`.
- **Breaking:** `S1APPDU::decode` borrows from the input. Call `into_owned()` to keep the PDU.
- **Breaking:** an IE has one name in the macros and in the module `ie`: the one after its
  identifier.
- **Breaking:** a SEQUENCE has no `new`. Write a struct literal.
- **Breaking:** the kinds of an error of a tree or a path are `Value` and `Path`.
- **Breaking:** `helpers::eutran_cgi` takes an `ENBID`.

### Removed

- **Breaking:** the view of a PDU. Use its tree.
- **Breaking:** `with_s1ap_ie_mut!`, `build_s1ap_ie!`, `message()`, `is_initiating()`,
  `procedure_name()`, `decode_borrowed`, `VERSION` and the lookups of `inspect`. The table has
  what to write instead.
- **Breaking:** `encode_into` of a PDU. Use `oxirush_s1ap::aper::encode_into`.

### Migration from 0.3

| Before | Now |
|--------|-----|
| `pdu.to_view()?` | `pdu.to_tree()` |
| `S1APPDU::from_view(&view)?`, `pdu.with_view(&view)?` | `S1APPDU::from_tree(&tree)?` |
| `/s1ap/MME-UE-S1AP-ID/value`, `/s1ap/Cause/value/nas` | `/s1ap/MME-UE-S1AP-ID`, `/s1ap/Cause/nas` |
| `{"id": "X", "criticality": "c", "value": v}` in a view | `{"X": v, "criticality": "c"}`, the criticality only if it is not that of the specification |
| `/s1ap/X/octets` set | `/s1ap/X` set to `{"octets": "…"}` |
| The `decoded` of a transfer | The transfer itself |
| `Criticality::reject` | `Criticality::Reject` |
| `pdu.is_initiating()` | `pdu.direction() == Direction::Initiating` |
| `pdu.direction() == "SuccessfulOutcome"` | `pdu.direction() == Direction::Successful` |
| `S1AP_PDU::decode(&octets)?` | `S1APPDU::decode(&octets)?.into_owned()` |
| `S1AP_PDU::decode_borrowed(&octets)?` | `S1APPDU::decode(&octets)?` |
| `pdu.message::<M>()?` | `pdu.decode_value::<M>()?.into_owned()` |
| `pdu.procedure_name()` | `pdu.kind()`, or `pdu.to_string()` |
| `decode_open_type::<T>(&octets)`, `encode_open_type(&value)` | `oxirush_s1ap::decode::<T>(&octets)`, `oxirush_s1ap::encode(&value)` |
| `MME_UE_S1AP_ID(42)` (the type) | `MMEUES1APID(42)` |
| `ErrorKind::NoSuchMember`, `NothingSelected`, `NotOpened` | `ErrorKind::Path` |
| `ErrorKind::Form`, `Edit`, `Limit` | `ErrorKind::Value`, or `Path` for the limits of a path |
| `plmn_from(&identity)` | `Plmn::try_from(identity)` |
| `global_enb_id(plmn, EnbKind::Macro, id)` | `GlobalENBID { plmn_identity: plmn, enb_id: ENBID::macroENB_ID(Bits::new(id, 20)?), ie_extensions: None }` |
| `eutran_cgi(plmn, EnbKind::Macro, id, cell)` | `eutran_cgi(plmn, &ENBID::macroENB_ID(Bits::new(id, 20)?), cell)` |
| `TAI::new(plmn, tac, None)` | `TAI { plmn_identity: plmn, tac, ie_extensions: None }` |
| `tree["message"] == "..."` | `tree["message"] == tree!("...")` |
| `build_s1ap!(InitiatingMessage, Proc, Request, ...)` | `build_s1ap!(Request, ...)` |
| `build_s1ap!(SuccessfulOutcome, Proc, IGNORE, Response, ...)` | `build_s1ap!(IGNORE Response, ...)` |
| `S1apPduKind::Initiating_Proc` | `S1apPduKind::` and the name of the message |
| `with_s1ap_ie_mut!(m, M, X(id) = v)` | `m.set_ie::<ie::X>(v)` |
| `build_s1ap_ie!(REJECT X(v))` | `ie::X::field(Criticality::Reject, v)` |
| `build_s1ap_ie!(Message, X(v))` | `ie::X::field_of::<Message>(v)` |
| `inspect::message_ies(name)` | `S1ap::object_set_named(name)?.ies` |
| `inspect::message_names()`, `message_named(name)` | `S1ap::object_sets()`, `S1ap::object_set_named(name)` |
| `inspect::message_name(&pdu)` | `S1ap::object_set(pdu.direction(), pdu.procedure_code())?.name` |

## 0.3.0 - 2026-10-24

The types are generated from TS 36.413 V19.2.0 (Release 19) instead of V16.6.0. The codec is
[oxirush-aper](https://github.com/linouxis9/oxirush-aper) instead of rasn.

### Added

- `check()` and `check_structure()` of a PDU: the deviations from the specification.
  `criticality_diagnostics()` creates the IE for an answer.
- The feature `inspect`: a PDU as JSON, with paths to read and edit it.
- `ie::<T>()` and `ies::<T>()`, and `items::<L>()` for lists, read
  an IE without decoding the others.
- `protocol_ies()`, `set_protocol_ies()` and `of_message()` of a PDU.
- `extract_s1ap_ies!` takes a PDU, and has `lax` fields. A field can have the type of the number
  itself: `req id: u32 = MME_UE_S1AP_ID(id)`.
- `PLMNidentity` converts from and to the `Plmn` of oxirush-utils.
- The feature `serde`.

### Changed

- **Breaking:** the types of the values:

  | 0.2.0 | 0.3.0 |
  | --- | --- |
  | `Integer` | `u64`, or `i64` if the lower bound is negative |
  | `FixedOctetString<N>` | `[u8; N]` |
  | `OctetString`, `Any` | `Octets<'a>`: `Octets::from(vec)`, or `.into()` |
  | `FixedBitString<N>`, and `BitString` of up to 64 bits | `Bits`: `Bits::new(1, 10)?` |
  | Other `BitString` | `BitString<'a>`: `BitString::from([0xe0, 0x00])` |
  | `PrintableString`, `VisibleString`, `Utf8String` | `Cow<'a, str>` |
  | `SequenceOf<T>` | `Vec<T>` |
  | The statics `MAXNOOF…` | `pub const … : u64` |

- **Breaking:** a type that contains octets has a lifetime, such as `NASPDU<'a>`. Call
  `into_owned()` to keep a value longer than its input.
- **Breaking:** the names of the fields have the words of the ASN.1: `p_lmnidentity` is
  `plmn_identity`, `i_e_extensions` is `ie_extensions`, `e_nb_id` is `enb_id`.
- **Breaking:** the macros return an `oxirush_s1ap::Error`. `build_s1ap!` panicked for a value that
  does not encode. An `opt` field returns an error if its IE does not decode.
- **Breaking:** `decode_value::<T>()` returns an error if the PDU has another message.
- **Breaking:** the macros name an IE after its identifier.
- **Breaking:** the helpers return a `Result` instead of a panic.
- **Breaking:** `int_to_bitvec` and `bytes_to_bitvec` are gone. Use `Bits::new(value, width)?` and `BitString::from(octets)`.
- **Breaking:** one type `ProtocolIEContainer` replaces the container of each message.
- **Breaking:** Rust 1.88 is needed.
- `Display` of a PDU has the name of its message and the identifiers of the UE. `Debug` does not
  show a key.
- **Breaking:** `ECGI-List`, of up to 256 cells, is `ECGI_List`. It shared a type with `ECGIList`,
  of up to 65,535 cells.

### Fixed

- The octets of a PLMN identity with an MNC of three digits (TS 36.413 §9.2.3.8). 310-410
  is `13 40 01`. `helpers::plmn` wrote `13 00 14`.
- The encoding of lists with a constraint, long bit strings, strings with a length of two octets,
  and empty open types.
- Unknown extension additions are skipped, and incomplete values are refused.

The earlier release is described by its tag.
