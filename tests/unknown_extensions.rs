use oxirush_s1ap::aper::{AsnType, Decode, Error, Reader, decode, encode};
use oxirush_s1ap::s1ap::*;

/// Unknown SEQUENCE additions must be consumed before the next TAI in
/// TAIListforWarning (TS 36.413 §9.3.4; X.691 (02/2021) §19.8-19.9).
#[test]
fn unknown_sequence_addition_preserves_the_following_tai() {
    let wire = hex::decode("00018002f83900010101000002f8390002").unwrap();
    let value = decode::<TAIListforWarning>(&wire).unwrap();
    assert_eq!(
        value.0.iter().map(|tai| &tai.tac.0[..]).collect::<Vec<_>>(),
        [&[0, 1][..], &[0, 2][..]],
    );
    // The public type retains the known root, while future additions are ignored.
    assert_eq!(
        encode(&value).unwrap(),
        hex::decode("00010002f83900010002f8390002").unwrap(),
    );
}

/// Wireshark independently decodes both TACs through the complete PDU's
/// message and IE open types. Opaque outer bytes retain unknown additions.
#[test]
fn complete_warning_request_preserves_unknown_addition_bytes() {
    let wire = hex::decode(
        "00240031000005006f00028000007000028000007140122000018002f83900010101000002f839000200720002000a007300020001",
    )
    .unwrap();
    let pdu = S1APPDU::decode(&wire).unwrap();
    assert_eq!(pdu.encode().unwrap(), wire);
    let request: WriteReplaceWarningRequest = pdu.decode_value().unwrap();
    let ie = request
        .protocol_ies
        .0
        .iter()
        .find(|ie| ie.id == ID_WARNING_AREA_LIST)
        .unwrap();
    let WarningAreaList::trackingAreaListforWarning(list) =
        oxirush_s1ap::decode::<WarningAreaList>(&ie.value).unwrap()
    else {
        panic!("expected tracking area warning list");
    };
    assert_eq!(
        list.0.iter().map(|tai| &tai.tac.0[..]).collect::<Vec<_>>(),
        [&[0, 1][..], &[0, 2][..]],
    );
}

/// A TAI, then a number of one octet: what follows the additions of a value is read
/// where they end.
#[derive(Debug, PartialEq)]
struct FollowingTAI {
    value: TAI,
    following: u8,
}

impl AsnType for FollowingTAI {
    const NAME: &'static str = "FollowingTAI";
}

impl<'a> Decode<'a> for FollowingTAI {
    fn decode(reader: &mut Reader<'a>) -> Result<Self, Error> {
        Ok(Self {
            value: TAI::decode(reader)?,
            following: reader.unsigned(0, 255, false)? as u8,
        })
    }
}

/// Hand-built X.691 fields, independent of the writer of the crate. In particular,
/// normally small lengths <=64 encode n-1 in six unaligned bits; larger
/// bitmaps use an unconstrained length (X.691 (02/2021) §11.9.3.4),
/// including fragments.
#[derive(Default)]
struct Wire(Vec<bool>);

impl Wire {
    fn bits(&mut self, value: usize, count: usize) {
        for bit in (0..count).rev() {
            self.0.push(value & (1 << bit) != 0);
        }
    }

    fn align(&mut self) {
        while !self.0.len().is_multiple_of(8) {
            self.0.push(false);
        }
    }

    fn byte(&mut self, value: u8) {
        self.align();
        self.bits(value.into(), 8);
    }

    fn length(&mut self, value: usize) {
        if value < 128 {
            self.byte(value as u8);
        } else {
            self.byte(0x80 | (value >> 8) as u8);
            self.byte(value as u8);
        }
    }

    fn finish(mut self) -> Vec<u8> {
        self.align();
        let octet = |bits: &[bool]| {
            bits.iter()
                .fold(0, |octet, bit| octet << 1 | u8::from(*bit))
        };
        self.0.chunks(8).map(octet).collect()
    }
}

