//! Read, build and change messages by the names of their IEs.
//!
//! | To | Use |
//! |---|---|
//! | Read IEs | [`extract_s1ap_ies!`](crate::extract_s1ap_ies) |
//! | Build a message | [`build_s1ap!`](crate::build_s1ap) |
//! | Build one IE | [`Ie::field`](crate::Ie::field) or [`Ie::field_of`](crate::Ie::field_of) |
//! | Change one IE | `set_ie` or `put_ie` |
//!
//! # Names of the IEs
//!
//! The name of an IE is its ASN.1 name without `id-`, and with `_` for `-`. For example,
//! `id-MME-UE-S1AP-ID` is `MME_UE_S1AP_ID`.
//!
//! The name of its type can be different. For example, the type of the IE
//! `SourceMME_GUMMEI` is `GUMMEI`:
//!
//! ```
//! use oxirush_s1ap::{Ie, ie, s1ap::*};
//!
//! fn source(gummei: GUMMEI) -> Result<ProtocolIEField<'static>, oxirush_s1ap::Error> {
//!     ie::SourceMME_GUMMEI::field(Criticality::Ignore, gummei)
//! }
//! ```
//!
//! The name of the type does not compile here:
//!
//! ```compile_fail
//! use oxirush_s1ap::{Ie, ie, s1ap::*};
//!
//! fn source(gummei: GUMMEI) -> Result<ProtocolIEField<'static>, oxirush_s1ap::Error> {
//!     ie::GUMMEI::field(Criticality::Ignore, gummei)
//! }
//! ```
//!
//! # Build one IE
//!
//! `field` takes the criticality. `field_of` uses the criticality that the specification
//! gives the IE in a message:
//!
//! ```
//! use oxirush_s1ap::{Ie, ie, s1ap::*};
//!
//! let ie = ie::MME_UE_S1AP_ID::field(Criticality::Reject, 1)?;
//! assert_eq!(ie.criticality, Criticality::Reject);
//! let ie = ie::MME_UE_S1AP_ID::field_of::<UEContextReleaseRequest>(1)?;
//! assert_eq!(ie.criticality, Criticality::Reject);
//! # Ok::<(), oxirush_s1ap::Error>(())
//! ```
//!
//! # Change one IE
//!
//! A message has the methods `set_ie` and `put_ie`. A PDU has `put_ie`:
//!
//! | The message | `set_ie::<T>(value)` | `put_ie::<T>(value)` |
//! |---|---|---|
//! | has the IE | Changes the value, and returns `true` | Changes the value |
//! | does not have the IE | Returns `false` | Adds the IE |
//! | cannot have the IE, and does not have it | Returns `false` | Returns an error (`Argument`) |
//!
//! A changed IE keeps its criticality and its position. A new IE gets those of the
//! specification. If the message has the IE twice, only the first one changes.
//!
//! Both return an error (`Encode`) if the value does not encode.
//!
//! ```
//! use oxirush_s1ap::{Ie, ie, s1ap::*};
//!
//! let mut message = UplinkNASTransport { protocol_ies: ProtocolIEContainer(vec![
//!     ie::MME_UE_S1AP_ID::field(Criticality::Reject, 1)?,
//! ]) };
//! assert_eq!(message.set_ie::<ie::MME_UE_S1AP_ID>(42), Ok(true));
//!
//! // The message has no eNB UE S1AP ID
//! assert_eq!(message.set_ie::<ie::eNB_UE_S1AP_ID>(7), Ok(false));
//! message.put_ie::<ie::eNB_UE_S1AP_ID>(7)?;
//! assert_eq!(message.protocol_ies.0.len(), 2);
//! # Ok::<(), oxirush_s1ap::Error>(())
//! ```

