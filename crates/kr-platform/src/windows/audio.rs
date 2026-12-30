//! Real-time WASAPI loopback audio beat listener.
//!
//! Captures the default Windows output device on a lightweight background
//! thread without external audio crates, runs `kr_core::beat::BeatStream`,
//! and publishes the strongest pending beat via a lock-free `AtomicU32`.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use kr_core::beat::BeatStream;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX,
    WAVEFORMATEXTENSIBLE, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::core::GUID;

use crate::traits::BeatListener;

const WAVE_FORMAT_PCM: u16 = 1;
const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
const REFTIMES_PER_100MS: i64 = 1_000_000;

// KSDATAFORMAT_SUBTYPE_IEEE_FLOAT {00000003-0000-0010-8000-00aa00389b71}
const SUBTYPE_IEEE_FLOAT: GUID = GUID::from_u128(0x0000_0003_0000_0010_8000_00aa_0038_9b71);
// KSDATAFORMAT_SUBTYPE_PCM {00000001-0000-0010-8000-00aa00389b71}
const SUBTYPE_PCM: GUID = GUID::from_u128(0x0000_0001_0000_0010_8000_00aa_0038_9b71);

#[derive(Debug, Clone, Copy)]
enum SampleFmt {
    F32,
    I16,
    I32,
}

pub struct WasapiBeatListener {
    running: Arc<AtomicBool>,
    active: Arc<AtomicBool>,
    wake: Arc<(Mutex<()>, Condvar)>,
    pending_bits: Arc<AtomicU32>,
    worker: Option<JoinHandle<()>>,
}

impl WasapiBeatListener {
    pub fn start() -> Result<Self, String> {
        let running = Arc::new(AtomicBool::new(true));
        // Start parked until beat rendering is actually enabled and playing.
        let active = Arc::new(AtomicBool::new(false));
        let wake = Arc::new((Mutex::new(()), Condvar::new()));
        let pending_bits = Arc::new(AtomicU32::new(0));
        let run_bg = Arc::clone(&running);
        let act_bg = Arc::clone(&active);
        let wake_bg = Arc::clone(&wake);
        let beat_bg = Arc::clone(&pending_bits);

        let worker = thread::Builder::new()
            .name("kr-wasapi-beat".to_owned())
            .spawn(move || {
                run_capture_loop(run_bg, act_bg, wake_bg, beat_bg);
            })
            .map_err(|err| format!("Failed to spawn WASAPI beat thread: {err}"))?;

        Ok(Self {
            running,
            active,
            wake,
            pending_bits,
            worker: Some(worker),
        })
    }
}

impl BeatListener for WasapiBeatListener {
    fn poll_beat(&mut self) -> Option<f32> {
        let bits = self.pending_bits.swap(0, Ordering::AcqRel);
        if bits == 0 {
            return None;
        }
        let val = f32::from_bits(bits);
        (val > 0.0 && val.is_finite()).then_some(val)
    }

    fn set_active(&mut self, active: bool) {
        if self.active.swap(active, Ordering::AcqRel) != active {
            if !active {
                self.pending_bits.store(0, Ordering::Release);
            }
            if let Ok(_guard) = self.wake.0.lock() {
                self.wake.1.notify_all();
            }
        }
    }
}