fn extended_tai(count: usize, fragmented_open_type: bool) -> Vec<u8> {
    let mut wire = Wire::default();
    wire.bits(1, 1); // TAI has extension additions.
    wire.bits(0, 1); // iE-Extensions is absent.
    for octet in [0x02, 0xf8, 0x39, 0, 1] {
        wire.byte(octet); // The three-octet PLMN and two-octet TAC are aligned.
    }
    if count <= 64 {
        wire.bits(0, 1);
        wire.bits(count - 1, 6);
        for bit in 0..count {
            wire.bits(usize::from(bit == 0 || bit == count - 1), 1);
        }
    } else {
        wire.bits(1, 1);
        let mut offset = 0;
        while count - offset >= 16384 {
            let blocks = ((count - offset) / 16384).min(4);
            wire.byte(0xc0 | blocks as u8);
            for bit in offset..offset + blocks * 16384 {
                wire.bits(usize::from(bit == 0 || bit == count - 1), 1);
            }
            offset += blocks * 16384;
        }
        wire.length(count - offset);
        for bit in offset..count {
            wire.bits(usize::from(bit == 0 || bit == count - 1), 1);
        }
    }
    for _ in 0..if count == 1 { 1 } else { 2 } {
        if fragmented_open_type {
            wire.byte(0xc1);
            for _ in 0..16384 {
                wire.byte(0x5a);
            }
            wire.byte(0); // Exact-size fragments need a final zero length.
        } else {
            wire.byte(1);
            wire.byte(0x5a);
        }
    }
    wire.byte(0x7c); // The following field must remain intact.
    wire.finish()
}

#[test]
fn unknown_additions_handle_small_large_and_fragmented_bitmaps() {
    let expected = FollowingTAI {
        value: oxirush_s1ap::helpers::tai(
            oxirush_s1ap::helpers::plmn("208", "93").unwrap(),
            [0, 1],
        ),
        following: 0x7c,
    };
    for count in [1, 64, 65, 128, 16384, 65536] {
        let wire = extended_tai(count, false);
        assert_eq!(decode::<FollowingTAI>(&wire).unwrap(), expected);
        assert!(decode::<FollowingTAI>(&wire[..wire.len() - 1]).is_err());
    }
}

#[test]
fn unknown_fragmented_open_types_preserve_following_fields_and_reject_truncation() {
    for count in [1, 64, 65, 128] {
        let wire = extended_tai(count, true);
        assert_eq!(decode::<FollowingTAI>(&wire).unwrap().following, 0x7c);
        for cut in 0..wire.len() {
            assert!(
                decode::<FollowingTAI>(&wire[..cut]).is_err(),
                "accepted truncated addition: bitmap={count}, prefix={cut}",
            );
        }
    }
}

#[test]
fn unknown_additions_reject_truncated_small_open_types() {
    for count in [1, 64, 65, 128] {
        let wire = extended_tai(count, false);
        for cut in 0..wire.len() {
            assert!(decode::<FollowingTAI>(&wire[..cut]).is_err());
        }
    }
}

#[test]
fn root_fields_keep_the_original_sequence_layout() {
    // The extension bit and the bit of the member that may be absent, then the PLMN
    // identity, which is three octets and so starts an octet, and the TAC, two octets
    // that follow it where it ends.
    let value =
        oxirush_s1ap::helpers::tai(oxirush_s1ap::helpers::plmn("208", "93").unwrap(), [0, 1]);
    let wire = encode(&value).unwrap();
    assert_eq!(wire, [0x00, 0x02, 0xf8, 0x39, 0x00, 0x01]);
    assert_eq!(decode::<TAI>(&wire).unwrap(), value);
}

/// Named extension containers are ordinary optional root fields, distinct
/// from SEQUENCE additions. This wire is independently encoded by pycrate.
#[test]
fn optional_root_extension_container_is_preserved() {
    let wire = hex::decode("4002f83900010000fde840015a").unwrap();
    let value = TAI {
        plmn_identity: oxirush_s1ap::helpers::plmn("208", "93").unwrap(),
        tac: TAC([0, 1]),
        ie_extensions: Some(ProtocolExtensionContainer(vec![ProtocolExtensionField {
            id: ProtocolExtensionID(65000),
            criticality: Criticality::Ignore,
            extension_value: vec![0x5a].into(),
        }])),
    };
    assert_eq!(decode::<TAI>(&wire).unwrap(), value);
    assert_eq!(encode(&value).unwrap(), wire);
}

