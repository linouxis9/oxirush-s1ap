//! The helpers that build the values that a program of S1AP writes most from their
//! parts, and what they refuse, and the PLMN identity of S1AP, a TBCD-STRING, which
//! prints as its MCC and its MNC. TOY, the protocol of the tests of oxirush-aper, has
//! the tests of how the other identities print.

use oxirush_s1ap::ErrorKind;
use oxirush_s1ap::aper::{BitString, Bits};
use oxirush_s1ap::helpers::*;
use oxirush_s1ap::identity::{EpsBearerId, Gummei, Plmn, STmsiEps, TaiEps};
use oxirush_s1ap::s1ap::*;
use oxirush_s1ap::{build_s1ap, ie};

#[test]
fn a_plmn_identity_prints_as_its_mcc_and_its_mnc() {
    let plmn = |mcc, mnc| PLMNidentity::from(Plmn::new(mcc, mnc).unwrap());
    let identity = plmn("208", "93");
    assert_eq!(
        format!("{identity} {identity:?}"),
        "208-93 PLMNidentity(208-93)"
    );
    // An MNC of three digits, and one that starts with a zero
    assert_eq!(plmn("310", "410").to_string(), "310-410");
    assert_eq!(plmn("208", "093").to_string(), "208-093");

    // In a value that holds one
    let printed = format!("{:?}", TAI::new(identity, 1));
    assert!(printed.contains("PLMNidentity(208-93)"), "{printed}");
    assert!(printed.contains("TAC(0001)"), "{printed}");

    // Octets that are no PLMN identity print as the octets that they are
    let none = PLMNidentity(TBCDSTRING([0xab, 0xcd, 0xef]));
    assert_eq!(format!("{none} {none:?}"), "abcdef PLMNidentity(abcdef)");
}

/// TS 36.413 clause 9.2.3.8: octet 2 has the first digit of an MNC of three digits, and
/// octet 3 its second and its third.
#[test]
fn a_plmn_identity_converts_to_and_from_a_plmn() {
    let network: Plmn = "310-410".parse().unwrap();
    let identity = PLMNidentity::from(network);
    assert_eq!(identity.0.0, [0x13, 0x40, 0x01]);
    assert_eq!(Plmn::try_from(identity), Ok(network));
    assert_eq!((network.mcc(), network.mnc()), ("310", "410"));

    // A filler in the MNC: no PLMN, and the error says the member
    let error = Plmn::try_from(PLMNidentity(TBCDSTRING([0x02, 0xf8, 0xf9]))).unwrap_err();
    assert_eq!(error.member, "mnc");
}

/// TS 36.413 clauses 9.2.3.6, 9.2.3.9 and 9.2.3.16.
#[test]
fn an_identity_converts_to_the_value_of_s1ap() {
    let network = Plmn::new("310", "410").unwrap();
    let area = TaiEps::new(network, 0x0102);
    let written = TAI::from(area);
    assert_eq!(written.plmn_identity.0.0, [0x13, 0x40, 0x01]);
    assert_eq!(written.tac, TAC([1, 2]));
    assert_eq!(TaiEps::try_from(written), Ok(area));
    let error = TaiEps::try_from(TAI::new(PLMNidentity(TBCDSTRING([0x02, 0xf8, 0xf9])), 1));
    assert_eq!(error.unwrap_err().member, "mnc");

    let mme = Gummei::new(network, 0x8001, 0xca);
    let written = GUMMEI::from(mme);
    assert_eq!(written.plmn_identity.0.0, [0x13, 0x40, 0x01]);
    assert_eq!(written.mme_group_id, MMEGroupID([0x80, 0x01]));
    assert_eq!(written.mme_code, MMECode([0xca]));
    assert_eq!(Gummei::try_from(written), Ok(mme));

    let id = STmsiEps::new(0xca, 0xdead_beef);
    let written = STMSI::from(id);
    assert_eq!(written.mmec, MMECode([0xca]));
    assert_eq!(written.m_tmsi, MTMSI([0xde, 0xad, 0xbe, 0xef]));
    assert_eq!(STmsiEps::from(written), id);

    let bearer = EpsBearerId(6);
    assert_eq!(ERABID::from(bearer), ERABID(6));
    assert_eq!(EpsBearerId::try_from(ERABID(6)), Ok(bearer));
    let error = EpsBearerId::try_from(ERABID(256)).unwrap_err();
    assert_eq!(error.to_string(), "the E-RAB ID 256 does not fit in 8 bits");

    // An IE takes them too
    let pdu = build_s1ap!(InitialUEMessage, S_TMSI(id)).unwrap();
    assert_eq!(pdu.ie::<ie::S_TMSI>(), Ok(id.into()));
}

