//! Microphone capture (WASAPI via cpal) until the speaker stops talking.

use chalao_core::audio::Vad;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Sample, SampleFormat};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Record one utterance, returned as 16 kHz mono i16. Gives up after `max_secs`.
pub fn record_utterance(max_secs: u64) -> Result<Vec<i16>, String> {
    let host = cpal::default_host();
    let dev = host.default_input_device().ok_or("no microphone found")?;
    let cfg = dev.default_input_config().map_err(|e| format!("microphone config: {e}"))?;
    let rate = cfg.sample_rate().0;
    let ch = cfg.channels() as usize;
    let buf: Arc<Mutex<Vec<i16>>> = Arc::new(Mutex::new(Vec::new()));
    let err_fn = |e| eprintln!("microphone error: {e}");

    fn push<T: Sample>(data: &[T], ch: usize, out: &Mutex<Vec<i16>>)
    where
        i16: cpal::FromSample<T>,
    {
        let mut o = out.lock().unwrap();
        for frame in data.chunks(ch) {
            let sum: i32 = frame.iter().map(|s| i16::from_sample(*s) as i32).sum();
            o.push((sum / ch as i32) as i16);
        }
    }

    let stream_cfg: cpal::StreamConfig = cfg.clone().into();
    let b2 = buf.clone();
    let stream = match cfg.sample_format() {
        SampleFormat::F32 => dev.build_input_stream(&stream_cfg, move |d: &[f32], _| push(d, ch, &b2), err_fn, None),
        SampleFormat::I16 => dev.build_input_stream(&stream_cfg, move |d: &[i16], _| push(d, ch, &b2), err_fn, None),
        SampleFormat::U16 => dev.build_input_stream(&stream_cfg, move |d: &[u16], _| push(d, ch, &b2), err_fn, None),
        f => return Err(format!("unsupported microphone format {f:?}")),
    }
    .map_err(|e| format!("cannot open microphone: {e}"))?;
    stream.play().map_err(|e| format!("cannot start microphone: {e}"))?;

    let mut vad = Vad::new(0.02, 900);
    let start = Instant::now();
    let mut fed = 0usize;
    let frame = (rate / 50) as usize; // 20 ms
    loop {
        std::thread::sleep(Duration::from_millis(20));
        let snapshot: Vec<i16> = {
            let b = buf.lock().unwrap();
            b[fed..].to_vec()
        };
        let mut ended = false;
        for f in snapshot.chunks_exact(frame) {
            fed += frame;
            if vad.feed(f, rate) {
                ended = true;
                break;
            }
        }
        if ended || start.elapsed() > Duration::from_secs(max_secs) {
            break;
        }
    }
    drop(stream);
    let raw = buf.lock().unwrap().clone();
    if raw.len() < (rate / 4) as usize {
        return Err("heard nothing".into());
    }
    Ok(resample_16k(&raw, rate))
}

fn resample_16k(x: &[i16], rate: u32) -> Vec<i16> {
    if rate == 16000 {
        return x.to_vec();
    }
    let ratio = rate as f64 / 16000.0;
    let n = (x.len() as f64 / ratio) as usize;
    (0..n)
        .map(|i| {
            let p = i as f64 * ratio;
            let i0 = p as usize;
            let i1 = (i0 + 1).min(x.len() - 1);
            let f = p - i0 as f64;
            (x[i0] as f64 * (1.0 - f) + x[i1] as f64 * f) as i16
        })
        .collect()
}
