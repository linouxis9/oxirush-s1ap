//! Inputs shared by the construction and extraction examples.

use oxirush_s1ap::helpers::{eutran_cgi, plmn, tai};
use oxirush_s1ap::s1ap::*;
use oxirush_s1ap::{Bits, Error, Ie, encode, ie};

/// The NAS receiver test `protected_attach_accept_keeps_the_inner_message` in
/// oxirush-nas verifies this protected ATTACH ACCEPT for bearer 5.
pub fn bearers() -> Result<ERABToBeSetupListCtxtSUReq<'static>, Error> {
    let nas = hex::decode(
        "27c90952d500deb5e3760a28f0eb1367191ed6608ca313644c686023d0b4d64b645aa108a8134e4a",
    )
    .expect("valid NAS fixture");
    let qos = ERABLevelQoSParameters {
        qci: QCI(9),
        allocation_retention_priority: AllocationAndRetentionPriority {
            priority_level: PriorityLevel(15),
            pre_emption_capability: PreEmptionCapability::shall_not_trigger_pre_emption,
            pre_emption_vulnerability: PreEmptionVulnerability::not_pre_emptable,
            ie_extensions: None,
        },
        gbr_qos_information: None,
        ie_extensions: None,
    };

    let item = ERABToBeSetupItemCtxtSUReq {
        e_rab_id: ERABID(5),
        e_rab_level_qos_parameters: qos,
        transport_layer_address: TransportLayerAddress([10, 0, 0, 1].into()),
        gtp_teid: GTPTEID::from([0, 0, 0, 1]),
        nas_pdu: Some(NASPDU::from(nas)),
        ie_extensions: None,
    };

    let field = ie::E_RABToBeSetupItemCtxtSUReq::field(Criticality::Reject, item)?;
    Ok(ERABToBeSetupListCtxtSUReq(vec![field]))
}

/// Build the target identity and the container for a handover within LTE.
/// The RRC payload is a placeholder for the radio protocol.
pub fn handover_target() -> Result<(TargetID, Vec<u8>), Error> {
    let network = plmn("208", "93")?;
    let source = ENBID::macroENB_ID(Bits::new(0x12344, 20)?);
    let target = ENBID::macroENB_ID(Bits::new(0x12345, 20)?);
    let last = LastVisitedEUTRANCellInformation {
        global_cell_id: eutran_cgi(network, &source, 1)?,
        cell_type: CellType {
            cell_size: CellSize::large,
            ie_extensions: None,
        },
        time_ue_stayed_in_cell: TimeUEStayedInCell(60),
        ie_extensions: None,
    };
    let container = SourceeNBToTargeteNBTransparentContainer {
        rrc_container: RRCContainer(vec![1, 2].into()),
        e_rab_information_list: None,
        target_cell_id: eutran_cgi(network, &target, 1)?,
        subscriber_profile_id_for_rfp: None,
        ue_history_information: UEHistoryInformation(vec![LastVisitedCellItem::e_UTRAN_Cell(last)]),
        ie_extensions: None,
    };
    let target = TargetID::targeteNB_ID(TargeteNBID {
        global_enb_id: GlobalENBID {
            plmn_identity: network,
            enb_id: target,
            ie_extensions: None,
        },
        selected_tai: tai(network, [0, 1]),
        ie_extensions: None,
    });
    Ok((target, encode(&container)?))
}
