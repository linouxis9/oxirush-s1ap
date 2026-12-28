//! The octets of a PLMN identity are those of TS 36.413 clause 9.2.3.8, and another
//! decoder reads them as the same network.
//!
//! The clause has two digits in each octet, "bits 4 to 1 of octet n encoding digit 2n-1"
//! and "bits 8 to 5 of octet n encoding digit 2n", of "3 digits from MCC followed by
//! either a filler digit plus 2 digits from MNC (in case of 2 digit MNC) or 3 digits
//! from MNC (in case of a 3 digit MNC)", with 1111 as the filler. The octets of
//! [`IDENTITIES`] are written out from it by hand, and so are those of the PLMN
//! identities of [`S1_SETUP`]: none of them comes from the code that they test.
//!
//! tshark 4.6.4 was given [`S1_SETUP`] and printed [`TSHARK`] for it. The test that runs
//! tshark again is ignored, as tshark may not be installed:
//!
//! ```sh
//! cargo test --test plmn_identity -- --ignored
//! ```
//!
//! It needs `text2pcap` and `tshark` of Wireshark, and does what these commands do, with
//! `0000`, a space and the octets of the PDU in hexadecimal, a space between two, as the
//! one line of `pdu.txt`. 18 is the SCTP payload protocol identifier of S1AP.
//!
//! ```sh
//! text2pcap -q -S 36412,36412,18 pdu.txt pdu.pcap
//! tshark -r pdu.pcap -V | grep -E 'LMNidentity:|Mobile (Country|Network) Code'
//! ```

use oxirush_s1ap::identity::Plmn;
use oxirush_s1ap::s1ap::*;
use oxirush_s1ap::{Error, Ie, extract_s1ap_ies, ie};

/// The MCC and the MNC of a PLMN identity, as the `Plmn` of oxirush-utils reads them.
fn plmn_from(identity: &PLMNidentity) -> Option<(String, String)> {
    let plmn = Plmn::try_from(*identity).ok()?;
    Some((plmn.mcc().to_string(), plmn.mnc().to_string()))
}

/// An MCC, an MNC and the octets of their PLMN identity, digit by digit from the clause.
const IDENTITIES: &[(&str, &str, [u8; 3])] = &[
    // The digits 2 0 8, a filler, 9 3: octet 1 has 0 over 2, octet 2 the filler over 8,
    // octet 3 has 3 over 9.
    ("208", "93", [0x02, 0xf8, 0x39]),
    // The digits 0 0 1, a filler, 0 1.
    ("001", "01", [0x00, 0xf1, 0x10]),
    // The digits 3 1 0 4 1 0: octet 2 has the first digit of the MNC over the last of
    // the MCC, and octet 3 the last digit of the MNC over its second.
    ("310", "410", [0x13, 0x40, 0x01]),
    // The digits 1 2 3 4 5 6, two in each octet, the second over the first.
    ("123", "456", [0x21, 0x43, 0x65]),
    // The digits 9 9 9 0 7 0.
    ("999", "070", [0x99, 0x09, 0x07]),
];

/// An S1 SETUP REQUEST of the macro eNB 1 of 310-410, whose tracking area 1 broadcasts
/// 208-93 and 310-410: its PLMN identities are the octets `13 40 01`, `02 f8 39` and
/// `13 40 01`.
const S1_SETUP: &str =
    "00110022000003003b000800134001000000100040000a0000004802f8391340010089400140";

/// What tshark 4.6.4 printed of the PLMN identities of [`S1_SETUP`].
const TSHARK: &str = "\
pLMNidentity: 134001
Mobile Country Code (MCC): United States (310)
Mobile Network Code (MNC): AT&T Mobility (410)
PLMNidentity: 02f839
Mobile Country Code (MCC): France (208)
Mobile Network Code (MNC): Thales communications & Security (93)
PLMNidentity: 134001
Mobile Country Code (MCC): United States (310)
Mobile Network Code (MNC): AT&T Mobility (410)
";

/// What tshark 4.6.4 printed of the same message with the octets `13 00 14` in the place
/// of `13 40 01`: the order of TS 24.008, which a NAS message has and which this crate
/// wrote for 310-410, is another network to a decoder of S1AP.
const TSHARK_OF_THE_NAS_ORDER: &str = "\
pLMNidentity: 130014
Mobile Country Code (MCC): United States (310)
Mobile Network Code (MNC): Unknown (041)
PLMNidentity: 02f839
Mobile Country Code (MCC): France (208)
Mobile Network Code (MNC): Thales communications & Security (93)
PLMNidentity: 130014
Mobile Country Code (MCC): United States (310)
Mobile Network Code (MNC): Unknown (041)
";

