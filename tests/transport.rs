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

//! The UE identifiers, the signalling and the SCTP stream of a PDU.

use oxirush_s1ap::{
    Criticality, Direction, ErrorKind, Ie, PORT, PPID, S1ap, Sender, UeIds, build_s1ap, ie, s1ap::*,
};

/// The messages of the procedures that do not use UE-associated signalling, by the clause of
/// TS 36.413 of each. Clause 8 names no signalling for Retrieve UE Information, UE Information
/// Transfer, Paging, eNB Configuration Update, MME Configuration Update and the private
/// message, which have no UE identifier.
const NOT_OF_A_UE: &[(&str, &str)] = &[
    ("8.3.10", "RetrieveUEInformation"),
    ("8.3.11", "UEInformationTransfer"),
    ("8.5", "Paging"),
    ("8.7.1", "Reset"),
    ("8.7.3", "S1SetupRequest"),
    ("8.7.4", "ENBConfigurationUpdate"),
    ("8.7.5", "MMEConfigurationUpdate"),
    ("8.7.6", "OverloadStart"),
    ("8.7.7", "OverloadStop"),
    ("8.7.8", "S1RemovalRequest"),
    ("8.12.1", "WriteReplaceWarningRequest"),
    ("8.12.2", "KillRequest"),
    ("8.12.3", "PWSRestartIndication"),
    ("8.12.4", "PWSFailureIndication"),
    ("8.13", "ENBDirectInformationTransfer"),
    ("8.14", "MMEDirectInformationTransfer"),
    ("8.15", "ENBConfigurationTransfer"),
    ("8.16", "MMEConfigurationTransfer"),
    ("8.17.2", "DownlinkNonUEAssociatedLPPaTransport"),
    ("8.17.2", "UplinkNonUEAssociatedLPPaTransport"),
    ("8.19", "UERadioCapabilityIDMappingRequest"),
    ("9.3.1", "PrivateMessage"),
];

/// A PDU of `code` in `direction` with an empty list of IEs.
fn empty(direction: Direction, code: u8) -> S1APPDU<'static> {
    let (procedure_code, criticality) = (ProcedureCode(code), Criticality::Reject);
    let value = vec![0, 0, 0].into();
    match direction {
        Direction::Initiating => S1APPDU::initiatingMessage(InitiatingMessage {
            procedure_code,
            criticality,
            value,
        }),
        Direction::Successful => S1APPDU::successfulOutcome(SuccessfulOutcome {
            procedure_code,
            criticality,
            value,
        }),
        Direction::Unsuccessful => S1APPDU::unsuccessfulOutcome(UnsuccessfulOutcome {
            procedure_code,
            criticality,
            value,
        }),
    }
}

#[test]
fn the_signalling_of_each_message_is_that_of_its_clause() {
    let mut found = Vec::new();
    for set in S1ap::object_sets() {
        let pdu = empty(set.direction, set.procedure_code);
        if !pdu.is_ue_associated() && set.name != "ErrorIndication" {
            let initiating = S1ap::object_set(Direction::Initiating, set.procedure_code).unwrap();
            found.push(initiating.name);
        }
    }
    found.sort_unstable();
    found.dedup();
    let mut expected: Vec<_> = NOT_OF_A_UE.iter().map(|(_, name)| *name).collect();
    expected.sort_unstable();
    assert_eq!(found, expected);
    // A procedure code that the specification does not have
    assert!(!empty(Direction::Initiating, 200).is_ue_associated());
}

/// TS 36.413 clause 8.7.2.
#[test]
fn an_error_indication_is_of_a_ue_if_it_names_one() {
    let cause = || Cause::protocol(CauseProtocol::semantic_error);
    let of_node = build_s1ap!(ErrorIndication, Cause(cause())).unwrap();
    assert!(!of_node.is_ue_associated());
    assert_eq!(of_node.stream(Sender::Mme, 1).unwrap(), 0);
    let of_ue = build_s1ap!(ErrorIndication, eNB_UE_S1AP_ID(7), Cause(cause())).unwrap();
    assert!(of_ue.is_ue_associated());
    assert_eq!(of_ue.stream(Sender::Mme, 10).unwrap(), 8);
}

