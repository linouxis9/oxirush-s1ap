//! Create the identities, addresses and capabilities that many messages contain.
//!
//! ```
//! # use std::fmt::Write as _;
//! # let mut printed = String::new();
//! # macro_rules! println { ($($argument:tt)*) => { writeln!(printed, $($argument)*).unwrap() } }
//! use oxirush_s1ap::helpers::*;
//! use oxirush_s1ap::{Bits, s1ap::{ENBID, TransportLayerAddress}};
//!
//! // A PLMN, and identities in it
//! let network = plmn("208", "93").unwrap();
//! let mme = gummei(network, 1, 1); // group, code
//! let tracking_area = tai(network, [0x00, 0x01]); // TAC
//! let enb = ENBID::macroENB_ID(Bits::new(0x12345, 20).unwrap());
//! let cell = eutran_cgi(network, &enb, 7).unwrap(); // eNB, cell
//!
//! // A bit string from octets, and the algorithms of a UE from its NAS message
//! let algorithm_mask = oxirush_s1ap::BitString::from([0xe0]);
//! let capabilities = ue_security_capabilities(&[0xf0, 0xf0]);
//!
//! // An IP address. IPv6 works too, and a pair of both
//! let address = std::net::Ipv4Addr::new(10, 0, 0, 1);
//! let held = TransportLayerAddress::from(address);
//! assert_eq!(held.ip_addresses(), (Some(address), None));
//!
//! // Wrong values: an MCC of 2 digits, and a cell number of 9 bits
//! println!("{}", plmn("20", "93").unwrap_err());
//! println!("{}", eutran_cgi(network, &enb, 0x100).unwrap_err());
//! # assert_eq!(printed, r##"invalid mcc: expected 3 digits, found 2
//! # the cell number 256 does not fit in 8 bits
//! # "##);
//! ```
//!
//! ```text
//! invalid mcc: expected 3 digits, found 2
//! the cell number 256 does not fit in 8 bits
//! ```
//!
//! A PLMN has another order of digits than in NAS. `plmn("310", "410")` is the octets
//! `13 40 01` here (TS 36.413 §9.2.3.8), and `13 00 14` in NAS.

use oxirush_aper::{BitString, Bits};
use oxirush_utils::identity::Plmn;

use crate::s1ap::*;
use crate::{Error, ErrorKind};

/// Creates the identity of a network (PLMN) from its MCC and its MNC.
///
/// To get the MCC and the MNC back, use [`Plmn`].
///
/// # Errors
///
/// `Argument`: `mcc` does not have 3 decimal digits, or `mnc` does not have 2 or 3.
///
/// # Examples
///
/// ```
/// use oxirush_s1ap::helpers::plmn;
/// use oxirush_s1ap::identity::Plmn;
///
/// let network = plmn("310", "410")?;
/// assert_eq!(network.0.0, [0x13, 0x40, 0x01]);
/// let read = Plmn::try_from(network).unwrap();
/// assert_eq!((read.mcc(), read.mnc()), ("310", "410"));
/// # Ok::<(), oxirush_s1ap::Error>(())
/// ```
pub fn plmn(mcc: &str, mnc: &str) -> Result<PLMNidentity, Error> {
    let plmn =
        Plmn::new(mcc, mnc).map_err(|error| Error::new(ErrorKind::Argument, error.to_string()))?;
    Ok(PLMNidentity::from(plmn))
}

/// Creates the identity of an MME (GUMMEI).
///
/// # Examples
///
/// ```
/// use oxirush_s1ap::helpers::{gummei, plmn};
///
/// // MME Group 2 and MME Code 1, in PLMN 208-93
/// let mme = gummei(plmn("208", "93")?, 2, 1);
/// assert_eq!((mme.mme_group_id.0, mme.mme_code.0), ([0x00, 0x02], [0x01]));
/// # Ok::<(), oxirush_s1ap::Error>(())
/// ```
pub fn gummei(plmn_identity: PLMNidentity, mme_group_id: u16, mme_code: u8) -> GUMMEI {
    GUMMEI {
        plmn_identity,
        mme_group_id: MMEGroupID(mme_group_id.to_be_bytes()),
        mme_code: MMECode([mme_code]),
        ie_extensions: None,
    }
}

/// Creates the identity of a tracking area (TAI) from its PLMN and its code (TAC).
///
/// # Examples
///
/// ```
/// use oxirush_s1ap::helpers::{plmn, tai};
///
/// // TAC 1 of PLMN 208-93
/// let area = tai(plmn("208", "93")?, [0x00, 0x01]);
/// assert_eq!(area.plmn_identity.0.0, [0x02, 0xf8, 0x39]);
/// assert_eq!(area.tac.0, [0x00, 0x01]);
/// # Ok::<(), oxirush_s1ap::Error>(())
/// ```
pub fn tai(plmn_identity: PLMNidentity, tac: [u8; 2]) -> TAI {
    TAI {
        plmn_identity,
        tac: TAC(tac),
        ie_extensions: None,
    }
}