/// The MCC and the MNC of each PLMN identity that tshark printed: the digits in the
/// parentheses that end its lines, two lines for each identity.
fn networks(printed: &str) -> Vec<(String, String)> {
    let codes = printed.lines().filter(|line| line.contains("Mobile "));
    let codes = codes.map(|line| {
        let code = line.rsplit('(').next().unwrap_or_default();
        code.trim_end().trim_end_matches(')').to_string()
    });
    let codes: Vec<String> = codes.collect();
    let pairs = codes.chunks(2);
    pairs
        .map(|pair| (pair[0].clone(), pair[1].clone()))
        .collect()
}

/// The tracking areas that the eNB of [`S1_SETUP`] supports, built with the helpers.
fn tracking_areas() -> SupportedTAs {
    let broadcast = BPLMNs(vec![
        Plmn::new("208", "93").unwrap().into(),
        Plmn::new("310", "410").unwrap().into(),
    ]);
    SupportedTAs(vec![SupportedTAsItem {
        tac: TAC::from([0, 1]),
        broadcast_plmns: broadcast,
        ie_extensions: None,
    }])
}

#[test]
fn the_octets_of_a_plmn_identity_are_those_of_the_clause() {
    for (mcc, mnc, octets) in IDENTITIES {
        let identity = PLMNidentity::from(Plmn::new(mcc, mnc).unwrap());
        assert_eq!(&identity.0.0[..], octets, "{mcc}-{mnc}");
        let read = plmn_from(&PLMNidentity(TBCDSTRING::from(*octets)));
        let digits = (mcc.to_string(), mnc.to_string());
        assert_eq!(read, Some(digits), "{octets:02x?}");
    }
}

#[test]
fn the_identities_of_an_s1_setup_are_those_that_tshark_reads() -> Result<(), Error> {
    // What tshark printed names the three networks, in the order of the message.
    let read = networks(TSHARK);
    let (visited, home) = (("310".into(), "410".into()), ("208".into(), "93".into()));
    assert_eq!(read, [visited.clone(), home, visited]);

    // The helpers read the same networks in the same octets.
    let pdu = S1APPDU::decode(&hex::decode(S1_SETUP).unwrap())
        .expect("decode PDU")
        .into_owned();
    let request: S1SetupRequest = pdu.decode_value().expect("decode message");
    extract_s1ap_ies!(&request, S1SetupRequest,
        req enb: GlobalENBID = Global_ENB_ID(enb) => enb,
        req areas: SupportedTAs = SupportedTAs(areas) => areas,
    );
    let broadcast = areas.0[0].broadcast_plmns.0.iter();
    let identities = std::iter::once(&enb.plmn_identity).chain(broadcast);
    assert_eq!(
        identities.map(plmn_from).collect::<Option<Vec<_>>>(),
        Some(read)
    );

    // And write the octets of the message for them.
    let enb_id = ENBID::macroENB_ID(oxirush_s1ap::Bits::new(1, 20)?);
    let written = GlobalENBID {
        plmn_identity: Plmn::new("310", "410")?.into(),
        enb_id,
        ie_extensions: None,
    };
    assert_eq!(enb, written);
    assert_eq!(areas, tracking_areas());
    let written = ie::Global_ENB_ID::field(Criticality::Reject, enb).unwrap();
    assert_eq!(written, request.protocol_ies.0[0]);
    let written = ie::SupportedTAs::field(Criticality::Reject, tracking_areas()).unwrap();
    assert_eq!(written, request.protocol_ies.0[1]);
    assert_eq!(hex::encode(pdu.encode().unwrap()), S1_SETUP);
    Ok(())
}

#[test]
fn the_order_of_a_nas_message_is_another_network() {
    // The octets that TS 24.008 has for 310-410 are those of 310-041 here, as tshark
    // reads them.
    let read = networks(TSHARK_OF_THE_NAS_ORDER);
    assert_eq!(read[0], ("310".into(), "041".into()));
    let identity = PLMNidentity(TBCDSTRING::from([0x13, 0x00, 0x14]));
    assert_eq!(plmn_from(&identity), Some(read[0].clone()));
    assert_eq!(
        &PLMNidentity::from(Plmn::new("310", "041").unwrap()).0.0[..],
        [0x13, 0x00, 0x14]
    );
}

/// Octets that are no PLMN identity have no MCC and no MNC: a half octet that is no
/// digit, where it is not the filler before an MNC of two digits.
#[test]
fn octets_that_are_no_plmn_identity_are_refused() {
    for octets in [
        // No digit at all.
        [0xab, 0xcd, 0xef],
        // A filler in the MNC, in the MCC, and before an MNC that has another one.
        [0x02, 0xf8, 0xf9],
        [0x0f, 0xf8, 0x39],
        [0x02, 0xf8, 0x3f],
        // A half octet over 9.
        [0x02, 0xa8, 0x39],
    ] {
        let identity = PLMNidentity(TBCDSTRING::from(octets));
        assert_eq!(plmn_from(&identity), None, "{octets:02x?}");
    }
}

