//! Dźwięk Maszyny na PC: odtwarzanie przez systemowy odtwarzacz i zapis do WAV.
//!
//! Zamiast biblioteki audio (która na Linuksie wymaga pakietów deweloperskich ALSA)
//! próbki trafiają na standardowe wejście programu `pacat` (PulseAudio/PipeWire),
//! `pw-cat` lub `aplay` (ALSA) – jednego z nich ma praktycznie każde Ubuntu.

use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};

pub const SAMPLE_RATE: u32 = 44_100;

/// Odtwarzacz: osobny wątek pisze próbki do procesu odtwarzacza.
pub struct Player {
    tx: Option<SyncSender<Vec<i16>>>,
    child: Child,
    thread: Option<std::thread::JoinHandle<()>>,
    pub name: &'static str,
}

impl Player {
    /// Uruchamia pierwszy dostępny odtwarzacz.
    pub fn start() -> Result<Self, String> {
        let rate = SAMPLE_RATE.to_string();
        let candidates: [(&str, Vec<&str>); 3] = [
            ("pacat", vec!["--playback", "--raw", "--format=s16le", "--channels=1", "--latency-msec=60"]),
            ("pw-cat", vec!["--playback", "--format", "s16", "--channels", "1", "--latency", "60ms"]),
            ("aplay", vec!["-q", "-t", "raw", "-f", "S16_LE", "-c", "1", "--buffer-time=80000"]),
        ];
        for (prog, args) in candidates {
            let mut cmd = Command::new(prog);
            cmd.args(&args);
            match prog {
                "pacat" => cmd.arg(format!("--rate={rate}")),
                "pw-cat" => cmd.args(["--rate", &rate, "-"]),
                _ => cmd.args(["-r", &rate, "-"]),
            };
            let Ok(mut child) = cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
                continue;
            };
            let mut stdin = child.stdin.take().unwrap();
            // ok. 0,5 s zapasu; przy dłuższym zatorze stare porcje przepadają
            let (tx, rx) = sync_channel::<Vec<i16>>(50);
            let thread = std::thread::spawn(move || {
                for chunk in rx {
                    let bytes: Vec<u8> = chunk.iter().flat_map(|s| s.to_le_bytes()).collect();
                    if stdin.write_all(&bytes).is_err() {
                        break;
                    }
                }
            });
            return Ok(Player { tx: Some(tx), child, thread: Some(thread), name: prog });
        }
        Err("brak odtwarzacza dźwięku (pacat, pw-cat lub aplay); zainstaluj np. pulseaudio-utils".into())
    }

    pub fn play(&mut self, samples: &[i16]) {
        if let Some(tx) = &self.tx {
            match tx.try_send(samples.to_vec()) {
                Ok(()) | Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => self.tx = None,
            }
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.tx = None; // zamyka kanał -> wątek kończy pisanie
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Zapis próbek do pliku WAV (16 bitów, mono).
pub struct WavWriter {
    file: std::io::BufWriter<std::fs::File>,
    samples: u32,
}

impl WavWriter {
    pub fn create(path: &Path) -> std::io::Result<Self> {
        let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
        file.write_all(&Self::header(0))?;
        Ok(WavWriter { file, samples: 0 })
    }

    fn header(samples: u32) -> [u8; 44] {
        let data = samples * 2;
        let mut h = [0u8; 44];
        h[0..4].copy_from_slice(b"RIFF");
        h[4..8].copy_from_slice(&(36 + data).to_le_bytes());
        h[8..16].copy_from_slice(b"WAVEfmt ");
        h[16..20].copy_from_slice(&16u32.to_le_bytes());
        h[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
        h[22..24].copy_from_slice(&1u16.to_le_bytes()); // mono
        h[24..28].copy_from_slice(&SAMPLE_RATE.to_le_bytes());
        h[28..32].copy_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
        h[32..34].copy_from_slice(&2u16.to_le_bytes());
        h[34..36].copy_from_slice(&16u16.to_le_bytes());
        h[36..40].copy_from_slice(b"data");
        h[40..44].copy_from_slice(&data.to_le_bytes());
        h
    }

    pub fn write(&mut self, samples: &[i16]) -> std::io::Result<()> {
        for s in samples {
            self.file.write_all(&s.to_le_bytes())?;
        }
        self.samples += samples.len() as u32;
        Ok(())
    }

    /// Uzupełnia nagłówek (rozmiary) i zamyka plik.
    pub fn finish(mut self) -> std::io::Result<()> {
        self.file.flush()?;
        let mut f = self.file.into_inner().map_err(|e| e.into_error())?;
        f.seek(SeekFrom::Start(0))?;
        f.write_all(&Self::header(self.samples))?;
        Ok(())
    }
}
