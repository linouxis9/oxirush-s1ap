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

//! A `Connection` over SCTP on the loopback, against another one or a plain socket. Without SCTP
//! in the kernel, each test says so and ends.

use std::io;
use std::net::SocketAddr;
use std::os::fd::AsRawFd;
use std::sync::Arc;
use std::time::Duration;

use oxirush_s1ap::connection::sctp::{
    self, ConnectedSocket, InitParams, NotificationOrData, ReceivedData, SendOptions, Socket,
    SocketToAssociation,
};
use oxirush_s1ap::connection::{Connection, ConnectionError, Listener};
use oxirush_s1ap::{ErrorKind, PPID, Sender, build_s1ap, s1ap::*};

const LOOPBACK: &str = "127.0.0.1:0";

/// Returns whether the kernel has SCTP.
fn has_sctp() -> bool {
    match socket() {
        Ok(_) => true,
        Err(error) if error.raw_os_error() == Some(libc::EPROTONOSUPPORT) => {
            println!("skipped: the kernel has no SCTP");
            false
        }
        Err(error) => panic!("{error}"),
    }
}

fn socket() -> io::Result<Socket> {
    Socket::new_v4(SocketToAssociation::OneToOne)
}

/// A plain socket that listens, and its address.
fn plain_listener() -> (sctp::Listener, SocketAddr) {
    let socket = socket().unwrap();
    socket.bind(LOOPBACK.parse().unwrap()).unwrap();
    let listener = socket.listen(5).unwrap();
    let address = listener.local_addr().unwrap();
    (listener, address)
}

/// An eNB, and the plain socket of its MME.
async fn enb_and_socket() -> (Connection, ConnectedSocket) {
    let (listener, address) = plain_listener();
    let enb = Connection::connect(address).await.unwrap();
    (enb, listener.accept().await.unwrap().0)
}

async fn message(socket: &ConnectedSocket) -> ReceivedData {
    let received = tokio::time::timeout(Duration::from_secs(5), socket.recv()).await;
    match received.expect("no message in 5 s").unwrap() {
        Some(NotificationOrData::Data(message)) => message,
        other => panic!("expected a message, found {other:?}"),
    }
}

fn setup() -> S1APPDU<'static> {
    build_s1ap!(S1SetupRequest, eNBname("enb-1")).unwrap()
}

fn uplink(mme: u32, enb: u32, nas: u8) -> S1APPDU<'static> {
    build_s1ap!(
        UplinkNASTransport,
        MME_UE_S1AP_ID(mme),
        eNB_UE_S1AP_ID(enb),
        NAS_PDU(vec![nas])
    )
    .unwrap()
}

#[tokio::test]
async fn two_nodes_exchange_pdus_until_one_ends() {
    if !has_sctp() {
        return;
    }
    for address in [LOOPBACK, "[::1]:0"] {
        let listener = Listener::bind(address.parse().unwrap()).unwrap();
        let address = listener.socket().local_addr().unwrap();
        let enb = Connection::connect(address).await.unwrap();
        let (mme, peer) = listener.accept().await.unwrap();
        assert_eq!(peer, enb.socket().local_addr().unwrap());
        for side in [&enb, &mme] {
            assert!(side.socket().options().nodelay().unwrap());
        }

        let mut octets = Vec::new();
        enb.send(&setup()).await.unwrap();
        assert_eq!(mme.recv(&mut octets).await.unwrap(), Some(setup()));
        mme.send(&uplink(42, 7, 1)).await.unwrap();
        mme.send(&uplink(42, 7, 2)).await.unwrap();
        for nas in [1, 2] {
            let received = enb.recv(&mut octets).await.unwrap();
            assert_eq!(received, Some(uplink(42, 7, nas)));
        }
        drop(enb);
        assert_eq!(mme.recv(&mut octets).await.unwrap(), None);
        let error = mme.send(&uplink(42, 7, 3)).await.unwrap_err();
        assert!(
            matches!(&error, ConnectionError::Io(error) if error.kind() == io::ErrorKind::BrokenPipe),
            "{error:?}"
        );
    }
}