/// TS 36.413 clause 9.2.1.37 gives each kind of eNB ID its length.
#[test]
fn the_length_of_an_enb_id_gives_its_kind() {
    let network = Plmn::new("208", "93").unwrap();
    for (enb, length) in [
        (ENBID::short_macroENB_ID as fn(Bits) -> ENBID, 18),
        (ENBID::macroENB_ID, 20),
        (ENBID::long_macroENB_ID, 21),
        (ENBID::homeENB_ID, 28),
    ] {
        let last = (1 << length) - 1;
        let node = global_enb_id(network, last, length).unwrap();
        let id = Bits::new(last.into(), length as usize).unwrap();
        assert_eq!(node, GlobalENBID::new(network, enb(id)));
        let error = global_enb_id(network, last + 1, length).unwrap_err();
        let expected = format!("the eNB ID {} does not fit in {length} bits", last + 1);
        assert_eq!(error.to_string(), expected);
    }
    for length in [0, 19, 22, 32] {
        let error = global_enb_id(network, 1, length).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Argument, "{length}");
    }
}

#[test]
fn an_argument_that_a_helper_does_not_take_is_an_error_and_no_panic() {
    let network = || Plmn::new("208", "93").unwrap();

    // What was cut short: a cell over the 8 bits after a macro eNB ID in a Cell Identity
    // of 28 (TS 36.413 clauses 9.2.1.37 and 9.2.1.38).
    let enb = ENBID::macroENB_ID(oxirush_s1ap::Bits::new(1, 20).unwrap());
    let cut_short = [eutran_cgi(network(), &enb, 0x100).unwrap_err()];
    for error in &cut_short {
        assert_eq!(error.kind(), ErrorKind::Argument, "{error}");
        assert!(std::error::Error::source(error).is_none());
    }
    assert_eq!(
        cut_short[0].to_string(),
        "the cell number 256 does not fit in 8 bits"
    );
}

/// TS 36.413 clause 9.2.1.61: ENUMERATED (1s, 2s, 5s, 10s, 20s, 60s).
#[test]
fn a_time_to_wait_is_its_seconds() {
    let seconds = [
        TimeToWait::v1s,
        TimeToWait::v2s,
        TimeToWait::v5s,
        TimeToWait::v10s,
        TimeToWait::v20s,
        TimeToWait::v60s,
    ]
    .map(TimeToWait::seconds);
    assert_eq!(seconds, [1, 2, 5, 10, 20, 60]);
}

/// The octets of the NAS UE network capability IE lead with EEA0 and EIA0,
/// which the bitmaps of S1AP leave out (TS 24.301 §9.9.3.34, TS 36.413
/// §9.2.1.40): every other algorithm of the two octets is kept.
#[test]
fn security_capabilities_keep_every_algorithm_of_the_nas_octets() {
    // EEA0, 128-EEA1, 128-EEA2 and EEA7; 128-EIA2 and EIA4 to EIA7.
    let capabilities = ue_security_capabilities(&[0xe1, 0x2f, 0xff]);
    let octets = |bits: &BitString| (bits.len(), bits.as_octets().to_vec());
    assert_eq!(
        octets(&capabilities.encryption_algorithms.0),
        (16, vec![0xc2, 0x00])
    );
    assert_eq!(
        octets(&capabilities.integrity_protection_algorithms.0),
        (16, vec![0x5e, 0x00])
    );
    // An octet that the value does not have gives no algorithm.
    let capabilities = ue_security_capabilities(&[0xf0]);
    assert_eq!(
        octets(&capabilities.integrity_protection_algorithms.0),
        (16, vec![0x00, 0x00])
    );
}

