//! Distinguish invalid encodings, unknown additions and out-of-order extensions.

use oxirush_s1ap::{Criticality::Ignore, Deviation, Error, build_s1ap, s1ap::*};

const UNKNOWN: u16 = 65000;

fn checked(pdu: &S1APPDU<'_>) -> Result<Vec<Deviation>, Error> {
    let wire = pdu.encode()?;
    let decoded = S1APPDU::decode(&wire)?;
    assert!(decoded.check_structure()?.is_empty());
    decoded.check()
}

/// Packet loss rates are known extensions of the QoS parameters inside an E-RAB item.
fn modify(fields: &[(u16, &[u8])]) -> Result<S1APPDU<'static>, Error> {
    let extensions = fields
        .iter()
        .map(|&(id, value)| ProtocolExtensionField {
            id: ProtocolExtensionID(id),
            criticality: Ignore,
            extension_value: value.to_vec().into(),
        })
        .collect();
    let item = ERABToBeModifiedItemBearerModReq {
        e_rab_id: ERABID(5),
        e_rab_level_qos_parameters: ERABLevelQoSParameters {
            qci: QCI(9),
            allocation_retention_priority: AllocationAndRetentionPriority {
                priority_level: PriorityLevel(8),
                pre_emption_capability: PreEmptionCapability::shall_not_trigger_pre_emption,
                pre_emption_vulnerability: PreEmptionVulnerability::not_pre_emptable,
                ie_extensions: None,
            },
            gbr_qos_information: None,
            ie_extensions: Some(ProtocolExtensionContainer(extensions)),
        },
        nas_pdu: NASPDU::from(vec![0]),
        ie_extensions: None,
    };
    let list = ERABToBeModifiedListBearerModReq::from_items([item])?;
    build_s1ap!(
        ERABModifyRequest,
        MME_UE_S1AP_ID(1),
        eNB_UE_S1AP_ID(7),
        E_RABToBeModifiedListBearerModReq(list),
    )
}

#[test]
fn packet_loss_extensions_follow_the_order_of_their_object_set() -> Result<(), Error> {
    let down = (273, &[0, 1][..]);
    let up = (274, &[0, 2][..]);
    assert!(checked(&modify(&[down, up])?)?.is_empty());
    let foreign = checked(&modify(&[down, (UNKNOWN, &[0]), up])?)?;
    assert_eq!(foreign.len(), 1);
    assert_eq!(foreign[0].ie(), Some((UNKNOWN, Ignore)));
    assert_eq!(oxirush_s1ap::answer(&foreign), None);

    let reversed = checked(&modify(&[up, down])?)?;
    assert_eq!(
        oxirush_s1ap::answer(&reversed),
        Some((
            CauseProtocol::abstract_syntax_error_falsely_constructed_message,
            true
        )),
    );
    let [Deviation::InList { item, .. }] = reversed.as_slice() else {
        panic!("missing E-RAB list location");
    };
    let Deviation::InExtensions {
        extended,
        extension,
        ..
    } = item.as_ref()
    else {
        panic!("missing extension location");
    };
    assert_eq!(*extended, "E-RABLevelQoSParameters");
    assert!(matches!(
        extension.as_ref(),
        Deviation::OutOfOrder {
            id: 273,
            after: 274,
            ..
        }
    ));
    Ok(())
}

#[test]
fn an_invalid_packet_loss_rate_is_a_transfer_syntax_error() -> Result<(), Error> {
    // Packet-LossRate is INTEGER (0..1000). The first value is truncated, the second is 1001.
    for value in [&[0][..], &[0x03, 0xe9]] {
        let deviations = checked(&modify(&[(273, value)])?)?;
        assert_eq!(deviations.len(), 1);
        assert_eq!(deviations[0].ie().map(|(id, _)| id), Some(273));
        assert_eq!(
            oxirush_s1ap::answer(&deviations),
            Some((CauseProtocol::transfer_syntax_error, true))
        );
    }
    Ok(())
}

/// TS 36.413 §§10.2–10.3 distinguish an invalid root index from a later addition.
#[test]
fn time_to_wait_distinguishes_a_spare_root_index_from_an_extension() -> Result<(), Error> {
    use oxirush_s1ap::{answer, ie};

    let mut pdu = build_s1ap!(
        S1SetupFailure,
        Cause(Cause::misc(CauseMisc::unknown_PLMN)),
        TimeToWait(TimeToWait::v60s),
    )?;
    let mut fields = pdu.protocol_ies()?.into_owned();
    assert_eq!(fields.0[1].value.as_ref(), &[0x50]);
    assert!(pdu.check()?.is_empty());
    assert_eq!(pdu.ie::<ie::TimeToWait>().unwrap()?.seconds(), 60);

    fields.0[1].value = vec![0x80].into();
    pdu.set_protocol_ies(fields.clone())?;
    let later = pdu.check()?;
    assert!(matches!(
        &later[..],
        [Deviation::OutsideRoot { id: 65, .. }]
    ));
    assert_eq!(answer(&later), None);

    fields.0[1].value = vec![0x60].into();
    pdu.set_protocol_ies(fields)?;
    let spare = pdu.check()?;
    assert!(matches!(
        &spare[..],
        [Deviation::UndecodableIe { id: 65, .. }]
    ));
    assert_eq!(
        answer(&spare),
        Some((CauseProtocol::transfer_syntax_error, true))
    );
    assert!(pdu.check_structure()?.is_empty());
    Ok(())
}
