//! Check each extension against the object set of its enclosing type (TS 36.413 §10.3.4.2).

use oxirush_s1ap::Criticality::{Ignore, Reject};
use oxirush_s1ap::identity::Plmn;
use oxirush_s1ap::{Bits, Criticality, Deviation, Error, build_s1ap, s1ap::*};

/// An identifier that no IE has.
const UNKNOWN: u16 = 65000;

fn extension(
    id: u16,
    criticality: Criticality,
    value: &[u8],
) -> Option<ProtocolExtensionContainer<'static>> {
    Some(ProtocolExtensionContainer(vec![ProtocolExtensionField {
        id: ProtocolExtensionID(id),
        criticality,
        extension_value: value.to_vec().into(),
    }]))
}

/// What `check()` reports of the octets of the PDU. `check_structure()` decodes no value, and
/// reports nothing here.
fn checked(pdu: &S1APPDU<'_>) -> Result<Vec<Deviation>, Error> {
    let octets = pdu.encode()?;
    let received = S1APPDU::decode(&octets)?;
    assert_eq!(received.check_structure()?, []);
    received.check()
}

fn told(deviations: &[Deviation]) -> Vec<String> {
    deviations.iter().map(Deviation::to_string).collect()
}

/// The IE that SupportedTAs-Item-ExtIEs assigns the criticality reject.
const RAT_TYPE: (u16, &[u8]) = (232, &[0]);

/// An S1 SETUP REQUEST with these extensions in the item of its SupportedTAs, and in its
/// Global-ENB-ID. Global-ENB-ID-ExtIEs has no IE.
fn setup(
    of_area: Option<ProtocolExtensionContainer<'static>>,
    of_enb: Option<ProtocolExtensionContainer<'static>>,
) -> Result<S1APPDU<'static>, Error> {
    let network = PLMNidentity::from(Plmn::new("208", "93")?);
    let enb = GlobalENBID {
        plmn_identity: network,
        enb_id: ENBID::macroENB_ID(Bits::new(0x12345, 20)?),
        ie_extensions: of_enb,
    };
    let area = SupportedTAsItem {
        tac: TAC([0, 1]),
        broadcast_plmns: BPLMNs(vec![network]),
        ie_extensions: of_area,
    };
    build_s1ap!(
        S1SetupRequest,
        Global_ENB_ID(enb),
        SupportedTAs(SupportedTAs(vec![area])),
        DefaultPagingDRX(PagingDRX::v128),
    )
}

#[test]
fn an_extension_as_its_type_assigns_it_is_not_reported() -> Result<(), Error> {
    assert_eq!(checked(&setup(None, None)?)?, []);
    assert_eq!(
        checked(&setup(extension(RAT_TYPE.0, Reject, RAT_TYPE.1), None)?)?,
        []
    );
    Ok(())
}

#[test]
fn an_extension_with_another_criticality_is_reported() -> Result<(), Error> {
    let deviations = checked(&setup(extension(RAT_TYPE.0, Ignore, RAT_TYPE.1), None)?)?;
    assert_eq!(
        told(&deviations),
        [
            "in the extensions of SupportedTAs-Item of SupportedTAs (IE 64), at position 1: the \
          criticality of RAT-Type (IE 232), at position 0, is ignore, and the extension set \
          assigns it reject"
        ]
    );
    Ok(())
}

#[test]
fn an_extension_that_is_there_again_is_reported() -> Result<(), Error> {
    let mut twice = extension(RAT_TYPE.0, Reject, RAT_TYPE.1).unwrap();
    twice.0.push(twice.0[0].clone());
    let deviations = checked(&setup(Some(twice), None)?)?;
    assert_eq!(
        told(&deviations),
        [
            "in the extensions of SupportedTAs-Item of SupportedTAs (IE 64), at position 1: RAT-Type \
             (IE 232), at position 1, is also at position 0"
        ]
    );
    assert!(deviations[0].rejects());
    Ok(())
}

/// The receiver rejects the message for an unknown extension of the criticality reject, and
/// not for one of the criticality ignore.
#[test]
fn an_extension_that_the_type_does_not_have_is_reported() -> Result<(), Error> {
    for (criticality, rejects) in [(Reject, true), (Ignore, false)] {
        let deviations = checked(&setup(None, extension(UNKNOWN, criticality, &[0]))?)?;
        assert_eq!(
            told(&deviations),
            [
                "in the extensions of Global-ENB-ID (IE 59), at position 0: IE 65000, at position 0, \
              is not an IE of the extension set, nor of the protocol"
            ]
        );
        assert_eq!(deviations[0].rejects(), rejects);
        assert_eq!(deviations[0].ie(), Some((UNKNOWN, criticality)));
    }
    // The RAT-Type is an IE of another type
    let deviations = checked(&setup(None, extension(RAT_TYPE.0, Reject, RAT_TYPE.1))?)?;
    assert_eq!(
        told(&deviations),
        [
            "in the extensions of Global-ENB-ID (IE 59), at position 0: RAT-Type (IE 232), at \
          position 0, is not an IE of the extension set"
        ]
    );
    Ok(())
}

