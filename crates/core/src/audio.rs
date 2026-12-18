//! Audio helpers shared by all backends (pure, testable anywhere).

/// Encode 16 kHz mono i16 samples as a WAV file.
pub fn wav_from_pcm16(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + data_len as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data_len).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM
    w.extend_from_slice(&1u16.to_le_bytes()); // mono
    w.extend_from_slice(&sample_rate.to_le_bytes());
    w.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        w.extend_from_slice(&s.to_le_bytes());
    }
    w
}

/// Energy-based end-of-speech detector for push-to-talk-less capture.
/// Feed frames; returns true once speech was heard and then `silence_ms` of quiet.
pub struct Vad {
    pub threshold: f32,
    pub silence_ms: u32,
    heard: bool,
    quiet_ms: u32,
}

impl Vad {
    pub fn new(threshold: f32, silence_ms: u32) -> Self {
        Self { threshold, silence_ms, heard: false, quiet_ms: 0 }
    }
    pub fn feed(&mut self, frame: &[i16], sample_rate: u32) -> bool {
        if frame.is_empty() {
            return false;
        }
        let rms = (frame.iter().map(|s| (*s as f32 / 32768.0).powi(2)).sum::<f32>() / frame.len() as f32).sqrt();
        let ms = (frame.len() as u32 * 1000) / sample_rate;
        if rms >= self.threshold {
            self.heard = true;
            self.quiet_ms = 0;
        } else if self.heard {
            self.quiet_ms += ms;
        }
        self.heard && self.quiet_ms >= self.silence_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_is_valid() {
        let w = wav_from_pcm16(&[0, 1, -1, 100], 16000);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(w.len(), 44 + 8);
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), 16000);
    }

    #[test]
    fn vad_detects_end_of_speech() {
        let mut v = Vad::new(0.05, 300);
        let quiet = vec![0i16; 1600]; // 100ms
        let loud: Vec<i16> = (0..1600).map(|i| if i % 2 == 0 { 8000 } else { -8000 }).collect();
        assert!(!v.feed(&quiet, 16000), "silence before speech never ends");
        assert!(!v.feed(&loud, 16000));
        assert!(!v.feed(&quiet, 16000));
        assert!(!v.feed(&quiet, 16000));
        assert!(v.feed(&quiet, 16000), "300ms of quiet after speech ends it");
    }
}
