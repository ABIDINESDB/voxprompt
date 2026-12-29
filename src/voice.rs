use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use std::sync::{Arc, Mutex};

/// Pure-Rust, zero-cloud Voice Activity Detector (VAD) with adaptive noise floor
/// and smooth hysteresis designed for natural French voice-over scrolling.
#[derive(Debug, Clone)]
pub struct VoiceActivityDetector {
    pub level_db: f32,
    pub noise_floor_db: f32,
    pub speaking: bool,
    pub speed_factor: f32,
    hold_remaining_ms: f32,
}

impl Default for VoiceActivityDetector {
    fn default() -> Self {
        Self {
            level_db: -60.0,
            noise_floor_db: -55.0,
            speaking: false,
            speed_factor: 0.0,
            hold_remaining_ms: 0.0,
        }
    }
}

impl VoiceActivityDetector {
    pub fn update(&mut self, raw_db: f32, threshold_db: f32, hold_ms: u32, dt_secs: f32) -> f32 {
        let clamped_db = raw_db.clamp(-70.0, 0.0);
        let dt_ms = (dt_secs * 1000.0).clamp(0.0, 250.0);

        // Fast attack, gentle release for visual VU meter.
        let alpha = if clamped_db > self.level_db { 0.45 } else { 0.14 };
        self.level_db += (clamped_db - self.level_db) * alpha;

        // Track ambient noise floor slowly when quiet.
        if clamped_db < threshold_db - 2.0 {
            self.noise_floor_db += (clamped_db - self.noise_floor_db) * 0.015;
        }

        // Hysteresis prevents flicker near the threshold.
        let effective_open = threshold_db.max(self.noise_floor_db + 6.0);
        let effective_close = effective_open - 3.5;

        let active_now = if self.speaking {
            clamped_db >= effective_close
        } else {
            clamped_db >= effective_open
        };

        if active_now {
            self.speaking = true;
            self.hold_remaining_ms = hold_ms as f32;
        } else if self.hold_remaining_ms > 0.0 {
            self.hold_remaining_ms = (self.hold_remaining_ms - dt_ms).max(0.0);
            self.speaking = self.hold_remaining_ms > 0.0;
        } else {
            self.speaking = false;
        }

        // Smooth velocity ramp so scrolling glides instead of stuttering.
        let target = if self.speaking { 1.0 } else { 0.0 };
        let ramp_rate = if self.speaking { 8.5 } else { 5.5 };
        let blend = (ramp_rate * dt_secs).clamp(0.0, 1.0);
        self.speed_factor += (target - self.speed_factor) * blend;
        if self.speed_factor < 0.01 && !self.speaking {
            self.speed_factor = 0.0;
        }
        self.speed_factor
    }
}

pub fn rms_to_db(rms: f32) -> f32 {
    if rms <= 0.000_316 {
        -70.0
    } else {
        (20.0 * rms.log10()).clamp(-70.0, 0.0)
    }
}

#[derive(Debug, Default)]
struct SharedAudioLevel {
    latest_db: f32,
    stream_error: Option<String>,
}

pub struct AudioMonitor {
    stream: Option<Stream>,
    shared: Arc<Mutex<SharedAudioLevel>>,
    pub active_device_name: Option<String>,
    pub last_error: Option<String>,
    pub vad: VoiceActivityDetector,
}

impl Default for AudioMonitor {
    fn default() -> Self {
        Self {
            stream: None,
            shared: Arc::new(Mutex::new(SharedAudioLevel {
                latest_db: -70.0,
                stream_error: None,
            })),
            active_device_name: None,
            last_error: None,
            vad: VoiceActivityDetector::default(),
        }
    }
}

impl AudioMonitor {
    pub fn list_input_devices() -> Vec<String> {
        let host = cpal::default_host();
        let Ok(devices) = host.input_devices() else {
            return Vec::new();
        };
        devices
            .filter_map(|d| d.description().ok().map(|desc| desc.name().to_string()))
            .collect()
    }

    pub fn is_running(&self) -> bool {
        self.stream.is_some()
    }

    pub fn start(&mut self, preferred_name: Option<&str>) -> Result<(), String> {
        self.stop();

        let host = cpal::default_host();
        let device = if let Some(target) = preferred_name {
            host.input_devices()
                .ok()
                .and_then(|mut it| {
                    it.find(|d| {
                        d.description()
                            .ok()
                            .map(|desc| desc.name() == target)
                            .unwrap_or(false)
                    })
                })
                .or_else(|| host.default_input_device())
        } else {
            host.default_input_device()
        };

        let Some(device) = device else {
            let err = "Aucun microphone détecté sur ce PC.".to_string();
            self.last_error = Some(err.clone());
            return Err(err);
        };

        let dev_name = device
            .description()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|_| "Microphone par défaut".to_string());

