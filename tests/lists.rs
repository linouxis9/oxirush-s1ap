//! Check each single-container item against the identifier and criticality assigned by its list.

use oxirush_s1ap::s1ap::*;
use oxirush_s1ap::{Criticality, Deviation, Error, ErrorKind, Ie, build_s1ap, ie};

/// What `checked` gives of a PDU without a deviation.
const NONE: [&str; 0] = [];

fn connection(id: u32) -> UEAssociatedLogicalS1ConnectionItem {
    UEAssociatedLogicalS1ConnectionItem {
        mme_ue_s1ap_id: None,
        enb_ue_s1ap_id: Some(ENBUES1APID(id)),
        ie_extensions: None,
    }
}

/// A RESET of these connections.
fn reset(
    connections: UEAssociatedLogicalS1ConnectionListRes<'_>,
) -> Result<S1APPDU<'static>, Error> {
    build_s1ap!(
        Reset,
        Cause(Cause::misc(CauseMisc::unspecified)),
        ResetType(ResetType::partOfS1_Interface(connections)),
    )
}

/// What `check()` of the PDU reports, which is the same after its octets are decoded.
fn checked(pdu: &S1APPDU<'_>) -> Vec<String> {
    let deviations = pdu.check().unwrap();
    let octets = pdu.encode().unwrap();
    assert_eq!(
        S1APPDU::decode(&octets).unwrap().check().unwrap(),
        deviations
    );
    deviations.iter().map(Deviation::to_string).collect()
}

/// TS 36.413, 9.3.3: the item is `reject` in a RESET and `ignore` in its acknowledgement.
#[test]
fn the_connections_of_a_reset_have_the_criticality_of_their_list() -> Result<(), Error> {
    let connections = [connection(7), connection(8)];
    let list = UEAssociatedLogicalS1ConnectionListRes::from_items(connections.clone())?;
    let request = reset(list.clone())?;
    assert_eq!(checked(&request), NONE);
    assert!(
        list.0
            .iter()
            .all(|ie| ie.criticality == Criticality::Reject)
    );
    let items: Result<Vec<_>, _> = list.items().collect();
    assert_eq!(items?, connections);

    let list = UEAssociatedLogicalS1ConnectionListResAck::from_items(connections)?;
    assert!(
        list.0
            .iter()
            .all(|ie| ie.criticality == Criticality::Ignore)
    );
    let acknowledgement = build_s1ap!(
        ResetAcknowledge,
        UE_associatedLogicalS1_ConnectionListResAck(list),
    )?;
    assert_eq!(checked(&acknowledgement), NONE);
    Ok(())
}

#[test]
fn check_reports_an_item_that_its_list_does_not_have() -> Result<(), Error> {
    let first =
        ie::UE_associatedLogicalS1_ConnectionItem::field(Criticality::Reject, connection(7))?;
    let wrong =
        ie::UE_associatedLogicalS1_ConnectionItem::field(Criticality::Ignore, connection(8))?;
    let other = ie::E_RABItem::field(
        Criticality::Ignore,
        ERABItem {
            e_rab_id: ERABID(5),
            cause: Cause::misc(CauseMisc::unspecified),
            ie_extensions: None,
        },
    )?;
    let list = UEAssociatedLogicalS1ConnectionListRes(vec![first, wrong, other]);
    assert_eq!(
        checked(&reset(list)?),
        [
            "in the UE-associatedLogicalS1-ConnectionListRes of ResetType (IE 92), at position \
             1: the criticality of UE-associatedLogicalS1-ConnectionItem (IE 91), at position \
             1, is ignore, and the list assigns it reject",
            "in the UE-associatedLogicalS1-ConnectionListRes of ResetType (IE 92), at position \
             1: E-RABItem (IE 35), at position 2, is not an IE of the list",
        ]
    );
    Ok(())
}

