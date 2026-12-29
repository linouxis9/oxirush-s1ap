//! Inputs shared by the construction and extraction examples.

use std::error::Error;
use std::net::Ipv4Addr;

use oxirush_s1ap::helpers::{eutran_cgi, global_enb_id};
use oxirush_s1ap::identity::{Gummei, Plmn};
use oxirush_s1ap::s1ap::*;
use oxirush_s1ap::{build_s1ap, encode};

pub fn context_request(mme_ue_id: u32, enb_ue_id: u32) -> Result<S1APPDU<'static>, Box<dyn Error>> {
    use oxirush_s1ap::helpers::ue_security_capabilities;

    let network = Plmn::new("208", "93")?;
    let bit_rate = UEAggregateMaximumBitrate {
        ue_aggregate_maximum_bit_rate_dl: BitRate(1_000_000_000),
        ue_aggregate_maximum_bit_rate_ul: BitRate(500_000_000),
        ie_extensions: None,
    };

    Ok(build_s1ap!(
        InitialContextSetupRequest,
        // The UE, on each side of the interface
        MME_UE_S1AP_ID(mme_ue_id),
        eNB_UE_S1AP_ID(enb_ue_id),
        // Its bit rate and its bearers
        uEaggregateMaximumBitrate(bit_rate),
        E_RABToBeSetupListCtxtSUReq(ERABToBeSetupListCtxtSUReq::from_items([bearer()?])?),
        // Its security capabilities, and a placeholder for its key
        UESecurityCapabilities(ue_security_capabilities(&[0xe0, 0xe0])),
        SecurityKey([0; 32]),
        // Its MME
        GUMMEI_ID(Gummei::new(network, 1, 1)),
    )?)
}

/// A handover within LTE. The RRC payload is a placeholder for the radio protocol.
pub fn handover_required(
    mme_ue_id: u32,
    enb_ue_id: u32,
) -> Result<S1APPDU<'static>, Box<dyn Error>> {
    let network = Plmn::new("208", "93")?;
    let source = global_enb_id(network, 0x12344, 20)?;
    let target = global_enb_id(network, 0x12345, 20)?;
    // The UE stayed in this cell for one minute.
    let last = LastVisitedEUTRANCellInformation::new(
        eutran_cgi(network, &source.enb_id, 1)?,
        CellType::new(CellSize::large),
        60,
    );
    let to_target = SourceeNBToTargeteNBTransparentContainer::new(
        vec![1, 2],
        eutran_cgi(network, &target.enb_id, 1)?,
        [last.into()],
    );

    Ok(build_s1ap!(
        HandoverRequired,
        MME_UE_S1AP_ID(mme_ue_id),
        eNB_UE_S1AP_ID(enb_ue_id),
        // The kind of handover, its cause and its target
        HandoverType(HandoverType::intralte),
        Cause(CauseRadioNetwork::handover_desirable_for_radio_reason),
        TargetID(TargeteNBID::new(target, TAI::new(network, 1))),
        // The container that goes to the target
        Source_ToTarget_TransparentContainer(encode(&to_target)?),
    )?)
}

// The protected NAS message of the bearer is an ATTACH ACCEPT for the bearer 5.
fn bearer() -> Result<ERABToBeSetupItemCtxtSUReq<'static>, Box<dyn Error>> {
    let nas = hex::decode(
        "27c90952d500deb5e3760a28f0eb1367191ed6608ca313644c686023d0b4d64b645aa108a8134e4a",
    )?;
    let priority = AllocationAndRetentionPriority::new(
        15,
        PreEmptionCapability::shall_not_trigger_pre_emption,
        PreEmptionVulnerability::not_pre_emptable,
    );
    let qos = ERABLevelQoSParameters::new(9, priority);
    let address = Ipv4Addr::new(10, 0, 0, 1);
    Ok(ERABToBeSetupItemCtxtSUReq {
        nas_pdu: Some(nas.into()),
        ..ERABToBeSetupItemCtxtSUReq::new(ERABID(5), qos, address, GTPTEID::from(1))
    })
}
