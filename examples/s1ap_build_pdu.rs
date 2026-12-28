//! Build and check S1AP messages and construct a standalone IE.
//!
//! See `s1ap_decode_manually` for an example without macros.

mod common;

use std::error::Error;
use std::net::Ipv4Addr;

use oxirush_s1ap::s1ap::*;
use oxirush_s1ap::{Ie, build_s1ap, encode, ie};

fn main() -> Result<(), Box<dyn Error>> {
    let mme_ue_id: u32 = 1;
    let enb_ue_id: u32 = 0;

    // The macro uses the criticalities from TS 36.413.
    let bearer =
        ERABSetupItemCtxtSURes::new(ERABID(5), Ipv4Addr::new(10, 0, 0, 2), GTPTEID::from(2));
    let pdu = build_s1ap!(
        InitialContextSetupResponse,
        MME_UE_S1AP_ID(mme_ue_id),
        eNB_UE_S1AP_ID(enb_ue_id),
        E_RABSetupListCtxtSURes(ERABSetupListCtxtSURes::from_items([bearer])?),
    )?;

    print_and_encode(&pdu)?;

    let pdu = build_s1ap!(
        UEContextReleaseRequest,
        MME_UE_S1AP_ID(mme_ue_id),
        eNB_UE_S1AP_ID(enb_ue_id),
        Cause(CauseRadioNetwork::user_inactivity),
    )?;

    print_and_encode(&pdu)?;

    print_and_encode(&common::context_request(mme_ue_id, enb_ue_id)?)?;
    print_and_encode(&common::handover_required(mme_ue_id, enb_ue_id)?)?;

    // The target eNB supplies the RRC container. These bytes are a placeholder.
    let to_source = TargeteNBToSourceeNBTransparentContainer::new(vec![3, 4]);
    let bearer = ERABAdmittedItem::new(ERABID(5), Ipv4Addr::new(10, 0, 0, 3), GTPTEID::from(3));
    let pdu = build_s1ap!(
        HandoverRequestAcknowledge,
        MME_UE_S1AP_ID(mme_ue_id),
        eNB_UE_S1AP_ID(enb_ue_id),
        E_RABAdmittedList(ERABAdmittedList::from_items([bearer])?),
        Target_ToSource_TransparentContainer(encode(&to_source)?),
    )?;

    print_and_encode(&pdu)?;

    let pdu = build_s1ap!(S1SetupFailure, Cause(CauseMisc::unknown_PLMN))?;

    print_and_encode(&pdu)?;

    // Construct one IE independently of the message.
    let cause_ie = ie::Cause::field(
        Criticality::Ignore,
        Cause::radioNetwork(CauseRadioNetwork::user_inactivity),
    )?;

    println!(
        "IE ID: {}, Criticality: {:?}",
        cause_ie.id.0, cause_ie.criticality
    );

    Ok(())
}

fn print_and_encode(pdu: &S1APPDU<'_>) -> Result<(), Box<dyn Error>> {
    let bytes = pdu.encode()?;
    let decoded = S1APPDU::decode(&bytes)?;
    assert_eq!(decoded.kind(), pdu.kind());
    assert!(decoded.check()?.is_empty());
    // Encoded PDUs can contain keys. Print only the message summary and its length.
    println!("{decoded}, {} bytes", bytes.len());
    Ok(())
}
