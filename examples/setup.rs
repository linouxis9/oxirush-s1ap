//! An eNB and an MME over SCTP: the S1 setup, then the first NAS message of a UE and its answer.
//!
//! Run it with `cargo run --example setup --features sctp`. It needs Linux with SCTP:
//! `sudo modprobe sctp`.

use std::error::Error;
use std::net::SocketAddr;

use oxirush_s1ap::connection::{Connection, Listener};
use oxirush_s1ap::helpers::{eutran_cgi, plmn, tai};
use oxirush_s1ap::{Bits, S1apPduKind, build_s1ap, extract_s1ap_ies, s1ap::*};

/// An ATTACH REQUEST with the IMSI of a test subscriber, and the algorithms of the UE.
const ATTACH_REQUEST: &[u8] = &[
    0x07, 0x41, 0x01, 0x08, 0x29, 0x80, 0x39, 0x00, 0x00, 0x00, 0x00, 0x10, 0x02, 0xe0, 0xe0, 0x00,
    0x04, 0x02, 0x01, 0xd0, 0x31,
];

/// An IDENTITY REQUEST for the IMSI.
const IDENTITY_REQUEST: &[u8] = &[0x07, 0x55, 0x01];

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    // A real MME listens on `oxirush_s1ap::PORT`. With port 0, the kernel chooses a free one.
    let listener = Listener::bind("127.0.0.1:0".parse()?)?;
    let address = listener.socket().local_addr()?;
    tokio::try_join!(mme(listener), enb(address))?;
    Ok(())
}

/// Answers one eNB until the eNB leaves.
async fn mme(listener: Listener) -> Result<(), Box<dyn Error>> {
    let (enb, _address) = listener.accept().await?;
    let mut octets = Vec::new();
    while let Some(pdu) = enb.recv(&mut octets).await? {
        println!("MME: {pdu}");
        match pdu.kind() {
            S1apPduKind::S1SetupRequest => enb.send(&setup_response()?).await?,
            S1apPduKind::InitialUEMessage => {
                extract_s1ap_ies!(pdu, InitialUEMessage, req enb_id: u32 = eNB_UE_S1AP_ID(id));
                let answer = build_s1ap!(
                    DownlinkNASTransport,
                    MME_UE_S1AP_ID(1u32),
                    eNB_UE_S1AP_ID(enb_id),
                    NAS_PDU(IDENTITY_REQUEST),
                )?;
                enb.send(&answer).await?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// Sets up the interface, sends the message of a UE, and leaves after the answer.
async fn enb(address: SocketAddr) -> Result<(), Box<dyn Error>> {
    let mme = Connection::connect(address).await?;
    mme.send(&setup_request()?).await?;
    let mut octets = Vec::new();
    while let Some(pdu) = mme.recv(&mut octets).await? {
        println!("eNB: {pdu}");
        match pdu.kind() {
            S1apPduKind::S1SetupResponse => mme.send(&initial_ue_message()?).await?,
            _ => break,
        }
    }
    Ok(())
}

fn setup_request() -> Result<S1APPDU<'static>, oxirush_s1ap::Error> {
    let network = plmn("208", "93")?;
    let area = SupportedTAsItem {
        tac: TAC([0, 1]),
        broadcast_plmns: BPLMNs(vec![network]),
        ie_extensions: None,
    };
    build_s1ap!(
        S1SetupRequest,
        Global_ENB_ID(GlobalENBID {
            plmn_identity: network,
            enb_id: enb_id()?,
            ie_extensions: None,
        }),
        SupportedTAs(SupportedTAs(vec![area])),
        DefaultPagingDRX(PagingDRX::v128),
    )
}

fn setup_response() -> Result<S1APPDU<'static>, oxirush_s1ap::Error> {
    let served = ServedGUMMEIsItem {
        served_plmns: ServedPLMNs(vec![plmn("208", "93")?]),
        served_group_ids: ServedGroupIDs(vec![MMEGroupID([0, 1])]),
        served_mmecs: ServedMMECs(vec![MMECode([1])]),
        ie_extensions: None,
    };
    build_s1ap!(
        S1SetupResponse,
        MMEname("mme-1"),
        ServedGUMMEIs(ServedGUMMEIs(vec![served])),
        RelativeMMECapacity(RelativeMMECapacity(255)),
    )
}

fn initial_ue_message() -> Result<S1APPDU<'static>, oxirush_s1ap::Error> {
    let network = plmn("208", "93")?;
    build_s1ap!(
        InitialUEMessage,
        eNB_UE_S1AP_ID(7u32),
        NAS_PDU(ATTACH_REQUEST),
        TAI(tai(network, [0, 1])),
        EUTRAN_CGI(eutran_cgi(network, &enb_id()?, 1)?),
        RRC_Establishment_Cause(RRCEstablishmentCause::mo_Signalling),
    )
}

fn enb_id() -> Result<ENBID, oxirush_s1ap::Error> {
    Ok(ENBID::macroENB_ID(Bits::new(0x12345, 20)?))
}