impl Drop for WasapiBeatListener {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.active.store(false, Ordering::Release);
        if let Ok(_guard) = self.wake.0.lock() {
            self.wake.1.notify_all();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn detect_format(fmt: *const WAVEFORMATEX) -> Option<(u32, usize, SampleFmt)> {
    unsafe {
        let wf = &*fmt;
        let rate = wf.nSamplesPerSec;
        if wf.nChannels == 0 {
            return None;
        }
        let channels = wf.nChannels as usize;
        let bits = wf.wBitsPerSample;
        let kind = match wf.wFormatTag {
            WAVE_FORMAT_IEEE_FLOAT if bits == 32 => SampleFmt::F32,
            WAVE_FORMAT_PCM if bits == 16 => SampleFmt::I16,
            WAVE_FORMAT_PCM if bits == 32 => SampleFmt::I32,
            WAVE_FORMAT_EXTENSIBLE if wf.cbSize >= 22 => {
                let ext = &*(fmt as *const WAVEFORMATEXTENSIBLE);
                let sub = ext.SubFormat;
                if sub == SUBTYPE_IEEE_FLOAT && bits == 32 {
                    SampleFmt::F32
                } else if sub == SUBTYPE_PCM && bits == 16 {
                    SampleFmt::I16
                } else if sub == SUBTYPE_PCM && bits == 32 {
                    SampleFmt::I32
                } else {
                    return None;
                }
            }
            _ => return None,
        };
        Some((rate, channels, kind))
    }
}

fn store_max_beat(slot: &AtomicU32, strength: f32) {
    let mut cur = slot.load(Ordering::Relaxed);
    loop {
        let cur_val = if cur == 0 { 0.0 } else { f32::from_bits(cur) };
        if strength <= cur_val {
            break;
        }
        match slot.compare_exchange_weak(
            cur,
            strength.to_bits(),
            Ordering::Release,
            Ordering::Relaxed,
        ) {
            Ok(_) => break,
            Err(next) => cur = next,
        }
    }
}

fn run_capture_loop(
    running: Arc<AtomicBool>,
    active: Arc<AtomicBool>,
    wake: Arc<(Mutex<()>, Condvar)>,
    pending_bits: Arc<AtomicU32>,
) {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let com_ok = hr.is_ok();
        let started = Instant::now();

        while running.load(Ordering::Relaxed) {
            if !active.load(Ordering::Acquire) {
                if let Ok(guard) = wake.0.lock()
                    && running.load(Ordering::Relaxed)
                    && !active.load(Ordering::Acquire)
                {
                    drop(wake.1.wait(guard));
                }
                continue;
            }
            if capture_session(&running, &active, &pending_bits, started).is_err()
                && running.load(Ordering::Relaxed)
                && active.load(Ordering::Acquire)
                && let Ok(guard) = wake.0.lock()
            {
                // Retry calmly if default audio device changes or none is ready.
                drop(wake.1.wait_timeout(guard, Duration::from_secs(2)));
            }
        }

        if com_ok {
            CoUninitialize();
        }
    }
}

unsafe fn capture_session(
    running: &AtomicBool,
    active: &AtomicBool,
    pending_bits: &AtomicU32,
    started: Instant,
) -> Result<(), ()> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|_| ())?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|_| ())?;
        let audio_client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(|_| ())?;
        let mix_fmt = audio_client.GetMixFormat().map_err(|_| ())?;
        let parsed = detect_format(mix_fmt);
        let Some((rate, channels, sample_fmt)) = parsed else {
            CoTaskMemFree(Some(mix_fmt.cast()));
            return Err(());
        };

        let init_res = audio_client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            REFTIMES_PER_100MS,
            0,
            mix_fmt,
            None,
        );
        CoTaskMemFree(Some(mix_fmt.cast()));
        init_res.map_err(|_| ())?;

        let capture: IAudioCaptureClient = audio_client.GetService().map_err(|_| ())?;
        audio_client.Start().map_err(|_| ())?;

        let mut stream = BeatStream::new(rate);
        let mut mono = Vec::<f32>::with_capacity(2048);

        while running.load(Ordering::Relaxed) && active.load(Ordering::Acquire) {
            let Ok(mut packet_frames) = capture.GetNextPacketSize() else {
                let _ = audio_client.Stop();
                return Err(());
            };
            if packet_frames == 0 {
                thread::sleep(Duration::from_millis(10));
                continue;
            }
            while packet_frames > 0
                && running.load(Ordering::Relaxed)
                && active.load(Ordering::Acquire)
            {
                let mut data_ptr = std::ptr::null_mut();
                let mut frames_read = 0u32;
                let mut flags = 0u32;
                if capture
                    .GetBuffer(&mut data_ptr, &mut frames_read, &mut flags, None, None)
                    .is_err()
                {
                    let _ = audio_client.Stop();
                    return Err(());
                }

                mono.clear();
                if (flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) == 0
                    && !data_ptr.is_null()
                    && frames_read > 0
                {
                    let fcount = frames_read as usize;
                    mono.reserve(fcount);
                    let inv_ch = 1.0 / channels as f32;
                    match sample_fmt {
                        SampleFmt::F32 => {
                            let slice = std::slice::from_raw_parts(
                                data_ptr as *const f32,
                                fcount * channels,
                            );
                            for frame in slice.chunks_exact(channels) {
                                let sum: f32 = frame.iter().copied().sum();
                                mono.push(sum * inv_ch);
                            }
                        }
                        SampleFmt::I16 => {
                            let slice = std::slice::from_raw_parts(
                                data_ptr as *const i16,
                                fcount * channels,
                            );
                            let inv = inv_ch / 32_768.0;
                            for frame in slice.chunks_exact(channels) {
                                let sum: f32 = frame.iter().map(|&v| v as f32).sum();
                                mono.push(sum * inv);
                            }
                        }
                        SampleFmt::I32 => {
                            let slice = std::slice::from_raw_parts(
                                data_ptr as *const i32,
                                fcount * channels,
                            );
                            let inv = inv_ch / 2_147_483_648.0;
                            for frame in slice.chunks_exact(channels) {
                                let sum: f32 = frame.iter().map(|&v| v as f32).sum();
                                mono.push(sum * inv);
                            }
                        }
                    }
                    let strength = stream.push(&mono, started.elapsed().as_secs_f64());
                    if strength > 0.0 {
                        store_max_beat(pending_bits, strength);
                    }
                }

                let _ = capture.ReleaseBuffer(frames_read);
                packet_frames = capture.GetNextPacketSize().unwrap_or(0);
            }
        }

        let _ = audio_client.Stop();
        Ok(())
    }
}
