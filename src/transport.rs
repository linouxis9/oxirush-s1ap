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

//! What a transport needs to know of a PDU: the numbers that IANA assigned, the UE of a
//! PDU and its SCTP stream.

use oxirush_aper::Presence;
use oxirush_aper::protocol::Source;

use crate::s1ap::{S1APPDU, UES1APIDs};
use crate::{Error, ErrorKind, Ie, S1ap, ie};

/// The SCTP payload protocol identifier of S1AP (TS 36.412 §7).
pub const PPID: u32 = 18;

/// The SCTP port of the MME (TS 36.412 §7).
pub const PORT: u16 = 36412;

// The IEs with an identifier of the UE. The last one is in a PATH SWITCH REQUEST.
const UE_IDS: [u16; 4] = [
    ie::MME_UE_S1AP_ID::ID,
    ie::eNB_UE_S1AP_ID::ID,
    ie::UE_S1AP_IDs::ID,
    ie::SourceMME_UE_S1AP_ID::ID,
];

/// The identifiers of a UE that a PDU has. [`S1APPDU::ue_ids`] returns them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct UeIds {
    /// The MME UE S1AP ID, which the MME assigns.
    pub mme: Option<u32>,
    /// The eNB UE S1AP ID, which the eNB assigns.
    pub enb: Option<u32>,
}

/// The node that sends a PDU.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sender {
    /// The MME.
    Mme,
    /// The eNB.
    Enb,
}

impl S1APPDU<'_> {
    /// Returns the identifiers of the UE that this PDU names.
    ///
    /// An identifier is `None` if the PDU does not have it, or if it does not decode.
    ///
    /// A PATH SWITCH REQUEST has the MME UE S1AP ID under the name Source MME UE S1AP ID.
    ///
    /// # Examples
    ///
    /// ```
    /// use oxirush_s1ap::{UeIds, build_s1ap, s1ap::*};
    ///
    /// let pdu = build_s1ap!(UEContextReleaseCommand,
    ///     UE_S1AP_IDs(UES1APIDPair::new(MMEUES1APID(42), ENBUES1APID(7))),
    ///     Cause(CauseNas::normal_release),
    /// )?;
    /// assert_eq!(pdu.ue_ids(), UeIds { mme: Some(42), enb: Some(7) });
    /// # Ok::<(), oxirush_s1ap::Error>(())
    /// ```
    pub fn ue_ids(&self) -> UeIds {
        // The first IE with an identifier decides, also one that does not decode.
        let (mut mme, mut enb) = (None, None);
        let mut ies = Source::<S1ap>::__of_pdu(self).__walk();
        while (mme.is_none() || enb.is_none())
            && let Some(Ok(ie)) = ies.next_where(|id| UE_IDS.contains(&id))
        {
            let (first, second) = match ie.id() {
                // The two IEs have one type.
                ie::MME_UE_S1AP_ID::ID | ie::SourceMME_UE_S1AP_ID::ID => {
                    let id = ie.decode::<ie::MME_UE_S1AP_ID>("").ok();
                    (Some(id.map(|id| id.0)), None)
                }
                ie::eNB_UE_S1AP_ID::ID => {
                    let id = ie.decode::<ie::eNB_UE_S1AP_ID>("").ok();
                    (None, Some(id.map(|id| id.0)))
                }
                _ => match ie.decode::<ie::UE_S1AP_IDs>("") {
                    Ok(UES1APIDs::uE_S1AP_ID_pair(pair)) => (
                        Some(Some(pair.mme_ue_s1ap_id.0)),
                        Some(Some(pair.enb_ue_s1ap_id.0)),
                    ),
                    Ok(UES1APIDs::mME_UE_S1AP_ID(id)) => (Some(Some(id.0)), None),
                    _ => (None, None),
                },
            };
            mme = mme.or(first);
            enb = enb.or(second);
        }
        UeIds {
            mme: mme.flatten(),
            enb: enb.flatten(),
        }
    }

    /// Returns whether this PDU uses UE-associated signalling (TS 36.413 §8).
    ///
    /// The procedure decides. An ERROR INDICATION is UE-associated if it names a UE. An
    /// unknown procedure and a private message are not UE-associated.
    pub fn is_ue_associated(&self) -> bool {
        let set = S1ap::object_set(self.direction(), self.procedure_code());
        let ies = set.and_then(|set| set.ies).unwrap_or_default();
        // Each message of UE-associated signalling has a mandatory identifier of the UE. That of
        // an ERROR INDICATION is optional, and the other messages have none.
        ies.iter().any(|(id, _, presence)| {
            UE_IDS.contains(id)
                && (*presence == Presence::Mandatory || self.ue_ids() != UeIds::default())
        })
    }

    /// Returns the SCTP stream to send this PDU on (TS 36.412 §7).
    ///
    /// Stream 0 carries the signalling that is not UE-associated. A UE has one of the other
    /// streams. Pass the node that sends the PDU, because a node picks the stream by the
    /// identifier that it assigned itself. All PDUs with this identifier go on the same stream.
    ///
    /// A PDU without the identifier of its sender takes the stream of the other identifier,
    /// which can differ from the stream of the UE. Put both identifiers in an ERROR INDICATION
    /// for a UE, as TS 36.413 §8.7.2.2 requires.
    ///
    /// `outbound_streams` is the number of streams that the association has in the direction
    /// of the peer.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorKind::Argument`] if this PDU is UE-associated and `outbound_streams` is
    /// less than 2. Such an association cannot carry the signalling of a UE.
    ///
    /// # Examples
    ///
    /// ```
    /// use oxirush_s1ap::{Sender, build_s1ap, s1ap::*};
    ///
    /// // The MME does not have an identifier for this UE yet
    /// let first = build_s1ap!(InitialUEMessage, eNB_UE_S1AP_ID(7), NAS_PDU(vec![0]))?;
    /// let later = build_s1ap!(UplinkNASTransport,
    ///     MME_UE_S1AP_ID(42),
    ///     eNB_UE_S1AP_ID(7),
    ///     NAS_PDU(vec![0]),
    /// )?;
    /// assert_eq!(first.stream(Sender::Enb, 10)?, 8);
    /// assert_eq!(later.stream(Sender::Enb, 10)?, 8);
    ///
    /// let setup = build_s1ap!(S1SetupRequest,)?;
    /// assert_eq!(setup.stream(Sender::Enb, 10)?, 0);
    /// # Ok::<(), oxirush_s1ap::Error>(())
    /// ```
    pub fn stream(&self, sender: Sender, outbound_streams: u16) -> Result<u16, Error> {
        if !self.is_ue_associated() {
            return Ok(0);
        }
        if outbound_streams < 2 {
            return Err(Error::new(
                ErrorKind::Argument,
                format!(
                    "invalid number of streams: expected 2 or more for the signalling of a UE, \
                     found {outbound_streams}"
                ),
            ));
        }
        let ids = self.ue_ids();
        let (mme, enb) = (ids.mme.map(u64::from), ids.enb.map(u64::from));
        // A HANDOVER FAILURE names only the identifier of the other node.
        let id = match sender {
            Sender::Mme => mme.or(enb),
            Sender::Enb => enb.or(mme),
        };
        let others = u64::from(outbound_streams - 1);
        Ok(1 + (id.unwrap_or(0) % others) as u16)
    }
}
