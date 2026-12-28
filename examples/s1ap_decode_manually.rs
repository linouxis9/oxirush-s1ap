//! Builds, encodes and decodes a PDU without the macros, with the generated types only.
//!
//! The macros are shorter: see `s1ap_build_pdu.rs` and `s1ap_extract_ies.rs`.

use oxirush_s1ap::s1ap::*;
use oxirush_s1ap::{Error, decode, encode};

fn main() -> Result<(), Error> {
    // The response has the name, the GUMMEIs and the capacity of the MME.
    let plmn_identity = PLMNidentity(TBCDSTRING([0x02, 0xF8, 0x39]));
    let served_gummeis = ServedGUMMEIs(vec![ServedGUMMEIsItem::new(
        vec![plmn_identity],
        vec![MMEGroupID([0x00, 0x01])],
        vec![MMECode([0x01])],
    )]);

    // An IE has a number, a criticality and the octets of its value.
    let ies = vec![
        ProtocolIEField {
            id: ID_MMENAME,
            criticality: Criticality::Ignore,
            value: encode(&MMEname("mme-1".into()))?.into(),
        },
        ProtocolIEField {
            id: ID_SERVED_GUMMEIS,
            criticality: Criticality::Reject,
            value: encode(&served_gummeis)?.into(),
        },
        ProtocolIEField {
            id: ID_RELATIVE_MMECAPACITY,
            criticality: Criticality::Ignore,
            value: encode(&RelativeMMECapacity(255))?.into(),
        },
    ];
    let response = S1SetupResponse {
        protocol_ies: ProtocolIEContainer(ies),
    };

    // The PDU has the direction, the procedure code and the octets of the message.
    let pdu = S1APPDU::successfulOutcome(SuccessfulOutcome {
        procedure_code: ID_S1_SETUP,
        criticality: Criticality::Reject,
        value: encode(&response)?.into(),
    });
    // `pdu.encode()` does the same.
    let octets = encode(&pdu)?;
    println!("Encoded S1SetupResponse: {} octets", octets.len());

    // `S1APPDU::decode(&octets)` does the same. The PDU borrows from `octets`.
    let decoded: S1APPDU = decode(&octets)?;
    assert!(decoded.check()?.is_empty());
    println!("Decoded: {decoded}");

    // Match the direction, decode the message, then decode each known IE.
    let S1APPDU::successfulOutcome(outcome) = &decoded else {
        println!("Another direction: {}", decoded.direction());
        return Ok(());
    };
    println!("Procedure code: {}", outcome.procedure_code.0);
    println!("Criticality:    {:?}", outcome.criticality);
    let response: S1SetupResponse = decode(&outcome.value)?;
    assert_eq!(response.protocol_ies.0.len(), 3);
    for ie in &response.protocol_ies.0 {
        match ie.id {
            ID_MMENAME => {
                let name: MMEname = decode(&ie.value)?;
                println!("MME Name:       {}", name.0);
            }
            ID_RELATIVE_MMECAPACITY => {
                let capacity: RelativeMMECapacity = decode(&ie.value)?;
                println!("MME Capacity:   {}", capacity.0);
            }
            ID_SERVED_GUMMEIS => {
                let list: ServedGUMMEIs = decode(&ie.value)?;
                for item in &list.0 {
                    for plmn in &item.served_plmns.0 {
                        println!("Served GUMMEIs: PLMN {plmn}");
                    }
                }
            }
            _ => println!("Another IE:     {}", ie.id.0),
        }
    }

    assert_eq!(decoded.encode()?, octets);
    Ok(())
}