/// TS 36.412 clause 7. Linux gives 10 streams, so nine are for UEs.
#[tokio::test]
async fn each_side_takes_the_stream_of_its_own_identifier() {
    if !has_sctp() {
        return;
    }
    let (enb, peer) = enb_and_socket().await;
    for (pdu, stream) in [(setup(), 0), (uplink(42, 7, 0), 8)] {
        enb.send(&pdu).await.unwrap();
        let message = message(&peer).await;
        assert_eq!((message.ppid, message.stream), (PPID, stream));
        assert_eq!(message.payload, pdu.encode().unwrap());
    }

    let listener = Listener::bind(LOOPBACK.parse().unwrap()).unwrap();
    let address = listener.socket().local_addr().unwrap();
    let peer = socket().unwrap().connect(address).await.unwrap();
    let (mme, _) = listener.accept().await.unwrap();
    mme.send(&uplink(42, 7, 0)).await.unwrap();
    assert_eq!(message(&peer).await.stream, 7);
}

#[tokio::test]
async fn an_association_with_one_stream_does_not_carry_a_ue() {
    if !has_sctp() {
        return;
    }
    let (listener, address) = plain_listener();
    let socket = socket().unwrap();
    (socket.options())
        .set_init_params(InitParams::streams(1, 1))
        .unwrap();
    let enb = Connection::new(socket.connect(address).await.unwrap(), Sender::Enb).unwrap();
    let error = enb.send(&uplink(42, 7, 0)).await.unwrap_err();
    assert!(
        matches!(&error, ConnectionError::Pdu(error) if error.kind() == ErrorKind::Argument),
        "{error:?}"
    );
    enb.send(&setup()).await.unwrap();
    let (peer, _) = listener.accept().await.unwrap();
    assert_eq!(message(&peer).await.stream, 0);
}

#[tokio::test]
async fn a_message_that_is_no_pdu_does_not_end_the_association() {
    if !has_sctp() {
        return;
    }
    let (enb, peer) = enb_and_socket().await;
    let valid = setup().encode().unwrap();
    let send = |payload, ppid| peer.send(payload, SendOptions::new().ppid(ppid));
    send(&[0xff, 0xff], PPID).await.unwrap();
    send(&valid, 60).await.unwrap();
    send(&valid, PPID).await.unwrap();

    let mut octets = Vec::new();
    let error = enb.recv(&mut octets).await.unwrap_err();
    assert!(
        matches!(&error, ConnectionError::Pdu(error) if error.kind() == ErrorKind::Decode),
        "{error:?}"
    );
    assert_eq!(octets, [0xff, 0xff]);
    let error = enb.recv(&mut octets).await.unwrap_err();
    assert!(matches!(error, ConnectionError::Ppid(60)), "{error:?}");
    assert_eq!(
        error.to_string(),
        "invalid payload protocol identifier: expected 18, found 60"
    );
    assert_eq!(octets, valid);
    assert_eq!(enb.recv(&mut octets).await.unwrap(), Some(setup()));
}

#[tokio::test]
async fn an_abort_of_the_peer_is_an_error() {
    if !has_sctp() {
        return;
    }
    let (enb, peer) = enb_and_socket().await;
    peer.abort(b"").unwrap();
    let mut octets = Vec::new();
    // The association stays lost
    for _ in 0..2 {
        let error = enb.recv(&mut octets).await.unwrap_err();
        assert!(
            matches!(&error, ConnectionError::Io(error) if error.kind() == io::ErrorKind::ConnectionReset),
            "{error:?}"
        );
    }
}

/// The peer sent a message and left before the MME accepted its association.
#[tokio::test]
async fn an_association_that_ended_before_accept_still_gives_its_messages() {
    if !has_sctp() {
        return;
    }
    let listener = Listener::bind(LOOPBACK.parse().unwrap()).unwrap();
    let enb = Connection::connect(listener.socket().local_addr().unwrap());
    let enb = enb.await.unwrap();
    enb.send(&setup()).await.unwrap();
    let closed = enb.into_socket().close(Duration::from_secs(5));
    closed.await.unwrap();

    let (mme, _) = listener.accept().await.unwrap();
    let mut octets = Vec::new();
    let error = mme.send(&uplink(42, 7, 0)).await.unwrap_err();
    assert!(
        matches!(&error, ConnectionError::Io(error) if error.kind() == io::ErrorKind::BrokenPipe),
        "{error:?}"
    );
    assert_eq!(mme.recv(&mut octets).await.unwrap(), Some(setup()));
    assert_eq!(mme.recv(&mut octets).await.unwrap(), None);
}