/// TS 36.413 §§9.2.1.37–38 assign each eNB ID a fixed width in the 28-bit cell identity.
#[test]
fn eutran_cgi_checks_the_width_of_each_enb_id_and_the_remaining_cell_bits() {
    let network = Plmn::new("208", "93").unwrap();
    for (enb, bits, max_cell) in [
        (ENBID::macroENB_ID as fn(Bits) -> ENBID, 20, 255),
        (ENBID::homeENB_ID, 28, 0),
        (ENBID::short_macroENB_ID, 18, 1023),
        (ENBID::long_macroENB_ID, 21, 127),
    ] {
        let id = enb(Bits::new(1, bits).unwrap());
        let cgi = eutran_cgi(network, &id, max_cell).unwrap();
        assert_eq!(
            cgi.cell_id.0.value(),
            (1 << (28 - bits)) | u64::from(max_cell)
        );
        let error = eutran_cgi(network, &id, max_cell + 1).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Argument);

        for length in (0..=64).filter(|length| *length != bits) {
            let error = eutran_cgi(network, &enb(Bits::low(1, length)), 0).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Argument, "{length} bits");
        }
    }

    let id = ENBID::macroENB_ID(Bits::new(1, 22).unwrap());
    assert_eq!(
        eutran_cgi(network, &id, 7).unwrap_err().to_string(),
        "invalid macroENB-ID: expected 20 bits, found 22"
    );
    // The 20-bit eNB ID and the 8-bit cell: a 28-bit cell identity, octet-aligned
    // after the PLMN (X.691 (02/2021) §16.10).
    let enb = ENBID::macroENB_ID(Bits::new(0x12345, 20).unwrap());
    let cgi = eutran_cgi(network, &enb, 0x67).unwrap();
    assert_eq!(cgi.cell_id.0, Bits::new(0x123_4567, 28).unwrap());
    assert_eq!(
        oxirush_aper::encode(&cgi).unwrap(),
        [0x00, 0x02, 0xf8, 0x39, 0x12, 0x34, 0x56, 0x70]
    );
}

#[test]
fn pdu_encode_decode_round_trip() {
    let pdu = build_s1ap!(IGNORE UEContextReleaseRequest,
        REJECT MME_UE_S1AP_ID(1u32),
        REJECT eNB_UE_S1AP_ID(7u32),
        IGNORE Cause(Cause::radioNetwork(CauseRadioNetwork::user_inactivity)),
    )
    .expect("build PDU");
    let bytes = pdu.encode().expect("encode PDU");
    let decoded = S1APPDU::decode(&bytes).expect("decode PDU");
    assert_eq!(pdu, decoded);
    assert_eq!(
        decoded.kind(),
        oxirush_s1ap::S1apPduKind::UEContextReleaseRequest
    );
    assert_eq!(decoded.direction(), oxirush_s1ap::Direction::Initiating);
}

/// The octets are the bits of TS 38.414 and TS 36.414: IPv4, then IPv6.
#[test]
fn an_ip_address_is_a_transport_layer_address() {
    use std::net::{Ipv4Addr, Ipv6Addr};
    let (v4, v6) = (Ipv4Addr::new(10, 0, 0, 1), Ipv6Addr::LOCALHOST);
    let both = TransportLayerAddress::from((v4, v6));
    assert_eq!(both.ip_addresses(), (Some(v4), Some(v6)));
    // The extension bit and the length less one, 1 to 160, then the octets
    let four = oxirush_s1ap::encode(&TransportLayerAddress::from(v4)).unwrap();
    assert_eq!(four, [0x0f, 0x80, 10, 0, 0, 1]);
}