/// Creates the identity of an LTE cell from its eNB and its number.
///
/// An E-UTRAN cell identity has 28 bits: the eNB ID, then the cell number.
///
/// | eNB ID | Its length | Bits for the cell number |
/// |---|---|---|
/// | Macro | 20 | 8 |
/// | Home | 28 | 0 |
/// | Short macro | 18 | 10 |
/// | Long macro | 21 | 7 |
///
/// # Errors
///
/// `Argument`:
///
/// - `enb_id` does not have the length of its kind.
/// - `cell_id` does not fit in the other bits.
///
/// # Examples
///
/// ```
/// use oxirush_s1ap::helpers::{eutran_cgi, plmn};
/// use oxirush_s1ap::{Bits, s1ap::ENBID};
///
/// // Cell 1 of the macro eNB 0x12345
/// let enb = ENBID::macroENB_ID(Bits::new(0x12345, 20)?);
/// let cell = eutran_cgi(plmn("208", "93")?, &enb, 1)?;
/// assert_eq!(cell.cell_id.0.value(), 0x1234_501);
///
/// // A cell number of 9 bits
/// let error = eutran_cgi(plmn("208", "93")?, &enb, 0x100).unwrap_err();
/// assert_eq!(error.to_string(), "the cell number 256 does not fit in 8 bits");
/// # Ok::<(), oxirush_s1ap::Error>(())
/// ```
pub fn eutran_cgi(
    plmn_identity: PLMNidentity,
    enb_id: &ENBID,
    cell_id: u16,
) -> Result<EUTRANCGI, Error> {
    let (id, name, bits) = match enb_id {
        ENBID::macroENB_ID(id) => (id, "macroENB-ID", 20),
        ENBID::homeENB_ID(id) => (id, "homeENB-ID", 28),
        ENBID::short_macroENB_ID(id) => (id, "short-macroENB-ID", 18),
        ENBID::long_macroENB_ID(id) => (id, "long-macroENB-ID", 21),
    };
    if id.len() != bits {
        return Err(Error::new(
            ErrorKind::Argument,
            format!("invalid {name}: expected {bits} bits, found {}", id.len()),
        ));
    }
    let cell_bits = 28 - bits;
    if cell_id >= 1 << cell_bits {
        return Err(Error::new(
            ErrorKind::Argument,
            format!("the cell number {cell_id} does not fit in {cell_bits} bits"),
        ));
    }
    let eci = (id.value() << cell_bits) | u64::from(cell_id);
    Ok(EUTRANCGI {
        plmn_identity,
        cell_id: CellIdentity(Bits::low(eci, 28)),
        ie_extensions: None,
    })
}

/// Creates the security capabilities of a UE from its NAS message.
///
/// `nas` is the value of the NAS IE "UE network capability" (TS 24.301 §9.9.3.34),
/// without its header. Two octets are read, each with the algorithms 0 to 7:
///
/// | Octet | Algorithms |
/// |---|---|
/// | 1 | EPS encryption (EEA) |
/// | 2 | EPS integrity (EIA) |
///
/// A missing octet gives a zero mask. Validate the NAS IE separately.
/// The result omits algorithm 0 because S1AP assigns it no bit (TS 36.413 §9.2.1.40).
///
/// # Examples
///
/// ```
/// use oxirush_s1ap::helpers::ue_security_capabilities;
///
/// // The algorithms 0 to 3 of each kind, then two octets that are not read
/// let capabilities = ue_security_capabilities(&[0xf0, 0xf0, 0x80, 0x80]);
/// assert_eq!(capabilities.encryption_algorithms.0.as_octets(), [0xe0, 0x00]);
/// assert_eq!(capabilities.integrity_protection_algorithms.0.as_octets(), [0xe0, 0x00]);
/// ```
pub fn ue_security_capabilities(nas: &[u8]) -> UESecurityCapabilities<'static> {
    let bitmap = |octet: usize| BitString::from([nas.get(octet).copied().unwrap_or(0) << 1, 0]);
    UESecurityCapabilities {
        encryption_algorithms: EncryptionAlgorithms(bitmap(0)),
        integrity_protection_algorithms: IntegrityProtectionAlgorithms(bitmap(1)),
        ie_extensions: None,
    }
}

impl TimeToWait {
    /// Returns the time in seconds.
    ///
    /// After a failure with this IE, wait at least this long before you send the request
    /// again (TS 36.413 §9.2.1.61).
    ///
    /// # Examples
    ///
    /// ```
    /// use oxirush_s1ap::s1ap::TimeToWait;
    /// use std::time::Duration;
    ///
    /// let wait = Duration::from_secs(TimeToWait::v10s.seconds());
    /// assert_eq!(wait, Duration::from_secs(10));
    /// ```
    pub fn seconds(self) -> u64 {
        match self {
            Self::v1s => 1,
            Self::v2s => 2,
            Self::v5s => 5,
            Self::v10s => 10,
            Self::v20s => 20,
            Self::v60s => 60,
        }
    }
}
