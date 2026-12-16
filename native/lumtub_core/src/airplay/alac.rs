//! Apple Lossless frames as AirPlay receivers take them: 352 stereo frames
//! of 16-bit samples, written uncompressed ("verbatim", the escape flag
//! set), which every ALAC decoder reads. The audio is not made smaller, but
//! it needs no encoder and costs almost nothing to write.

/// Frames (one sample per channel) in each packet.
pub const FRAMES: usize = 352;
/// Channels: left and right.
pub const CHANNELS: usize = 2;
/// Samples in each packet, interleaved left, right.
pub const SAMPLES: usize = FRAMES * CHANNELS;
/// The sample rate.
pub const RATE: u32 = 44_100;

/// Bytes of one encoded frame: a 23-bit header, the samples and a 3-bit
/// end tag, rounded up to a whole byte.
pub const FRAME_BYTES: usize = (23 + SAMPLES * 16 + 3).div_ceil(8);

/// Writes bits most significant first.
struct Bits {
    out: Vec<u8>,
    /// Bits used in the last byte, 0 to 7.
    used: u32,
}

impl Bits {
    fn with_capacity(bytes: usize) -> Bits {
        Bits {
            out: Vec::with_capacity(bytes),
            used: 0,
        }
    }

    /// Appends the low `count` bits of `value` (at most 32).
    fn put(&mut self, value: u32, count: u32) {
        for i in (0..count).rev() {
            if self.used == 0 {
                self.out.push(0);
            }
            let bit = ((value >> i) & 1) as u8;
            if let Some(last) = self.out.last_mut() {
                *last |= bit << (7 - self.used);
            }
            self.used = (self.used + 1) % 8;
        }
    }
}

/// One packet of interleaved stereo samples as an uncompressed ALAC
/// frame. Fewer than [SAMPLES] samples are padded with silence; more are
/// cut.
pub fn encode(samples: &[i16]) -> Vec<u8> {
    let mut bits = Bits::with_capacity(FRAME_BYTES);
    // A channel pair element (ID_CPE = 1), instance 0.
    bits.put(1, 3);
    bits.put(0, 4);
    // 12 unused bits, no sample count (the frame is whole), no shifted
    // bytes, and the escape flag: the samples follow as they are.
    bits.put(0, 12);
    bits.put(0, 1);
    bits.put(0, 2);
    bits.put(1, 1);
    for i in 0..SAMPLES {
        let sample = samples.get(i).copied().unwrap_or(0);
        bits.put(u32::from(sample as u16), 16);
    }
    // The end element (ID_END = 7).
    bits.put(7, 3);
    bits.out
}

/// The `ALACSpecificConfig` ("magic cookie") describing these frames, as a
/// container keeps it next to the audio.
pub fn magic_cookie() -> [u8; 24] {
    let mut out = [0u8; 24];
    out[0..4].copy_from_slice(&(FRAMES as u32).to_be_bytes());
    // Compatible version 0, 16 bits, the encoder's usual rice parameters
    // (pb 40, mb 10, kb 14), 2 channels.
    out[4..10].copy_from_slice(&[0, 16, 40, 10, 14, CHANNELS as u8]);
    out[10..12].copy_from_slice(&255u16.to_be_bytes());
    out[12..16].copy_from_slice(&(FRAME_BYTES as u32).to_be_bytes());
    out[16..20].copy_from_slice(&0u32.to_be_bytes());
    out[20..24].copy_from_slice(&RATE.to_be_bytes());
    out
}

