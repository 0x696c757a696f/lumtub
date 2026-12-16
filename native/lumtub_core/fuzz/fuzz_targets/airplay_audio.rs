//! What reaches the AirPlay audio sender from outside: packets on its
//! control and timing ports, a speaker's answer to the stream SETUP, audio
//! packets as the test receivers open them, and the sound it decodes.
#![no_main]
use libfuzzer_sys::fuzz_target;
use lumtub_core::airplay::decode::{Fed, Feed};
use lumtub_core::airplay::{rtp, speaker};

fuzz_target!(|data: &[u8]| {
    let _ = rtp::read_resend(data);
    let _ = rtp::timing_reply(data, 1, 2);
    let _ = rtp::resent_packet(data);
    let _ = rtp::open_audio(&rtp::StreamKey::new(&[1; 32]), data);
    let _ = speaker::stream_ports(data);
    let _ = lumtub_core::airplay::alac::decode_verbatim(data);
    let feed = Feed::bytes(data.to_vec(), 0);
    while let Ok(fed) = feed.packets.recv() {
        if !matches!(fed, Fed::Audio(_)) {
            break;
        }
    }
});