/// What X.691 (02/2021) gives another form is read, and noted as a fault. The extension
/// bit of a SEQUENCE is one when an addition is present, and zero otherwise (§19.1), the
/// length of a bitmap of 64 additions or fewer is in six bits (§11.9.3.4), and a complete
/// encoding is one octet at least (§11.1.4). Each of those forms says its value.
///
/// A differential run against the codec of rasn found the first of these, which the
/// crate read as a value without additions and did not note.
#[test]
fn an_extension_in_another_form_than_its_clause_is_read_and_noted() {
    use oxirush_s1ap::aper::{Fault, decode_with_faults};
    let noted = |octets: &[u8]| {
        let (value, faults) = decode_with_faults::<ULCPSecurityInformation>(octets).unwrap();
        assert_eq!(encode(&value).unwrap(), [0x00, 0x02, 0x00], "{octets:02x?}");
        faults.iter().map(|noted| noted.fault).collect::<Vec<_>>()
    };
    // The extension bit, no iE-Extensions, the 16 bits of the MAC and the 5 of the
    // count, then the bitmap of the additions: a one bit for the form of more than 64
    // bits, and its length, which is zero.
    assert_eq!(noted(&[0x80, 0x02, 0x01, 0x00]), [Fault::NoAddition]);
    // A bitmap of one addition, which is not present.
    assert_eq!(noted(&[0x80, 0x02, 0x00, 0x00]), [Fault::NoAddition]);
    // One addition that is present, counted in the form of more than 64 bits.
    assert_eq!(
        noted(&[0x80, 0x02, 0x01, 0x01, 0x80, 0x01, 0xaa]),
        [Fault::SmallLengthAsLarge]
    );
    // One addition that is present, in an open type of no octet.
    assert_eq!(
        noted(&[0x80, 0x02, 0x00, 0x02, 0x00]),
        [Fault::EmptyOpenType]
    );
    // The same addition in one octet is skipped, and the value is read.
    let value = decode::<ULCPSecurityInformation>(&[0x80, 0x02, 0x00, 0x02, 0x01, 0x00]).unwrap();
    assert_eq!(encode(&value).unwrap(), [0x00, 0x02, 0x00]);
}

/// The short macro eNB ID is the first CHOICE addition of ENB-ID (TS 36.413 §9.3).
/// Its open type ends before the selected TAI of SourceeNB-ID.
#[test]
fn short_macro_id_reports_trailing_data_inside_its_open_type() {
    use oxirush_s1ap::aper::{Fault, decode_strict, decode_with_faults};

    let valid = hex::decode("0002f839800348d1400002f8391234").unwrap();
    let expected = decode_strict::<SourceeNBID>(&valid).unwrap();
    assert_eq!(
        expected.global_enb_id.enb_id,
        ENBID::short_macroENB_ID(oxirush_s1ap::Bits::new(0x12345, 18).unwrap())
    );
    assert_eq!(expected.selected_tai.tac.0, [0x12, 0x34]);

    // The fourth octet of the open type is not part of the 18-bit ID.
    let extra = hex::decode("0002f839800448d140ff0002f8391234").unwrap();
    assert_eq!(decode::<SourceeNBID>(&extra).unwrap(), expected);
    let (decoded, faults) = decode_with_faults::<SourceeNBID>(&extra).unwrap();
    assert_eq!(decoded, expected);
    let notes: Vec<_> = faults.iter().map(|n| (n.fault, n.bit)).collect();
    assert_eq!(notes, [(Fault::TrailingOctets, 72)]);
    assert!(decode_strict::<SourceeNBID>(&extra).is_err());
}

/// TS 36.413, 10.3: a receiver does not comprehend a value that a later version adds after
/// the extension marker, and acts on it by the criticality of the IE. The Cause of a UE
/// CONTEXT RELEASE REQUEST has the criticality `ignore`.
#[test]
fn a_cause_of_a_later_version_is_answered_by_the_criticality_of_its_ie() {
    use oxirush_s1ap::{Deviation, build_s1ap, ie, s1ap::*};
    let mut pdu = build_s1ap!(
        UEContextReleaseRequest,
        MME_UE_S1AP_ID(42u32),
        eNB_UE_S1AP_ID(7u32),
        Cause(Cause::misc(CauseMisc::unspecified)),
    )
    .unwrap();
    let mut ies = pdu.protocol_ies().unwrap().into_owned();
    // Four bits for the alternative radioNetwork, the extension bit of its values, and 9,
    // the first number that this version does not have
    ies.0[2].value = vec![0b0000_1000, 0b1001_0000].into();
    pdu.set_protocol_ies(ies).unwrap();

    let deviations = pdu.check().unwrap();
    let [deviation @ Deviation::OutsideRoot { .. }] = &deviations[..] else {
        panic!("{deviations:?}");
    };
    assert_eq!(
        deviation.to_string(),
        "Cause (IE 2), at position 2, has a value of a later version of its type: the type \
         has no index 9 after its extension marker",
    );
    assert_eq!((deviation.cause(), deviation.rejects()), (None, false));
    let error = pdu.ie::<ie::Cause>().unwrap().unwrap_err();
    assert!(error.is_of_later_version());
    assert_eq!(Deviation::of(&error).as_ref(), Some(deviation));
}