/// The list of an eNB STATUS TRANSFER is inside a value that is no list.
#[test]
fn check_reaches_a_list_inside_the_value_of_an_ie() -> Result<(), Error> {
    let count = COUNTvalue {
        pdcp_sn: PDCPSN(1),
        hfn: HFN(2),
        ie_extensions: None,
    };
    let bearer = BearersSubjectToStatusTransferItem {
        e_rab_id: ERABID(5),
        ul_count_value: count.clone(),
        dl_count_value: count,
        receive_statusof_ul_pdcp_sdus: None,
        ie_extensions: None,
    };
    let transfer = |list| {
        build_s1ap!(
            ENBStatusTransfer,
            MME_UE_S1AP_ID(1u32),
            eNB_UE_S1AP_ID(7u32),
            eNB_StatusTransfer_TransparentContainer(ENBStatusTransferTransparentContainer {
                bearers_subject_to_status_transfer_list: list,
                ie_extensions: None,
            }),
        )
    };
    let list = BearersSubjectToStatusTransferList::from_items([bearer.clone()])?;
    assert_eq!(checked(&transfer(list)?), NONE);
    let wrong = ie::Bearers_SubjectToStatusTransfer_Item::field(Criticality::Reject, bearer)?;
    let pdu = transfer(BearersSubjectToStatusTransferList(vec![wrong]))?;
    assert_eq!(
        checked(&pdu),
        ["in the Bearers-SubjectToStatusTransferList of \
             eNB-StatusTransfer-TransparentContainer (IE 90), at position 2: the criticality of \
             Bearers-SubjectToStatusTransfer-Item (IE 89), at position 0, is reject, and the \
             list assigns it ignore"]
    );
    Ok(())
}

/// The E-RABs of a report each have a list of their own.
#[test]
fn check_reaches_a_list_inside_the_item_of_a_list() -> Result<(), Error> {
    let usage = ERABUsageReportItem {
        start_timestamp: [0; 4],
        end_timestamp: [0; 4],
        usage_count_ul: 1,
        usage_count_dl: 2,
        ie_extensions: None,
    };
    let report = |list| {
        let bearer = SecondaryRATDataUsageReportItem {
            e_rab_id: ERABID(5),
            secondary_rat_type: SecondaryRATType::nR,
            e_rab_usage_report_list: list,
            ie_extensions: None,
        };
        build_s1ap!(
            SecondaryRATDataUsageReport,
            MME_UE_S1AP_ID(1u32),
            eNB_UE_S1AP_ID(7u32),
            SecondaryRATDataUsageReportList(SecondaryRATDataUsageReportList::from_items([bearer])?),
        )
    };
    let list = ERABUsageReportList::from_items([usage.clone()])?;
    assert_eq!(checked(&report(list)?), NONE);
    let wrong = ie::E_RABUsageReportItem::field(Criticality::Reject, usage)?;
    assert_eq!(
        checked(&report(ERABUsageReportList(vec![wrong]))?),
        [
            "in the SecondaryRATDataUsageReportList (IE 264), at position 2: in the \
             E-RABUsageReportList of SecondaryRATDataUsageReportItem (IE 265), at position 0: \
             the criticality of E-RABUsageReportItem (IE 267), at position 0, is reject, and \
             the list assigns it ignore"
        ]
    );
    Ok(())
}

/// TS 36.413, 10.3.4.2: an IE that is not comprehended is an error at the criticality
/// `reject`, and is passed over at `ignore`.
#[test]
fn an_unknown_item_fails_a_list_when_it_came_as_reject() -> Result<(), Error> {
    let known = connection(7);
    let unknown = |criticality| ProtocolIEField {
        id: ProtocolIEID(65000),
        criticality,
        value: vec![0].into(),
    };
    let read = |criticality| {
        let mut list = UEAssociatedLogicalS1ConnectionListRes::from_items([known.clone()])?;
        list.0.insert(0, unknown(criticality));
        list.items().collect::<Result<Vec<_>, _>>()
    };
    for criticality in [Criticality::Ignore, Criticality::Notify] {
        assert_eq!(read(criticality)?, std::slice::from_ref(&known));
    }
    let error = read(Criticality::Reject).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::UnexpectedIe);
    Ok(())
}
