//! Build node and cell identities and UE security capabilities.
//!
//! Use the same PLMN and eNB ID for the global node identity and the cells it serves.
//! In this example the three-digit MNC is 410 and the tracking area code is 42.
//!
//! ```
//! use oxirush_s1ap::helpers::{eutran_cgi, global_enb_id};
//! use oxirush_s1ap::identity::{Plmn, TaiEps};
//! use oxirush_s1ap::s1ap::TAI;
//!
//! let network = Plmn::new("310", "410")?;
//! let node = global_enb_id(network, 0x12345, 20)?;
//! let cell = eutran_cgi(network, &node.enb_id, 1)?;
//! let area = TAI::from(TaiEps::new(network, 42));
//! assert_eq!(node.plmn_identity, cell.plmn_identity);
//! assert_eq!(area.tac.0, [0, 42]);
//! # Ok::<(), oxirush_s1ap::Error>(())
//! ```
//!
//! # Identities
//!
//! The types of [`identity`] convert to the types of the bindings. An IE of
//! [`build_s1ap!`](crate::build_s1ap) takes both. A `new` function takes a [`Plmn`] too. For
//! another identity, write `area.into()`.
//!
//! | From | To | Back with |
//! |---|---|---|
//! | [`Plmn`] | [`PLMNidentity`] | `Plmn::try_from` |
//! | [`TaiEps`] | [`TAI`] | `TaiEps::try_from` |
//! | [`STmsiEps`] | [`STMSI`] | `STmsiEps::from` |
//! | [`GutiEps`] | [`GUMMEI`] | |
//! | [`EpsBearerId`] | [`ERABID`] | `EpsBearerId::try_from` |
//! | `u32` | [`GTPTEID`], [`MTMSI`] | `u32::from` |
//! | `u16` | [`TAC`], [`MMEGroupID`] | `u16::from` |
//! | `u8` | [`MMECode`] | `u8::from` |
//!
//! When the MNC has three digits, S1AP and NAS place those digits differently.
//! The PLMN 310-410 encodes as `13 40 01` in S1AP (TS 36.413 §9.2.3.8) and
//! `13 00 14` in NAS.

use oxirush_aper::{BitString, Bits};
use oxirush_utils::identity::{self, EpsBearerId, GutiEps, Plmn, STmsiEps, TaiEps};

use crate::s1ap::*;
use crate::{Error, ErrorKind};

fn fits(what: &str, value: u64, bits: u32) -> Result<u64, Error> {
    if value >> bits != 0 {
        return Err(Error::new(
            ErrorKind::Argument,
            format!("{what} {value} does not fit in {bits} bits"),
        ));
    }
    Ok(value)
}

/// Creates the identity of an MME (GUMMEI).
///
/// # Examples
///
/// ```
/// use oxirush_s1ap::helpers::gummei;
/// use oxirush_s1ap::identity::Plmn;
///
/// // MME Group 2 and MME Code 1, in PLMN 208-93
/// let mme = gummei(Plmn::new("208", "93")?, 2, 1);
/// assert_eq!((mme.mme_group_id.0, mme.mme_code.0), ([0x00, 0x02], [0x01]));
/// # Ok::<(), oxirush_s1ap::Error>(())
/// ```
pub fn gummei(plmn_identity: impl Into<PLMNidentity>, mme_group_id: u16, mme_code: u8) -> GUMMEI {
    GUMMEI {
        plmn_identity: plmn_identity.into(),
        mme_group_id: mme_group_id.into(),
        mme_code: mme_code.into(),
        ie_extensions: None,
    }
}

/// Creates the identity of an eNB from its PLMN and its number.
///
/// `enb_length` is the length of the eNB ID in bits, which gives its kind (TS 36.413 §9.2.1.37).
///
/// | `enb_length` | eNB ID |
/// |---|---|
/// | 18 | Short macro |
/// | 20 | Macro |
/// | 21 | Long macro |
/// | 28 | Home |
///
/// # Errors
///
/// Returns [`ErrorKind::Argument`] if `enb_length` is another number, or `enb_id` does not fit in
/// `enb_length` bits.
///
/// # Examples
///
/// ```
/// use oxirush_s1ap::helpers::global_enb_id;
/// use oxirush_s1ap::{Bits, identity::Plmn, s1ap::ENBID};
///
/// // The macro eNB 0x12345
/// let network = Plmn::new("208", "93")?;
/// let node = global_enb_id(network, 0x12345, 20)?;
/// assert_eq!(node.enb_id, ENBID::macroENB_ID(Bits::new(0x12345, 20)?));
///
/// let error = global_enb_id(network, 0x12345, 22).unwrap_err();
/// assert_eq!(error.to_string(), "invalid eNB ID: expected 18, 20, 21 or 28 bits, found 22");
/// # Ok::<(), oxirush_s1ap::Error>(())
/// ```
pub fn global_enb_id(
    plmn_identity: impl Into<PLMNidentity>,
    enb_id: u32,
    enb_length: u32,
) -> Result<GlobalENBID, Error> {
    let kind = match enb_length {
        18 => ENBID::short_macroENB_ID,
        20 => ENBID::macroENB_ID,
        21 => ENBID::long_macroENB_ID,
        28 => ENBID::homeENB_ID,
        _ => {
            return Err(Error::new(
                ErrorKind::Argument,
                format!("invalid eNB ID: expected 18, 20, 21 or 28 bits, found {enb_length}"),
            ));
        }
    };
    let enb_id = fits("the eNB ID", enb_id.into(), enb_length)?;
    Ok(GlobalENBID {
        plmn_identity: plmn_identity.into(),
        enb_id: kind(Bits::low(enb_id, enb_length as usize)),
        ie_extensions: None,
    })
}