        let supported = device
            .default_input_config()
            .map_err(|e| format!("Config micro impossible : {e}"))?;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();

        if let Ok(mut shared) = self.shared.lock() {
            shared.latest_db = -70.0;
            shared.stream_error = None;
        }

        let shared_err = Arc::clone(&self.shared);
        let err_fn = move |err: cpal::Error| {
            if let Ok(mut s) = shared_err.lock() {
                s.stream_error = Some(err.to_string());
            }
        };

        let shared_data = Arc::clone(&self.shared);
        let stream = match sample_format {
            SampleFormat::F32 => device.build_input_stream(
                config,
                move |data: &[f32], _| {
                    let sum_sq: f32 = data.iter().map(|s| s * s).sum();
                    let rms = if data.is_empty() {
                        0.0
                    } else {
                        (sum_sq / data.len() as f32).sqrt()
                    };
                    if let Ok(mut s) = shared_data.lock() {
                        s.latest_db = rms_to_db(rms);
                    }
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                config,
                move |data: &[i16], _| {
                    let sum_sq: f32 = data
                        .iter()
                        .map(|&s| {
                            let n = s as f32 / i16::MAX as f32;
                            n * n
                        })
                        .sum();
                    let rms = if data.is_empty() {
                        0.0
                    } else {
                        (sum_sq / data.len() as f32).sqrt()
                    };
                    if let Ok(mut s) = shared_data.lock() {
                        s.latest_db = rms_to_db(rms);
                    }
                },
                err_fn,
                None,
            ),
            SampleFormat::U16 => device.build_input_stream(
                config,
                move |data: &[u16], _| {
                    let sum_sq: f32 = data
                        .iter()
                        .map(|&s| {
                            let n = (s as f32 - 32768.0) / 32768.0;
                            n * n
                        })
                        .sum();
                    let rms = if data.is_empty() {
                        0.0
                    } else {
                        (sum_sq / data.len() as f32).sqrt()
                    };
                    if let Ok(mut s) = shared_data.lock() {
                        s.latest_db = rms_to_db(rms);
                    }
                },
                err_fn,
                None,
            ),
            other => {
                let err = format!("Format audio non pris en charge : {other:?}");
                self.last_error = Some(err.clone());
                return Err(err);
            }
        }
        .map_err(|e| format!("Erreur flux micro : {e}"))?;

        // cpal 0.18 creates streams paused across all backends.
        stream
            .play()
            .map_err(|e| format!("Impossible de démarrer l'écoute micro : {e}"))?;

        self.active_device_name = Some(dev_name);
        self.last_error = None;
        self.stream = Some(stream);
        self.vad = VoiceActivityDetector::default();
        Ok(())
    }

    pub fn stop(&mut self) {
        self.stream = None;
        self.active_device_name = None;
        self.vad.speaking = false;
        self.vad.speed_factor = 0.0;
        self.vad.hold_remaining_ms = 0.0;
    }

    pub fn tick(&mut self, threshold_db: f32, hold_ms: u32, dt_secs: f32) -> f32 {
        if !self.is_running() {
            return 0.0;
        }
        let (raw_db, err) = if let Ok(mut s) = self.shared.lock() {
            (s.latest_db, s.stream_error.take())
        } else {
            (-70.0, None)
        };
        if let Some(e) = err {
            self.last_error = Some(e);
        }
        self.vad.update(raw_db, threshold_db, hold_ms, dt_secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rms_to_db_bounds() {
        assert_eq!(rms_to_db(0.0), -70.0);
        assert!((rms_to_db(1.0) - 0.0).abs() < 0.01);
        assert!((rms_to_db(0.1) - (-20.0)).abs() < 0.1);
    }

    #[test]
    fn vad_starts_on_speech_and_holds_brief_pause() {
        let mut vad = VoiceActivityDetector::default();
        // Ambient silence
        for _ in 0..10 {
            let f = vad.update(-58.0, -38.0, 300, 0.05);
            assert_eq!(f, 0.0);
        }
        assert!(!vad.speaking);

        // User starts speaking
        let mut peak = 0.0f32;
        for _ in 0..10 {
            peak = vad.update(-22.0, -38.0, 300, 0.05);
        }
        assert!(vad.speaking);
        assert!(peak > 0.8);

        // Brief 100ms breath pause stays active due to 300ms hold time
        let f_mid = vad.update(-55.0, -38.0, 300, 0.10);
        assert!(vad.speaking);
        assert!(f_mid > 0.8);

        // Extended silence smoothly stops scrolling
        for _ in 0..30 {
            vad.update(-58.0, -38.0, 300, 0.05);
        }
        assert!(!vad.speaking);
        assert_eq!(vad.speed_factor, 0.0);
    }
}
