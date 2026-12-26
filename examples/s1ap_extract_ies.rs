//! Demonstrate `extract_s1ap_ies!` across representative S1AP procedures.
//!
//! The three sections decode complete S1AP PDUs and extract required/optional
//! IEs, custom expressions, nested handover choices, and an EPS NAS PDU carried
//! inside the Initial Context Setup E-RAB list.

mod common;

use oxirush_s1ap::helpers::ue_security_capabilities;
use oxirush_s1ap::identity::Plmn;
use oxirush_s1ap::s1ap::*;
use oxirush_s1ap::{Error, build_s1ap, extract_s1ap_ies, ie};

// ── 1. Simple extraction: required IDs + optional cause ────────────────────

fn handle_release_request(pdu: &S1APPDU<'_>) -> Result<Vec<String>, Error> {
    // The message of the PDU, as its type: another message is an error.
    let msg: UEContextReleaseRequest = pdu.decode_value()?;

    // A `req` field whose IE is absent is an error of the kind `MissingIe`.
    // An `opt` field is an Option<T>, `None` when its IE is absent.
    // An IE that is there and does not decode is an error for both.
    // Without `=> expr`, extraction defaults to `.0` (newtype unwrap).
    extract_s1ap_ies!(&msg, UEContextReleaseRequest,
        req mme_id: u32 = MME_UE_S1AP_ID(id),
        req enb_id: u32 = eNB_UE_S1AP_ID(id),
        opt cause: String = Cause(c) => format!("{c:?}"),
    );

    let mut result = vec![
        format!("MME-UE-S1AP-ID: {mme_id}"),
        format!("eNB-UE-S1AP-ID: {enb_id}"),
    ];
    if let Some(cause) = cause {
        result.push(format!("Cause: {cause}"));
    }
    Ok(result)
}

// ── 2. Complex extraction: handover with pattern matching ──────────────────

fn handle_handover_required(pdu: &S1APPDU<'_>) -> Result<Vec<String>, Error> {
    let msg: HandoverRequired = pdu.decode_value()?;

    // Demonstrates concrete ENUMERATED values, a nested TargetID CHOICE,
    // transparent-container lengths, and custom extraction expressions.
    extract_s1ap_ies!(&msg, HandoverRequired,
        req mme_id: u32 = MME_UE_S1AP_ID(id),
        req enb_id: u32 = eNB_UE_S1AP_ID(id),

        req ho_type: HandoverType = HandoverType(value),
        opt cause_str: String = Cause(cause) => format!("{cause:?}"),

        req target: String = TargetID(target_value) => match target_value {
            TargetID::targeteNB_ID(value) => {
                match Plmn::try_from(value.global_enb_id.plmn_identity) {
                    Ok(plmn) => format!("target eNB in PLMN {plmn}"),
                    Err(_) => "target eNB without a PLMN identity".to_string(),
                }
            },
            _ => "non-eNB target".to_string(),
        },

        req container_len: usize =
            Source_ToTarget_TransparentContainer(container) => container.0.len(),
    );

    Ok(vec![
        format!("MME-UE-S1AP-ID: {mme_id}"),
        format!("eNB-UE-S1AP-ID: {enb_id}"),
        format!("HandoverType: {ho_type:?}"),
        format!("Cause: {cause_str:?}"),
        format!("Target: {target:?}"),
        format!("S2T container bytes: {container_len:?}"),
    ])
}

// ── 3. InitialContextSetupRequest: many IEs + nested EPS bearer ────────────