/// With the `tree` feature such octets are shown as they are, in hexadecimal, and
/// are the same octets again: they are not shown as an MCC and an MNC that they are not.
#[cfg(feature = "tree")]
#[test]
fn octets_that_are_no_plmn_identity_are_shown_as_octets() {
    use oxirush_s1ap::paths;
    use oxirush_s1ap::tree;

    for octets in ["abcdef", "02f8f9", "0ff839", "02f83f", "02a839"] {
        let wire = hex::decode(S1_SETUP.replacen("134001", octets, 1)).unwrap();
        let pdu = S1APPDU::decode(&wire).unwrap();
        let tree = pdu.to_tree();
        let shown = paths::select(&tree, "/s1ap/Global-ENB-ID/pLMNidentity").unwrap();
        assert_eq!(shown, [&tree!(octets)]);
        assert_eq!(S1APPDU::from_tree(&tree).unwrap().encode().unwrap(), wire);
    }
}

/// With the `tree` feature a PLMN identity is written and shown as its MCC and its
/// MNC, `"310-410"`, in a tree: the same octets.
#[cfg(feature = "tree")]
#[test]
fn the_notation_of_a_plmn_identity_has_the_octets_of_the_clause() {
    use oxirush_s1ap::paths;
    use oxirush_s1ap::tree;

    // Shown: the tree of the request names the networks that tshark reads.
    let wire = hex::decode(S1_SETUP).unwrap();
    let pdu = S1APPDU::decode(&wire).unwrap();
    let tree = pdu.to_tree();
    assert_eq!(
        tree["ies"][0]["Global-ENB-ID"]["pLMNidentity"],
        tree!("310-410")
    );
    let broadcast = &tree["ies"][1]["SupportedTAs"][0]["broadcastPLMNs"];
    assert_eq!(*broadcast, tree!(["208-93", "310-410"]));
    let mut edited = tree.clone();
    let of_the_enb = "/s1ap/Global-ENB-ID/pLMNidentity";
    assert_eq!(
        paths::select(&tree, of_the_enb).unwrap(),
        [&tree!("310-410")]
    );

    // Written: the tree is the octets of the message, and so is each identity of the
    // vectors, set through a path.
    assert_eq!(S1APPDU::from_tree(&tree).unwrap().encode().unwrap(), wire);
    for (mcc, mnc, octets) in IDENTITIES {
        paths::set(&mut edited, of_the_enb, tree!(format!("{mcc}-{mnc}"))).unwrap();
        let written = S1APPDU::from_tree(&edited).unwrap();
        let request: S1SetupRequest = written.decode_value().unwrap();
        let enb: GlobalENBID = oxirush_s1ap::decode(&request.protocol_ies.0[0].value).unwrap();
        assert_eq!(&enb.plmn_identity.0.0[..], octets, "{mcc}-{mnc}");
        let shown = written.to_tree();
        let shown = paths::select(&shown, of_the_enb).unwrap();
        assert_eq!(shown, [&tree!(format!("{mcc}-{mnc}"))]);
    }
}

/// Run tshark on [`S1_SETUP`], and on the same message with the octets of the order of a
/// NAS message: it prints the networks that the tests above have from its recorded
/// output.
#[test]
#[ignore = "needs text2pcap and tshark of Wireshark"]
fn tshark_reads_the_identities_of_the_s1_setup() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    // Keep the synthetic capture in the pipe. A restricted TShark process
    // may not be able to read a private temporary directory.
    fn output(program: &str, args: &[&str], input: &[u8]) -> Vec<u8> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap_or_else(|error| panic!("cannot start {program}: {error}"));
        child.stdin.take().unwrap().write_all(input).unwrap();
        let result = child.wait_with_output().unwrap();
        assert!(
            result.status.success(),
            "{program} returned {}",
            result.status
        );
        assert!(!result.stdout.is_empty(), "{program} returned no output");
        result.stdout
    }

    fn tshark(pdu: &str) -> String {
        let octets: Vec<&str> = (0..pdu.len() / 2)
            .map(|at| &pdu[2 * at..2 * at + 2])
            .collect();
        let text = format!("0000 {}\n", octets.join(" "));
        let capture = output(
            "text2pcap",
            &["-q", "-S", "36412,36412,18", "-", "-"],
            text.as_bytes(),
        );
        let decoded = output("tshark", &["-r", "-", "-V"], &capture);
        String::from_utf8(decoded).unwrap()
    }
    assert_eq!(networks(&tshark(S1_SETUP)), networks(TSHARK));
    let nas_order = S1_SETUP.replace("134001", "130014");
    assert_eq!(
        networks(&tshark(&nas_order)),
        networks(TSHARK_OF_THE_NAS_ORDER)
    );
}