/// Reads IEs into variables, by name.
///
/// ```text
/// extract_s1ap_ies!(source, Message,
///     KEYWORD variable: Type = IE_NAME(value),
///     KEYWORD variable: Type = IE_NAME(value) => expression,
/// );
/// ```
///
/// `source` is a PDU or a message. `Message` is the type of the message. Each line reads
/// one IE:
///
/// - Without `=>`, `Type` is the type of the IE. If that type wraps one value, the type
///   of the value works too, such as `u32` for an identifier.
/// - With `=>`, the variable is the result of the expression.
///
/// The keyword says what happens if the IE is missing or wrong:
///
/// | Keyword | Variable | The IE is missing | The IE does not decode |
/// |---|---|---|---|
/// | `req` | `Type` | Error `MissingIe` | Error `UndecodableIe` |
/// | `opt` | `Option<Type>` | `None` | Error `UndecodableIe` |
/// | `lax` | `Option<Type>` | `None` | `None` |
///
/// Use `lax` for best-effort reads such as a trace summary. The macro does
/// not check criticality or report a discarded IE. A receiver must check the
/// whole PDU before deciding whether to ignore an IE, reject the message or
/// notify the sender (TS 36.413 §§10.2–10.3).
///
/// An [`ErrorKind::Limit`](crate::ErrorKind::Limit) reports a local decoder
/// limit. With `lax` this error also becomes `None`.
///
/// An IE that the message cannot have does not compile. The method `ie` of a PDU or a message
/// reads one.
///
/// Only the IEs in the call are decoded. If the message has an IE twice, the variable
/// has the first one. `ies` of the message returns all of them.
///
/// A value borrows its octets from the source. Call `into_owned()` to keep it longer.
///
/// # Errors
///
/// The macro returns an error from the enclosing function, as `?` does. The function
/// must return a `Result` whose error implements `From<Error>`.
///
/// If every keyword is `lax`, there is no error, and the function can return anything.
/// With another message, every variable is then `None`: look at `kind()` first.
///
/// - `MissingIe`: an IE with `req` is missing.
/// - `UndecodableIe`: an IE with `req` or `opt` does not decode.
/// - `WrongMessage`: the PDU has another message.
/// - `Decode`: the list of IEs cannot be read, for example because the octets end too
///   early.
///
/// [`Error::ie`](crate::Error::ie) returns the IE.
///
/// # Examples
///
/// ```
/// use oxirush_s1ap::{Error, build_s1ap, extract_s1ap_ies, s1ap::*};
///
/// fn released(pdu: &S1APPDU<'_>) -> Result<(u32, bool, Option<GWContextReleaseIndication>), Error> {
///     let message: UEContextReleaseRequest = pdu.decode_value()?;
///     extract_s1ap_ies!(message, UEContextReleaseRequest,
///         // The number in the identifier
///         req mme: u32 = MME_UE_S1AP_ID(id),
///         // The result of an expression
///         req inactive: bool = Cause(cause) =>
///             cause == Cause::radioNetwork(CauseRadioNetwork::user_inactivity),
///         // An optional IE
///         opt gateway: GWContextReleaseIndication = GWContextReleaseIndication(indication),
///     );
///     Ok((mme, inactive, gateway))
/// }
///
/// let pdu = build_s1ap!(UEContextReleaseRequest,
///     MME_UE_S1AP_ID(1),
///     eNB_UE_S1AP_ID(7),
///     Cause(CauseRadioNetwork::user_inactivity),
/// )?;
/// assert_eq!(released(&pdu)?, (1, true, None));
/// # Ok::<(), Error>(())
/// ```
///
/// A `lax` variable is `None` if the IE is wrong:
///
/// ```
/// # use std::fmt::Write as _;
/// # let mut printed = String::new();
/// # macro_rules! println { ($($argument:tt)*) => { writeln!(printed, $($argument)*).unwrap() } }
/// use oxirush_s1ap::{extract_s1ap_ies, s1ap::*};
///
/// // Returns the cause, if the message has one that decodes
/// fn cause(request: &UEContextReleaseRequest) -> Option<Cause> {
///     extract_s1ap_ies!(request, UEContextReleaseRequest,
///         lax cause: Cause = Cause(value),
///     );
///     cause
/// }
///
/// // A UE CONTEXT RELEASE REQUEST, then the same message with a wrong Cause
/// for octets in [
///     "0012401500000300000002002a000800020007000240020280",
///     "0012401500000300000002002a000800020007000240027280",
/// ] {
///     let pdu = S1APPDU::decode(&hex::decode(octets).unwrap()).unwrap().into_owned();
///     println!("{:?}", cause(&pdu.decode_value().unwrap()));
/// }
/// # assert_eq!(printed, r##"Some(radioNetwork(user_inactivity))
/// # None
/// # "##);
/// ```
///
/// ```text
/// Some(radioNetwork(user_inactivity))
/// None
/// ```
///
/// A message without an IE that `req` reads:
///
/// ```
/// use oxirush_s1ap::{Error, ErrorKind, Ie, extract_s1ap_ies, ie, s1ap::*};
///
/// fn handle(msg: &UplinkNASTransport) -> Result<Vec<u8>, Error> {
///     extract_s1ap_ies!(msg, UplinkNASTransport,
///         req mme_id: u32 = MME_UE_S1AP_ID(id),
///         req nas_pdu: Vec<u8> = NAS_PDU(pdu) => pdu.0.to_vec(),
///         opt enb_id: u32 = eNB_UE_S1AP_ID(id),
///     );
///     let _ = (mme_id, enb_id);
///     Ok(nas_pdu)
/// }
///
/// // A partial message for testing field extraction only.
/// let mut message = UplinkNASTransport { protocol_ies: ProtocolIEContainer(vec![
///     ie::MME_UE_S1AP_ID::field(Criticality::Reject, 1)?,
///     ie::NAS_PDU::field(Criticality::Reject, vec![0x07, 0x6a])?,
/// ]) };
/// assert_eq!(handle(&message)?, [0x07, 0x6a]);
///
/// // Without the NAS-PDU
/// message.protocol_ies.0.pop();
/// assert_eq!(handle(&message).unwrap_err().kind(), ErrorKind::MissingIe);
/// # Ok::<(), Error>(())
/// ```
///
/// This does not compile, because a UE CONTEXT RELEASE REQUEST cannot have this IE:
///
/// ```compile_fail
/// use oxirush_s1ap::{Error, extract_s1ap_ies, s1ap::*};
///
/// fn time_to_wait(pdu: &S1APPDU<'_>) -> Result<Option<TimeToWait>, Error> {
///     extract_s1ap_ies!(pdu, UEContextReleaseRequest,
///         opt wait: TimeToWait = TimeToWait(wait),
///     );
///     Ok(wait)
/// }
/// ```
#[macro_export]
macro_rules! extract_s1ap_ies {
    ($($arguments:tt)*) => {
        $crate::aper::__extract_ies!($crate, s1ap, $($arguments)*)
    };
}

