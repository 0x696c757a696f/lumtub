//! PTP messages against byte layouts written out by hand from IEEE
//! 1588-2008 (13.3 header, 13.5 Announce, 13.6 Sync, 13.7 Follow_Up, 13.8
//! Delay_Resp, 13.10 and 13.11 the Pdelay answers), and the master played
//! against a receiver on loopback.

use super::*;

const CLOCK: u64 = 0x0011_2233_4455_6677;

/// The header as 1588 lays it out, field by field.
fn spec_header(kind: u8, length: u16, flags: u16, seq: u16, control: u8, log: u8) -> Vec<u8> {
    let mut h = vec![0x10 | kind, 0x02];
    h.extend(length.to_be_bytes());
    h.extend([0x00, 0x00]); // domainNumber, reserved
    h.extend(flags.to_be_bytes());
    h.extend([0u8; 8]); // correctionField
    h.extend([0u8; 4]); // reserved
    h.extend([0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x00, 0x01]);
    h.extend(seq.to_be_bytes());
    h.push(control);
    h.push(log);
    assert_eq!(h.len(), 34);
    h
}

#[test]
fn sync_and_follow_up_match_the_spec() {
    let mut want = spec_header(0x0, 44, 0x0608, 0x0102, 0x00, 0xfd);
    want.extend([0u8; 10]);
    assert_eq!(sync(CLOCK, 0x0102).to_vec(), want);

    let mut want = spec_header(0x8, 44, 0x0408, 0x0102, 0x02, 0xfd);
    want.extend([0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]);
    let sent = Duration::new(0x0102_0304, 0x0506_0708);
    assert_eq!(follow_up(CLOCK, 0x0102, sent).to_vec(), want);
    let read = read(&want).unwrap();
    assert_eq!(read.kind, Kind::FollowUp);
    assert_eq!(read.time, Some(sent));
    assert_eq!(read.seq, 0x0102);
    assert_eq!(read.transport, 1);
    assert_eq!(read.log_interval, -3);
    assert_eq!(
        read.source,
        PortIdentity {
            clock: CLOCK,
            port: 1
        }
    );
}

#[test]
fn announce_matches_the_spec() {
    let mut want = spec_header(0xb, 76, 0x0408, 9, 0x05, 0x00);
    want.extend([0u8; 10]); // originTimestamp
    want.extend([0x00, 0x00]); // currentUtcOffset
    want.push(0x00); // reserved
    want.push(128); // grandmasterPriority1
    want.extend([248, 0xfe, 0xff, 0xff]); // class, accuracy, variance
    want.push(128); // grandmasterPriority2
    want.extend(CLOCK.to_be_bytes()); // grandmasterIdentity
    want.extend([0x00, 0x00]); // stepsRemoved
    want.push(0xa0); // timeSource
    want.extend([0x00, 0x08, 0x00, 0x08]); // PATH_TRACE, 8 bytes
    want.extend(CLOCK.to_be_bytes());
    assert_eq!(announce(CLOCK, 9).to_vec(), want);
    let read = read(&want).unwrap();
    assert_eq!(read.grandmaster, Some((CLOCK, 128)));
}

/// A Delay_Req as a receiver sends it, written by hand.
fn delay_request(kind: u8, seq: u16) -> Vec<u8> {
    let mut r = vec![0x10 | kind, 0x02, 0x00, 44, 0x00, 0x00, 0x04, 0x00];
    r.extend([0u8; 12]);
    r.extend([0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff, 0x00, 0x11, 0x80, 0x05]);
    r.extend(seq.to_be_bytes());
    r.extend([0x01, 0x7f]);
    r.extend([0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x06]);
    r
}

#[test]
fn delay_requests_are_read_and_answered() {
    let request = read(&delay_request(0x1, 7)).unwrap();
    assert_eq!(request.kind, Kind::DelayReq);
    assert_eq!(request.time, Some(Duration::new(5, 6)));
    assert_eq!(
        request.source,
        PortIdentity {
            clock: 0xaabb_ccdd_eeff_0011,
            port: 0x8005
        }
    );
    let came = Duration::new(0x0a, 0x0b);
    let mut want = spec_header(0x9, 54, 0x0408, 7, 0x03, 0xfd);
    want.extend([0, 0, 0, 0, 0, 0x0a, 0, 0, 0, 0x0b]);
    want.extend([0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff, 0x00, 0x11, 0x80, 0x05]);
    let resp = answer(CLOCK, Kind::DelayResp, &request, came);
    assert_eq!(resp.to_vec(), want);
    assert_eq!(read(&resp).unwrap().requester, Some(request.source));

    let peer = read(&delay_request(0x2, 8)).unwrap();
    let resp = answer(CLOCK, Kind::PdelayResp, &peer, came);
    assert_eq!(resp[..2], [0x13, 0x02]);
    assert_eq!(resp[6..8], [0x06, 0x08], "two-step");
    assert_eq!(resp[32..34], [0x05, 0x7f]);
    let follow = answer(CLOCK, Kind::PdelayRespFollowUp, &peer, came);
    assert_eq!(follow[0], 0x1a);
    assert_eq!(read(&follow).unwrap().requester, Some(peer.source));
}