#[test]
fn a_node_sends_each_message_of_a_ue_on_one_stream() {
    let first = build_s1ap!(InitialUEMessage, eNB_UE_S1AP_ID(7), NAS_PDU(vec![0])).unwrap();
    let request = build_s1ap!(HandoverRequest, MME_UE_S1AP_ID(42)).unwrap();
    let both = build_s1ap!(
        DownlinkNASTransport,
        MME_UE_S1AP_ID(42),
        eNB_UE_S1AP_ID(7),
        NAS_PDU(vec![0])
    )
    .unwrap();
    let release = build_s1ap!(
        UEContextReleaseCommand,
        UE_S1AP_IDs(UES1APIDs::mME_UE_S1AP_ID(MMEUES1APID(42))),
        Cause(CauseNas::normal_release)
    )
    .unwrap();
    assert_eq!(
        first.ue_ids(),
        UeIds {
            mme: None,
            enb: Some(7)
        }
    );
    assert_eq!(
        both.ue_ids(),
        UeIds {
            mme: Some(42),
            enb: Some(7)
        }
    );
    assert_eq!(
        release.ue_ids(),
        UeIds {
            mme: Some(42),
            enb: None
        }
    );

    // Nine streams for the UEs: 1 + 7 % 9 and 1 + 42 % 9
    for pdu in [&first, &both] {
        assert_eq!(pdu.stream(Sender::Enb, 10).unwrap(), 8);
    }
    for pdu in [&request, &both, &release] {
        assert_eq!(pdu.stream(Sender::Mme, 10).unwrap(), 7);
    }
    // Two streams: the second one is that of every UE
    assert_eq!(both.stream(Sender::Mme, 2).unwrap(), 1);
}

/// TS 36.413 clause 8.4.4: the request has the identifier under the name of the source.
#[test]
fn a_path_switch_request_names_the_ue_of_the_source() {
    let pdu = build_s1ap!(
        PathSwitchRequest,
        eNB_UE_S1AP_ID(7),
        SourceMME_UE_S1AP_ID(42)
    )
    .unwrap();
    let ids = UeIds {
        mme: Some(42),
        enb: Some(7),
    };
    assert_eq!(pdu.ue_ids(), ids);
    assert_eq!(pdu.stream(Sender::Enb, 10).unwrap(), 8);
    let shown = pdu.to_string();
    assert!(
        shown.ends_with("SourceMME-UE-S1AP-ID 42, eNB-UE-S1AP-ID 7"),
        "{shown}"
    );
}

#[test]
fn the_first_identifier_decides() {
    // The identifier has no octets
    let id = |octets: &'static [u8]| ProtocolIEField {
        id: ie::MME_UE_S1AP_ID::ID.into(),
        criticality: Criticality::Reject,
        value: octets.into(),
    };
    let of = |fields| {
        let message = UplinkNASTransport {
            protocol_ies: ProtocolIEContainer(fields),
        };
        S1APPDU::of_message(&message, Criticality::Ignore)
            .unwrap()
            .ue_ids()
            .mme
    };
    assert_eq!(of(vec![id(&[])]), None);
    assert_eq!(of(vec![id(&[]), id(&[0, 2])]), None);
    assert_eq!(of(vec![id(&[0, 1]), id(&[0, 2])]), Some(1));
}

#[test]
fn an_association_with_one_stream_does_not_carry_a_ue() {
    let pdu = build_s1ap!(InitialUEMessage, eNB_UE_S1AP_ID(7), NAS_PDU(vec![0])).unwrap();
    let error = pdu.stream(Sender::Enb, 1).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Argument);
    assert_eq!(
        error.to_string(),
        "invalid number of streams: expected 2 or more for the signalling of a UE, found 1",
    );
}

/// The numbers that IANA assigned.
#[test]
fn the_payload_protocol_identifier_and_the_port() {
    assert_eq!((PPID, PORT), (18, 36412));
}
