//! The keys of S1AP that `Debug` prints by their length alone: K_eNB and the next hop
//! NH, which are a `SecurityKey`, as the generator is told. TOY, the protocol of the
//! tests of oxirush-aper, has the tests of how a key and what holds one print.

use oxirush_s1ap::s1ap::*;
use oxirush_s1ap::{Error, build_s1ap};

/// A key of which every octet is `5a`, and one of which every octet is `a5`.
const KENB: [u8; 32] = [0x5a; 32];
const NH: [u8; 32] = [0xa5; 32];

/// What `Debug` printed has no four octets of either key in hexadecimal, in either
/// case, nor as numbers.
fn has_no_key(printed: &str) -> bool {
    let lower = printed.to_ascii_lowercase();
    !["5a5a5a5a", "a5a5a5a5", "90, 90, 90", "165, 165, 165"]
        .iter()
        .any(|key| lower.contains(key))
}

#[test]
fn debug_of_a_message_with_a_key_shows_the_length_of_its_octets() -> Result<(), Error> {
    // An INITIAL CONTEXT SETUP REQUEST with K_eNB
    let pdu = build_s1ap!(REJECT InitialContextSetupRequest,
        REJECT MME_UE_S1AP_ID(1u32),
        REJECT eNB_UE_S1AP_ID(7u32),
        REJECT SecurityKey(SecurityKey::from(KENB)),
    )?;
    let octets = pdu.encode()?;
    assert!(hex::encode(&octets).contains(&"5a".repeat(32)));
    let printed = format!("{:?} {:?}", S1APPDU::decode(&octets)?, pdu.protocol_ies()?);
    assert!(has_no_key(&printed));
    assert!(printed.contains("value: 32 octets"));
    Ok(())
}

#[test]
fn debug_of_a_message_with_a_security_context_shows_no_next_hop() -> Result<(), Error> {
    // A PATH SWITCH REQUEST ACKNOWLEDGE with the next hop NH
    let context = SecurityContext {
        next_hop_chaining_count: 1,
        next_hop_parameter: SecurityKey::from(NH),
        ie_extensions: None,
    };
    let pdu = build_s1ap!(REJECT PathSwitchRequestAcknowledge,
        IGNORE MME_UE_S1AP_ID(1u32),
        IGNORE eNB_UE_S1AP_ID(7u32),
        REJECT SecurityContext(context),
    )?;
    assert!(hex::encode(pdu.encode()?).contains(&"a5".repeat(32)));
    let printed = format!("{pdu:?} {:?}", pdu.protocol_ies()?);
    assert!(has_no_key(&printed));
    assert!(printed.contains("id: ProtocolIEID(40), criticality: Reject, value: 33 octets"));
    Ok(())
}

/// Debug hides opaque bodies even when the procedure does not allow the IE.
#[test]
fn an_unexpected_key_stays_out_of_debug_output() -> Result<(), Error> {
    let pdu = build_s1ap!(S1SetupRequest,
        REJECT SecurityKey(SecurityKey::from(KENB)),
    )?;
    let fields = pdu.protocol_ies()?;
    assert_eq!(fields.0.len(), 1);
    let value = &fields.0[0].value;
    assert_eq!(value.len(), 32);
    assert!(has_no_key(&format!("{pdu:?} {fields:?} {value:?}")));
    Ok(())
}

#[cfg(feature = "inspect")]
#[test]
fn an_invalid_hex_digit_never_quotes_the_key_prefix() {
    use oxirush_s1ap::tree;
    let input = |text: String| {
        tree!({
            "message": "InitialContextSetupRequest",
            "ies": [{"SecurityKey": text}],
        })
    };
    let mut value = hex::encode(KENB);
    assert!(S1APPDU::from_tree(&input(value.clone())).is_ok());
    value.pop();
    value.push('g');
    let Err(error) = S1APPDU::from_tree(&input(value)) else {
        panic!("invalid hexadecimal input was accepted");
    };
    assert!(has_no_key(&format!("{error} {error:?}")));
}