#[tokio::test]
async fn tasks_share_a_connection() {
    if !has_sctp() {
        return;
    }
    const UES: u32 = 20;
    const EACH: u8 = 50;
    let listener = Listener::bind(LOOPBACK.parse().unwrap()).unwrap();
    let address = listener.socket().local_addr().unwrap();
    let enb = Arc::new(Connection::connect(address).await.unwrap());
    let (mme, _) = listener.accept().await.unwrap();
    for id in 0..UES {
        let enb = enb.clone();
        tokio::spawn(async move {
            for nas in 0..EACH {
                enb.send(&uplink(1, id, nas)).await.unwrap();
                tokio::task::yield_now().await;
            }
        });
    }
    // The PDUs of each UE arrive in order
    let mut next = [0; UES as usize];
    let mut octets = Vec::new();
    for _ in 0..UES * u32::from(EACH) {
        let pdu = mme.recv(&mut octets).await.unwrap().unwrap();
        let id = pdu.ue_ids().enb.unwrap();
        let nas = &mut next[id as usize];
        assert_eq!(pdu, uplink(1, id, *nas));
        *nas += 1;
    }
}

#[tokio::test]
async fn a_listener_takes_a_socket_with_options() {
    if !has_sctp() {
        return;
    }
    let socket = socket().unwrap();
    socket.bind(LOOPBACK.parse().unwrap()).unwrap();
    let default = socket.options().recv_buffer_size().unwrap();
    socket.options().set_recv_buffer_size(default / 4).unwrap();
    let listener = Listener::new(socket.listen(5).unwrap());
    let address = listener.socket().local_addr().unwrap();
    let enb = Connection::connect(address).await.unwrap();
    let (mme, _) = listener.accept().await.unwrap();
    // The association has the options of the listener
    let size = mme.socket().options().recv_buffer_size().unwrap();
    assert!(size < default, "{size} octets, {default} by default");
    let mut octets = Vec::new();
    enb.send(&setup()).await.unwrap();
    assert_eq!(mme.recv(&mut octets).await.unwrap(), Some(setup()));
}

/// Drops each packet for `socket` that begins with an ABORT, as when the host of the peer stops.
fn lose_aborts(socket: &ConnectedSocket) {
    let step = |code, jt, jf, k| libc::sock_filter { code, jt, jf, k };
    let mut program = [
        step(0x30, 0, 0, 0), // load the first octet, the type of the first chunk
        step(0x15, 0, 1, 6), // skip one step if it is not an ABORT
        step(0x06, 0, 0, 0), // drop
        step(0x06, 0, 0, u32::MAX),
    ];
    let filter = libc::sock_fprog {
        len: program.len() as _,
        filter: program.as_mut_ptr(),
    };
    // Safety: `filter` and its program live until the call returns, which copies them.
    let result = unsafe {
        libc::setsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_ATTACH_FILTER,
            (&raw const filter).cast(),
            size_of_val(&filter) as libc::socklen_t,
        )
    };
    assert_eq!(result, 0, "{}", io::Error::last_os_error());
}

/// TS 36.412 clause 7: a peer can start an established association again. The new one has other
/// numbers of streams.
#[tokio::test]
async fn a_restart_of_the_peer_is_told_and_changes_the_streams() {
    if !has_sctp() {
        return;
    }
    let (mme, peer) = {
        let listener = Listener::bind(LOOPBACK.parse().unwrap()).unwrap();
        let address = listener.socket().local_addr().unwrap();
        let peer = socket().unwrap().connect(address).await.unwrap();
        (listener.accept().await.unwrap().0, peer)
    };
    let (here, there) = (
        mme.socket().local_addr().unwrap(),
        peer.local_addr().unwrap(),
    );
    mme.send(&uplink(42, 7, 0)).await.unwrap();
    assert_eq!(message(&peer).await.stream, 7);
    lose_aborts(mme.socket());
    peer.abort(b"").unwrap();

    let peer = socket().unwrap();
    (peer.options())
        .set_init_params(InitParams::streams(4, 4))
        .unwrap();
    peer.bind(there).unwrap();
    let peer = peer.connect(here).await.unwrap();
    let options = SendOptions::new().ppid(PPID);
    peer.send(&setup().encode().unwrap(), options)
        .await
        .unwrap();

    let mut octets = Vec::new();
    let error = mme.recv(&mut octets).await.unwrap_err();
    assert!(matches!(error, ConnectionError::Restarted), "{error:?}");
    assert_eq!(mme.recv(&mut octets).await.unwrap(), Some(setup()));
    // Three streams for the UEs: 1 + 42 % 3
    mme.send(&uplink(42, 7, 0)).await.unwrap();
    assert_eq!(message(&peer).await.stream, 1);
}