/// Creates the identity of an LTE cell from its eNB and its number.
///
/// The eNB ID occupies the leftmost bits of the 28-bit cell identity
/// (TS 36.413 §9.2.1.38). The cell number occupies the remaining bits.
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
/// Returns [`ErrorKind::Argument`] if the eNB ID has the wrong width, or if the cell
/// number exceeds the remaining bits.
///
/// # Examples
///
/// ```
/// use oxirush_s1ap::helpers::eutran_cgi;
/// use oxirush_s1ap::{Bits, identity::Plmn, s1ap::ENBID};
///
/// let network = Plmn::new("208", "93")?;
/// // Cell 1 of the macro eNB 0x12345
/// let enb = ENBID::macroENB_ID(Bits::new(0x12345, 20)?);
/// let cell = eutran_cgi(network, &enb, 1)?;
/// assert_eq!(cell.cell_id.0.value(), 0x1234_501);
///
/// // A cell number of 9 bits
/// let error = eutran_cgi(network, &enb, 0x100).unwrap_err();
/// assert_eq!(error.to_string(), "the cell number 256 does not fit in 8 bits");
/// # Ok::<(), oxirush_s1ap::Error>(())
/// ```
pub fn eutran_cgi(
    plmn_identity: impl Into<PLMNidentity>,
    enb_id: &ENBID,
    cell_id: u16,
) -> Result<EUTRANCGI, Error> {
    let (id, name, bits) = match enb_id {
        ENBID::macroENB_ID(id) => (id, "macroENB-ID", 20),
        ENBID::homeENB_ID(id) => (id, "homeENB-ID", 28),
        ENBID::short_macroENB_ID(id) => (id, "short-macroENB-ID", 18),
        ENBID::long_macroENB_ID(id) => (id, "long-macroENB-ID", 21),
    };
    if id.len() != bits as usize {
        return Err(Error::new(
            ErrorKind::Argument,
            format!("invalid {name}: expected {bits} bits, found {}", id.len()),
        ));
    }
    let cell_id = fits("the cell number", cell_id.into(), 28 - bits)?;
    let eci = (id.value() << (28 - bits)) | cell_id;
    Ok(EUTRANCGI {
        plmn_identity: plmn_identity.into(),
        cell_id: CellIdentity(Bits::low(eci, 28)),
        ie_extensions: None,
    })
}

/// Creates the security capabilities of a UE from its NAS message.
///
/// `nas` is the value of the NAS IE "UE network capability" (TS 24.301 §9.9.3.34),
/// without its type and length. The first two octets each describe algorithms 0 to 7.
///
/// | Octet | Algorithms |
/// |---|---|
/// | 1 | EPS encryption (EEA) |
/// | 2 | EPS integrity (EIA) |
///
/// Validate the NAS IE length before calling this function. Each missing octet
/// produces a zero bitmap. The helper ignores octets beyond the second.
///
/// Each S1AP bitmap has 16 bits. The first bit represents algorithm 1.
/// Algorithm 0 has no bit in S1AP (TS 36.413 §9.2.1.40).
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

/// Fails if the PLMN identity has a digit that is not decimal.
impl TryFrom<TAI> for TaiEps {
    type Error = identity::Error;

    fn try_from(area: TAI) -> Result<Self, Self::Error> {
        let plmn = Plmn::try_from(area.plmn_identity)?;
        Ok(Self::new(plmn, area.tac.into()))
    }
}

impl From<TaiEps> for TAI {
    fn from(area: TaiEps) -> Self {
        Self::new(area.plmn(), area.tac())
    }
}

impl From<STmsiEps> for STMSI {
    fn from(id: STmsiEps) -> Self {
        Self::new(id.mme_code().into(), id.m_tmsi().into())
    }
}

impl From<STMSI> for STmsiEps {
    fn from(id: STMSI) -> Self {
        Self::new(id.mmec.into(), id.m_tmsi.into())
    }
}

/// The MME that assigned the GUTI.
impl From<GutiEps> for GUMMEI {
    fn from(id: GutiEps) -> Self {
        gummei(id.plmn(), id.mme_group_id(), id.mme_code())
    }
}

impl From<EpsBearerId> for ERABID {
    fn from(bearer: EpsBearerId) -> Self {
        Self(bearer.0.into())
    }
}

/// Fails if the number does not fit in the 8 bits of an [`EpsBearerId`]. The type of the
/// E-RAB ID is extensible, so a peer can send such a number.
impl TryFrom<ERABID> for EpsBearerId {
    type Error = Error;

    fn try_from(id: ERABID) -> Result<Self, Error> {
        Ok(Self(fits("the E-RAB ID", id.0, 8)? as u8))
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