/// Reads a frame [encode] wrote back into samples; None for anything else.
/// For tests and the test receivers.
pub fn decode_verbatim(frame: &[u8]) -> Option<Vec<i16>> {
    let bit = |at: usize| -> Option<u32> {
        let byte = frame.get(at / 8)?;
        Some(u32::from((byte >> (7 - at % 8)) & 1))
    };
    let read = |at: usize, count: usize| -> Option<u32> {
        let mut value = 0;
        for i in 0..count {
            value = value << 1 | bit(at + i)?;
        }
        Some(value)
    };
    if read(0, 3)? != 1 || read(19, 1)? != 0 || read(22, 1)? != 1 {
        return None;
    }
    let mut out = Vec::with_capacity(SAMPLES);
    for i in 0..SAMPLES {
        out.push(read(23 + i * 16, 16)? as u16 as i16);
    }
    (read(23 + SAMPLES * 16, 3)? == 7).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_header_samples_and_end_tag() {
        let mut samples = vec![0i16; SAMPLES];
        samples[0] = 0x1234;
        samples[1] = -2;
        let frame = encode(&samples);
        assert_eq!(frame.len(), FRAME_BYTES);
        assert_eq!(FRAME_BYTES, 1412);
        // 001 0000 000000000000 0 00 1, then the samples from bit 23:
        // 0x1234 is 0001 0010 0011 0100 and -2 starts with a one.
        assert_eq!(frame[..5], [0x20, 0x00, 0x02, 0x24, 0x69]);
        assert_eq!(decode_verbatim(&frame).unwrap(), samples);
        // The end tag: three ones right after the last sample (bit 11287),
        // then zeros to the byte's end.
        assert_eq!(frame[1410] & 1, 1);
        assert_eq!(frame[1411], 0b1100_0000);
    }

    #[test]
    fn pads_short_packets_with_silence() {
        let frame = encode(&[5, 6]);
        let back = decode_verbatim(&frame).unwrap();
        assert_eq!(back[..2], [5, 6]);
        assert!(back[2..].iter().all(|&s| s == 0));
    }

    #[test]
    fn cookie_names_the_format() {
        let c = magic_cookie();
        assert_eq!(u32::from_be_bytes(c[0..4].try_into().unwrap()), 352);
        assert_eq!(c[5], 16);
        assert_eq!(c[9], 2);
        assert_eq!(u32::from_be_bytes(c[20..24].try_into().unwrap()), 44_100);
    }

    /// The frames in a CAF file with the magic cookie, as a known-good
    /// decoder (ffmpeg, when installed) reads them back to the same PCM.
    #[test]
    fn ffmpeg_decodes_the_frames() {
        let packets: Vec<Vec<i16>> = (0..20)
            .map(|p| {
                (0..SAMPLES)
                    .map(|i| ((p * 7919 + i * 104_729) % 65_536) as u16 as i16)
                    .collect()
            })
            .collect();
        let frames: Vec<Vec<u8>> = packets.iter().map(|p| encode(p)).collect();
        let chunk = |kind: &[u8; 4], body: &[u8]| -> Vec<u8> {
            [&kind[..], &(body.len() as i64).to_be_bytes(), body].concat()
        };
        let mut desc = Vec::new();
        desc.extend_from_slice(&f64::from(RATE).to_be_bytes());
        desc.extend_from_slice(b"alac");
        for value in [1u32, 0, FRAMES as u32, CHANNELS as u32, 0] {
            desc.extend_from_slice(&value.to_be_bytes());
        }
        let mut table = Vec::new();
        table.extend_from_slice(&(frames.len() as i64).to_be_bytes());
        table.extend_from_slice(&((frames.len() * FRAMES) as i64).to_be_bytes());
        table.extend_from_slice(&[0; 8]);
        for f in &frames {
            let n = f.len();
            assert!(n < 1 << 14);
            table.extend_from_slice(&[0x80 | (n >> 7) as u8, (n & 0x7f) as u8]);
        }
        let mut data = vec![0u8; 4];
        for f in &frames {
            data.extend_from_slice(f);
        }
        let caf = [
            &b"caff\x00\x01\x00\x00"[..],
            &chunk(b"desc", &desc),
            &chunk(b"kuki", &magic_cookie()),
            &chunk(b"pakt", &table),
            &chunk(b"data", &data),
        ]
        .concat();
        let dir = std::env::temp_dir().join(format!("lumtub-alac-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.caf");
        std::fs::write(&file, caf).unwrap();
        let out = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(&file)
            .args(["-f", "s16le", "-"])
            .output();
        let _ = std::fs::remove_dir_all(&dir);
        let Ok(out) = out else {
            return;
        };
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let pcm: Vec<i16> = out
            .stdout
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b))
            .collect();
        assert_eq!(pcm, packets.concat());
    }
}