#[test]
fn bad_messages_are_refused() {
    let good = delay_request(0x1, 1);
    assert!(read(&good[..43]).is_none(), "cut short");
    let mut v1 = good.clone();
    v1[1] = 0x01;
    assert!(read(&v1).is_none(), "version 1");
    let mut long = good.clone();
    long[2..4].copy_from_slice(&400u16.to_be_bytes());
    assert!(read(&long).is_none(), "longer than sent");
    let mut short = good.clone();
    short[2..4].copy_from_slice(&20u16.to_be_bytes());
    assert!(read(&short).is_none(), "shorter than a header");
    let mut unknown = good.clone();
    unknown[0] = 0x14;
    assert!(read(&unknown).is_none(), "a reserved kind");
    let mut nanos = good;
    nanos[38..44].copy_from_slice(&[0, 0, 0x3b, 0x9a, 0xca, 0x00]);
    assert_eq!(read(&nanos).unwrap().time, None, "a billion nanoseconds");
    assert!(read(&[]).is_none());
}

#[test]
fn timestamps_keep_48_bits_of_seconds() {
    let t = Duration::new(0xffff_ffff_ffff, 999_999_999);
    assert_eq!(read_timestamp(&timestamp(t)), Some(t));
    assert_eq!(
        timestamp(Duration::new(1, 2)),
        [0, 0, 0, 0, 0, 1, 0, 0, 0, 2]
    );
    // PTP and NTP time are one clock.
    let now = Instant::now();
    let ntp = rtp::ntp_at(now);
    let ptp = time_at(now);
    assert!(((ntp >> 32) as i64 - 0x83aa_7e80 - ptp.as_secs() as i64).abs() <= 1);
}

#[test]
fn the_identity_is_steady_and_valid() {
    let id = clock_identity();
    assert_eq!(id, clock_identity());
    assert!(id != 0 && id != u64::MAX);
}

/// A receiver on loopback: the master announces, syncs in two steps with
/// matching sequence numbers and a time on our clock, and answers a
/// Delay_Req from it but not from a stranger.
#[test]
fn the_master_keeps_a_peer_in_time() {
    let event = UdpSocket::bind("127.0.0.1:0").unwrap();
    let general = UdpSocket::bind("127.0.0.1:0").unwrap();
    for s in [&event, &general] {
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    }
    let ports = Ports {
        local_event: 0,
        local_general: 0,
        peer_event: event.local_addr().unwrap().port(),
        peer_general: general.local_addr().unwrap().port(),
    };
    let localhost: IpAddr = "127.0.0.1".parse().unwrap();
    let master = Master::shared(ports, &[localhost, "::1".parse().unwrap()]).unwrap();
    assert_eq!(master.peers.lock().unwrap().as_slice(), [localhost]);
    let again = Master::shared(ports, &[localhost]).unwrap();
    assert!(
        Arc::ptr_eq(&master, &again),
        "one master for one set of ports"
    );
    drop(again);

    let mut packet = [0u8; 256];
    let (n, master_event) = event.recv_from(&mut packet).unwrap();
    let sync_message = read(&packet[..n]).unwrap();
    assert_eq!(sync_message.kind, Kind::Sync);
    assert_ne!(sync_message.flags & 0x0200, 0, "two-step");
    assert_eq!(sync_message.source.clock, master.clock);
    let (mut announced, mut followed) = (false, None);
    while !(announced && followed.is_some()) {
        let n = general.recv(&mut packet).unwrap();
        let m = read(&packet[..n]).unwrap();
        match m.kind {
            Kind::Announce => {
                announced = true;
                assert_eq!(m.grandmaster, Some((master.clock, 128)));
            }
            Kind::FollowUp if m.seq == sync_message.seq => followed = m.time,
            _ => {}
        }
    }
    let sent = followed.unwrap();
    let now = time_at(Instant::now());
    assert!(
        now >= sent && now - sent < Duration::from_secs(1),
        "{sent:?} {now:?}"
    );

    // A stranger's request goes unanswered; the peer's is answered.
    let stranger = UdpSocket::bind("127.0.0.2:0");
    if let Ok(stranger) = stranger {
        stranger
            .send_to(&delay_request(0x1, 41), master_event)
            .unwrap();
    }
    event
        .send_to(&delay_request(0x1, 42), master_event)
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        assert!(Instant::now() < deadline, "no Delay_Resp");
        let n = general.recv(&mut packet).unwrap();
        let m = read(&packet[..n]).unwrap();
        if m.kind == Kind::DelayResp {
            assert_eq!(m.seq, 42);
            assert_eq!(m.requester.unwrap().port, 0x8005);
            break;
        }
    }
    drop(master);
}

/// A port another program holds (another PTP daemon, or Windows Time) is
/// an error to fall back on, not a panic; so is a privileged port.
#[test]
fn a_taken_port_is_an_error() {
    let taken = UdpSocket::bind("0.0.0.0:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    let ports = Ports {
        local_event: port,
        local_general: 0,
        peer_event: 9,
        peer_general: 9,
    };
    assert!(Master::shared(ports, &["127.0.0.1".parse().unwrap()]).is_err());
}
