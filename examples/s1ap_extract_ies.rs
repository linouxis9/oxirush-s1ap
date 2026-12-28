//! Read a UE release request, a handover and the bearers in an initial context.
//!
//! The request builders in `common` supply synthetic messages.

mod common;

use std::error::Error;

use oxirush_s1ap::identity::Plmn;
use oxirush_s1ap::s1ap::*;
use oxirush_s1ap::{build_s1ap, decode, extract_s1ap_ies, ie};

fn read_release(pdu: &S1APPDU<'_>) -> Result<(), Box<dyn Error>> {
    // Read the two identifiers directly into Rust integers.
    extract_s1ap_ies!(pdu, UEContextReleaseRequest,
        req mme_id: u32 = MME_UE_S1AP_ID(id),
        req enb_id: u32 = eNB_UE_S1AP_ID(id),
        req cause: Cause = Cause(cause),
    );
    assert_eq!((mme_id, enb_id), (42, 7));
    assert_eq!(
        cause,
        Cause::radioNetwork(CauseRadioNetwork::user_inactivity)
    );
    println!("UE {mme_id} at the MME, {enb_id} at the eNB. Cause {cause:?}");
    Ok(())
}

fn read_handover(pdu: &S1APPDU<'_>) -> Result<(), Box<dyn Error>> {
    // A decoded message also supports the macro.
    let message: HandoverRequired = pdu.decode_value()?;
    extract_s1ap_ies!(&message, HandoverRequired,
        req kind: HandoverType = HandoverType(kind),
        req target: TargetID = TargetID(target),
        req container: SourceToTargetTransparentContainer = Source_ToTarget_TransparentContainer(value),
    );

    assert_eq!(kind, HandoverType::intralte);
    let TargetID::targeteNB_ID(node) = target else {
        return Err("expected a target eNB".into());
    };
    let network = Plmn::try_from(node.global_enb_id.plmn_identity)?;
    let info: SourceeNBToTargeteNBTransparentContainer = decode(&container.0)?;
    assert_eq!(info.ue_history_information.0.len(), 1);
    println!(
        "Target eNB in PLMN {network}, target cell {:?}",
        info.target_cell_id
    );
    Ok(())
}

fn read_bearers(pdu: &S1APPDU<'_>) -> Result<(), Box<dyn Error>> {
    extract_s1ap_ies!(pdu, InitialContextSetupRequest,
        opt rate: u64 = uEaggregateMaximumBitrate(rate) => rate.ue_aggregate_maximum_bit_rate_dl.0,
    );
    if let Some(rate) = rate {
        println!("Downlink UE AMBR {rate} bit/s");
    }
    for bearer in pdu.items::<ie::E_RABToBeSetupListCtxtSUReq>() {
        let bearer = bearer?;
        println!("Bearer {}, TEID {}", bearer.e_rab_id.0, bearer.gtp_teid);
        if let Some(nas) = bearer.nas_pdu {
            println!("NAS PDU of {} octets", nas.0.len());
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let release = build_s1ap!(
        UEContextReleaseRequest,
        MME_UE_S1AP_ID(42),
        eNB_UE_S1AP_ID(7),
        Cause(CauseRadioNetwork::user_inactivity),
    )?;
    for pdu in [
        release,
        common::handover_required(100, 50)?,
        common::context_request(200, 10)?,
    ] {
        let wire = pdu.encode()?;
        let decoded = S1APPDU::decode(&wire)?;
        assert!(decoded.check()?.is_empty());
        match decoded.kind() {
            S1apPduKind::UEContextReleaseRequest => read_release(&decoded)?,
            S1apPduKind::HandoverRequired => read_handover(&decoded)?,
            S1apPduKind::InitialContextSetupRequest => read_bearers(&decoded)?,
            kind => return Err(format!("unexpected message {kind:?}").into()),
        }
    }
    Ok(())
}
