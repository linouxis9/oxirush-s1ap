//! Build S1AP PDUs with `build_s1ap!` and an individual IE with `Ie::field`.

mod common;

use oxirush_s1ap::helpers::*;
use oxirush_s1ap::s1ap::*;
use oxirush_s1ap::{Error, Ie, build_s1ap, ie};

fn main() -> Result<(), Error> {
    // ── 1. Simple: InitialContextSetupResponse ─────────────────────────────

    let mme_ue_id: u32 = 1;
    let enb_ue_id: u32 = 0;

    // The message, after the criticality of the PDU where it is not that of
    // its procedure, then each IE with its criticality.
    let pdu = build_s1ap!(REJECT InitialContextSetupResponse,
        IGNORE MME_UE_S1AP_ID(mme_ue_id),
        IGNORE eNB_UE_S1AP_ID(enb_ue_id),
        IGNORE E_RABSetupListCtxtSURes(erab_setup_list()),
    )?;

    println!("=== 1. InitialContextSetupResponse ===");
    print_and_encode(&pdu)?;

    // ── 2. UEContextReleaseRequest with Cause ──────────────────────────────

    let pdu = build_s1ap!(IGNORE UEContextReleaseRequest,
        REJECT MME_UE_S1AP_ID(mme_ue_id),
        REJECT eNB_UE_S1AP_ID(enb_ue_id),
        IGNORE Cause(Cause::radioNetwork(CauseRadioNetwork::user_inactivity)),
    )?;

    println!("\n=== 2. UEContextReleaseRequest ===");
    print_and_encode(&pdu)?;

    // The protected NAS message belongs to the bearer. The security key here
    // is a placeholder for this codec example.
    let network = plmn("208", "93")?;
    let erabs = common::bearers()?;
    let bit_rate = UEAggregateMaximumBitrate {
        ue_aggregate_maximum_bit_rate_dl: BitRate(1_000_000_000),
        ue_aggregate_maximum_bit_rate_ul: BitRate(500_000_000),
        ie_extensions: None,
    };

    let pdu = build_s1ap!(REJECT InitialContextSetupRequest,
        // The UE, on each side of the interface
        REJECT MME_UE_S1AP_ID(mme_ue_id),
        REJECT eNB_UE_S1AP_ID(enb_ue_id),

        // Its bit rate and its bearers
        REJECT uEaggregateMaximumBitrate(bit_rate),
        REJECT E_RABToBeSetupListCtxtSUReq(erabs),

        // Its security capabilities and its key
        REJECT UESecurityCapabilities(ue_security_capabilities(&[0xe0, 0xe0])),
        REJECT SecurityKey([0u8; 32]),

        // Its MME
        IGNORE GUMMEI_ID(gummei(network, 1, 1)),
    )?;

    println!("\n=== 3. InitialContextSetupRequest (complex) ===");
    print_and_encode(&pdu)?;

    // ── 4. Handover: procedure name differs from message name ──────────────
    //
    // HandoverPreparation procedure → HandoverRequired message. The target eNB
    // identity is mandatory in S1AP, and the transparent container uses the
    // ASN.1-derived underscore spelling accepted by the macro.

    let (target, container) = common::handover_target()?;
    let cause = Cause::radioNetwork(CauseRadioNetwork::handover_desirable_for_radio_reason);

    let pdu = build_s1ap!(REJECT HandoverRequired,
        REJECT MME_UE_S1AP_ID(mme_ue_id),
        REJECT eNB_UE_S1AP_ID(enb_ue_id),

        // The kind of handover, its cause and its target
        REJECT HandoverType(HandoverType::intralte),
        IGNORE Cause(cause),
        REJECT TargetID(target),

        // The container that goes to the target
        REJECT Source_ToTarget_TransparentContainer(container),
    )?;

    println!("\n=== 4. HandoverRequired (procedure=HandoverPreparation) ===");
    print_and_encode(&pdu)?;

    // ── 5. SuccessfulOutcome + UnsuccessfulOutcome ─────────────────────────

    let response = TargeteNBToSourceeNBTransparentContainer {
        rrc_container: RRCContainer(vec![3, 4].into()),
        ie_extensions: None,
    };
    let pdu = build_s1ap!(REJECT HandoverRequestAcknowledge,
        IGNORE MME_UE_S1AP_ID(mme_ue_id),
        IGNORE eNB_UE_S1AP_ID(enb_ue_id),

        IGNORE E_RABAdmittedList(erab_admitted_list()),
        REJECT Target_ToSource_TransparentContainer(oxirush_s1ap::encode(&response)?),
    )?;

    println!("\n=== 5. HandoverRequestAcknowledge (SuccessfulOutcome) ===");
    print_and_encode(&pdu)?;

    let pdu = build_s1ap!(REJECT S1SetupFailure,
        IGNORE Cause(Cause::misc(CauseMisc::unknown_PLMN)),
    )?;

    println!("\n=== 6. S1SetupFailure (UnsuccessfulOutcome) ===");
    print_and_encode(&pdu)?;

    // ── 7. Ie::field for an IE built apart ──────────────────

    let cause_ie = ie::Cause::field(
        Criticality::Ignore,
        Cause::radioNetwork(CauseRadioNetwork::user_inactivity),
    )?;

    println!("\n=== 7. Single IE (via Ie::field) ===");
    println!(
        "IE ID: {}, Criticality: {:?}",
        cause_ie.id.0, cause_ie.criticality
    );

    Ok(())
}

fn erab_setup_list() -> ERABSetupListCtxtSURes<'static> {
    let item = ERABSetupItemCtxtSURes {
        e_rab_id: ERABID(5),
        transport_layer_address: TransportLayerAddress([10, 0, 0, 2].into()),
        gtp_teid: GTPTEID::from([0, 0, 0, 2]),
        ie_extensions: None,
    };

    // An item of the list is an IE itself, alone in its container.
    ERABSetupListCtxtSURes(vec![ProtocolIEField {
        id: ID_E_RABSETUP_ITEM_CTXT_SURES,
        criticality: Criticality::Ignore,
        value: oxirush_s1ap::encode(&item)
            .expect("encode E-RAB setup item")
            .into(),
    }])
}

fn erab_admitted_list() -> ERABAdmittedList<'static> {
    let item = ERABAdmittedItem {
        e_rab_id: ERABID(5),
        transport_layer_address: TransportLayerAddress([10, 0, 0, 3].into()),
        gtp_teid: GTPTEID::from([0, 0, 0, 3]),
        dl_transport_layer_address: None,
        dl_gtp_teid: None,
        ul_transport_layer_address: None,
        ul_gtp_teid: None,
        ie_extensions: None,
    };

    ERABAdmittedList(vec![ProtocolIEField {
        id: ID_E_RABADMITTED_ITEM,
        criticality: Criticality::Ignore,
        value: oxirush_s1ap::encode(&item)
            .expect("encode admitted E-RAB item")
            .into(),
    }])
}

fn print_and_encode(pdu: &S1APPDU<'_>) -> Result<(), Error> {
    assert!(pdu.check()?.is_empty(), "{pdu}");
    println!("{pdu}");
    println!(
        "  message: {:?}  direction: {}  code: {}",
        pdu.kind(),
        pdu.direction(),
        pdu.procedure_code()
    );

    let bytes = pdu.encode()?;
    // A PDU can contain security keys. Avoid printing the encoded bytes.
    println!("  APER length: {} bytes", bytes.len());
    Ok(())
}