fn handle_initial_context_setup(pdu: &S1APPDU<'_>) -> Result<Vec<String>, Error> {
    let msg: InitialContextSetupRequest = pdu.decode_value()?;

    extract_s1ap_ies!(&msg, InitialContextSetupRequest,
        req mme_id: u32 = MME_UE_S1AP_ID(id),
        req enb_id: u32 = eNB_UE_S1AP_ID(id),

        req ambr_dl: u64 = uEaggregateMaximumBitrate(ambr) =>
            ambr.ue_aggregate_maximum_bit_rate_dl.0,
    );

    let mut bearers = msg.items::<ie::E_RABToBeSetupListCtxtSUReq>();
    let bearer = bearers.next().expect("the fixture requests one bearer")?;
    assert!(bearers.next().is_none());
    let nas = bearer
        .nas_pdu
        .expect("the fixture carries an ATTACH ACCEPT");

    Ok(vec![
        format!("MME-UE-S1AP-ID: {mme_id}"),
        format!("eNB-UE-S1AP-ID: {enb_id}"),
        format!("E-RAB ID: {}", bearer.e_rab_id.0),
        format!("EPS NAS PDU: {} bytes", nas.0.len()),
        format!("DL AMBR: {ambr_dl:?} bps"),
    ])
}

fn main() -> Result<(), Error> {
    // ── Build test PDUs ─────────────────────────────────────────────────────

    // 1. UEContextReleaseRequest
    let release_pdu = build_s1ap!(IGNORE UEContextReleaseRequest,
        REJECT MME_UE_S1AP_ID(42u32),
        REJECT eNB_UE_S1AP_ID(7u32),
        IGNORE Cause(Cause::radioNetwork(CauseRadioNetwork::user_inactivity)),
    )?;

    // 2. HandoverRequired
    let cause = Cause::radioNetwork(CauseRadioNetwork::handover_desirable_for_radio_reason);
    let (target, container) = common::handover_target()?;
    let handover_pdu = build_s1ap!(REJECT HandoverRequired,
        REJECT MME_UE_S1AP_ID(100u32),
        REJECT eNB_UE_S1AP_ID(50u32),

        REJECT HandoverType(HandoverType::intralte),
        IGNORE Cause(cause),
        REJECT TargetID(target),

        REJECT Source_ToTarget_TransparentContainer(container),
    )?;

    // 3. InitialContextSetupRequest. The NAS PDU is nested in its E-RAB item,
    // as specified by TS 36.413 rather than as a top-level message IE.
    let bit_rate = UEAggregateMaximumBitrate {
        ue_aggregate_maximum_bit_rate_dl: BitRate(1_000_000_000),
        ue_aggregate_maximum_bit_rate_ul: BitRate(500_000_000),
        ie_extensions: None,
    };
    let erabs = common::bearers()?;
    let ics_pdu = build_s1ap!(REJECT InitialContextSetupRequest,
        REJECT MME_UE_S1AP_ID(200u32),
        REJECT eNB_UE_S1AP_ID(10u32),

        REJECT uEaggregateMaximumBitrate(bit_rate),
        REJECT E_RABToBeSetupListCtxtSUReq(erabs),

        REJECT UESecurityCapabilities(ue_security_capabilities(&[0xe0, 0xe0])),
        REJECT SecurityKey([0u8; 32]), // Placeholder for this codec example.
    )?;

    // Encode → decode round-trip, then extract.
    type Handler = fn(&S1APPDU<'_>) -> Result<Vec<String>, Error>;
    let cases: [(&str, &S1APPDU<'_>, Handler); 3] = [
        (
            "UEContextReleaseRequest",
            &release_pdu,
            handle_release_request,
        ),
        ("HandoverRequired", &handover_pdu, handle_handover_required),
        (
            "InitialContextSetupRequest",
            &ics_pdu,
            handle_initial_context_setup,
        ),
    ];

    for (name, pdu, handler) in cases {
        let bytes = pdu.encode()?;
        let decoded = S1APPDU::decode(&bytes)?;

        println!("=== {name} ({decoded}) ===");
        assert!(decoded.check()?.is_empty(), "{decoded}");
        for line in handler(&decoded)? {
            println!("  {line}");
        }
        println!();
    }

    // The `s1ap_decode_manually` example reads the IEs of a message by hand, which is
    // what `extract_s1ap_ies!` does for each field.
    Ok(())
}