/// A HANDOVER REQUIRED to a gNB, with these extensions in the TargetID and in its TAI. The
/// alternative for a gNB is after the extension marker of the TargetID.
fn required(
    of_target: Option<ProtocolExtensionContainer<'static>>,
    of_tai: Option<ProtocolExtensionContainer<'static>>,
) -> Result<S1APPDU<'static>, Error> {
    let network = PLMNidentity::from(Plmn::new("208", "93")?);
    let gnb = GNB {
        global_gnb_id: GlobalGNBID {
            plmn_identity: network,
            gnb_id: GNBIdentity::gNB_ID(GNBID(Bits::new(1, 24)?)),
            ie_extensions: None,
        },
        ie_extensions: None,
    };
    let target = TargetNgRanNodeID {
        global_ran_node_id: GlobalRANNODEID::gNB(gnb),
        selected_tai: FiveGSTAI {
            plmn_identity: network,
            five_gs_tac: FiveGSTAC([0, 0, 1]),
            ie_extensions: of_tai,
        },
        ie_extensions: of_target,
    };
    build_s1ap!(
        HandoverRequired,
        MME_UE_S1AP_ID(1),
        eNB_UE_S1AP_ID(2),
        HandoverType(HandoverType::eps_to_5gs),
        Cause(CauseRadioNetwork::unspecified),
        TargetID(TargetID::targetgNgRanNode_ID(target)),
        Source_ToTarget_TransparentContainer(vec![0]),
    )
}

#[test]
fn an_extension_in_the_target_of_a_handover_to_5gs_is_reported() -> Result<(), Error> {
    assert_eq!(checked(&required(None, None)?)?, []);
    let unknown = || extension(UNKNOWN, Reject, &[0]);
    for (pdu, ty) in [
        (required(unknown(), None)?, "TargetNgRanNode-ID"),
        (required(None, unknown())?, "FiveGSTAI"),
    ] {
        let deviations = checked(&pdu)?;
        let expected = format!(
            "in the extensions of {ty} of TargetID (IE 4), at position 4: IE 65000, at position 0, \
             is not an IE of the extension set, nor of the protocol"
        );
        assert_eq!(told(&deviations), [expected]);
        assert!(deviations[0].rejects());
    }
    Ok(())
}

/// The positions in the TargetID are those of the whole value.
#[test]
fn a_fault_in_the_target_of_a_handover_to_5gs_is_reported() -> Result<(), Error> {
    let mut pdu = required(None, None)?;
    let mut ies = pdu.protocol_ies()?.into_owned();
    let mut target = ies.0[4].value.to_vec();
    // The octet of the index, the length, an octet with 7 bits before the PLMN, and the PLMN.
    // The gNB ID starts with an octet of 5 bits
    assert_eq!(target[3..6], [0x02, 0xf8, 0x39]);
    target[6] |= 1;
    ies.0[4].value = target.into();
    pdu.set_protocol_ies(ies)?;
    assert_eq!(
        told(&checked(&pdu)?),
        [
            "the value of TargetID (IE 4), at position 4, is not in the canonical form: at bit 53, \
             padding bits are not zero (X.691 §11.1.4)"
        ]
    );
    Ok(())
}

/// The alternative of the SONInformation for an extension is after its extension marker too.
#[test]
fn an_extension_of_a_choice_is_compared_too() -> Result<(), Error> {
    let network = PLMNidentity::from(Plmn::new("208", "93")?);
    let global = GlobalENBID {
        plmn_identity: network,
        enb_id: ENBID::macroENB_ID(Bits::new(1, 20)?),
        ie_extensions: None,
    };
    let area = TAI {
        plmn_identity: network,
        tac: TAC([0, 1]),
        ie_extensions: None,
    };
    let field = ProtocolIEField {
        id: ProtocolIEID(UNKNOWN),
        criticality: Reject,
        value: vec![0].into(),
    };
    let transfer = SONConfigurationTransfer {
        target_enb_id: TargeteNBID {
            global_enb_id: global.clone(),
            selected_tai: area.clone(),
            ie_extensions: None,
        },
        source_enb_id: SourceeNBID {
            global_enb_id: global,
            selected_tai: area,
            ie_extensions: None,
        },
        son_information: SONInformation::sONInformation_Extension(field),
        ie_extensions: None,
    };
    let pdu = build_s1ap!(
        ENBConfigurationTransfer,
        SONConfigurationTransferECT(transfer),
    )?;
    let deviations = checked(&pdu)?;
    assert_eq!(
        told(&deviations),
        [
            "in the extensions of SONInformation of SONConfigurationTransferECT (IE 129), at position \
             0: IE 65000, at position 0, is not an IE of the extension set, nor of the protocol"
        ]
    );
    assert!(deviations[0].rejects());
    Ok(())
}