/// Builds a PDU from the names and the values of its IEs.
///
/// ```text
/// build_s1ap!(Message,
///     IE_NAME(value),
///     OPT IE_NAME(option),
///     IGNORE IE_NAME(value),
/// )
/// ```
///
/// `Message` is the type of the message. It gives the PDU its procedure code and its
/// direction. The macro returns a `Result<S1APPDU<'static>, Error>`.
///
/// | Write | To |
/// |---|---|
/// | `Name(value)` | Add an IE with the criticality of the specification |
/// | `OPT Name(option)` | Add an IE if the `Option` has a value |
/// | `REJECT`, `IGNORE` or `NOTIFY` before an IE | Add the IE with this criticality |
/// | `REJECT`, `IGNORE` or `NOTIFY` before the message | Give the PDU this criticality |
///
/// A value is converted with `into()`: write a number, a text, a `Vec` for a list, or the
/// value of one alternative for a CHOICE.
///
/// The IEs are in the order of the call. An IE that the message cannot have does not
/// compile without a criticality. If you write one, `check()` reports the IE.
///
/// # Errors
///
/// `Encode`: a value does not encode, such as an integer outside its constraint.
///
/// A value outside a constraint with an extension marker, such as the length of a name, is
/// not an error: `check()` reports it.
///
/// # Examples
///
/// ```
/// use oxirush_s1ap::{build_s1ap, s1ap::*};
///
/// let pdu = build_s1ap!(UEContextReleaseRequest,
///     MME_UE_S1AP_ID(42),
///     eNB_UE_S1AP_ID(7),
///     Cause(CauseRadioNetwork::user_inactivity),
/// )?;
/// // The PDU and each IE have the criticality of the specification
/// assert!(pdu.check()?.is_empty());
/// assert_eq!(hex::encode(pdu.encode()?), "0012401500000300000002002a000800020007000240020280");
/// # Ok::<(), oxirush_s1ap::Error>(())
/// ```
///
/// With a criticality for the PDU and for each IE:
///
/// ```
/// use oxirush_s1ap::{build_s1ap, s1ap::*};
///
/// let pdu = build_s1ap!(IGNORE UEContextReleaseRequest,
///     REJECT MME_UE_S1AP_ID(1),
///     REJECT eNB_UE_S1AP_ID(7),
///     IGNORE Cause(CauseRadioNetwork::user_inactivity),
/// )?;
/// assert_eq!(pdu.kind(), S1apPduKind::UEContextReleaseRequest);
/// # Ok::<(), oxirush_s1ap::Error>(())
/// ```
///
/// An IE that is there only if the option has a value:
///
/// ```
/// use oxirush_s1ap::{Error, build_s1ap, ie, s1ap::*};
///
/// fn error_indication(enb_id: Option<u32>, cause: Cause) -> Result<S1APPDU<'static>, Error> {
///     build_s1ap!(ErrorIndication,
///         OPT eNB_UE_S1AP_ID(enb_id),
///         Cause(cause),
///     )
/// }
///
/// let cause = Cause::misc(CauseMisc::unspecified);
/// assert!(error_indication(None, cause.clone())?.ie::<ie::eNB_UE_S1AP_ID>().is_none());
/// assert!(error_indication(Some(7), cause)?.ie::<ie::eNB_UE_S1AP_ID>().is_some());
/// # Ok::<(), Error>(())
/// ```
///
/// This does not compile, because a UE CONTEXT RELEASE REQUEST cannot have this IE:
///
/// ```compile_fail
/// use oxirush_s1ap::{build_s1ap, s1ap::*};
///
/// let pdu = build_s1ap!(UEContextReleaseRequest, TimeToWait(TimeToWait::v10s));
/// ```
#[macro_export]
macro_rules! build_s1ap {
    ($($arguments:tt)*) => {
        $crate::aper::__build!($crate, s1ap, "build_s1ap!", $($arguments)*)
    };
}
