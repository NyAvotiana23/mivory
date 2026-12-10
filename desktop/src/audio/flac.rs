//! Reechantillonnage 16 kHz mono (rubato), encodage FLAC 16 bits (flacenc), SHA-256.
use flacenc::{bitsink::ByteSink, component::BitRepr, config::Encoder, error::Verify, source::MemSource};
use rubato::audioadapter_buffers::direct::SequentialSliceOfVecs;
use rubato::{Async, FixedAsync, Indexing, Resampler, SincInterpolationParameters, WindowFunction};
use sha2::{Digest, Sha256};
use std::path::Path;

pub const SAMPLE_RATE: u32 = 16_000;
const CHUNK: usize = 1024;

/// Reechantillonneur en flux (mono f32 -> 16 kHz). Passe-plat si le micro est deja en 16 kHz.
pub struct Resample16k {
    rs: Option<Async<f32>>,
    pending: Vec<f32>,
}

impl Resample16k {
    pub fn new(in_rate: u32) -> Result<Self, String> {
        if in_rate == SAMPLE_RATE {
            return Ok(Self { rs: None, pending: Vec::new() });
        }
        let params = SincInterpolationParameters::new(128, WindowFunction::BlackmanHarris2);
        let rs = Async::<f32>::new_sinc(SAMPLE_RATE as f64 / in_rate as f64, 1.1, &params, CHUNK, 1, FixedAsync::Input)
            .map_err(|e| e.to_string())?;
        Ok(Self { rs: Some(rs), pending: Vec::new() })
    }

    fn step(rs: &mut Async<f32>, chunk: Vec<f32>, partial: Option<usize>, out: &mut Vec<f32>) -> Result<(), String> {
        let n_in = chunk.len();
        let input = vec![chunk];
        let ain = SequentialSliceOfVecs::new(&input, 1, n_in).map_err(|e| e.to_string())?;
        let max = rs.output_frames_max();
        let mut obuf = vec![vec![0f32; max]];
        let produced = {
            let mut aout = SequentialSliceOfVecs::new_mut(&mut obuf, 1, max).map_err(|e| e.to_string())?;
            let idx = partial.map(|p| Indexing::new().partial_len(p));
            rs.process_into_buffer(&ain, &mut aout, idx.as_ref()).map_err(|e| e.to_string())?.1
        };
        out.extend_from_slice(&obuf[0][..produced]);
        Ok(())
    }

    pub fn push(&mut self, input: &[f32]) -> Vec<f32> {
        let Some(rs) = self.rs.as_mut() else { return input.to_vec() };
        self.pending.extend_from_slice(input);
        let mut out = Vec::new();
        loop {
            let n = rs.input_frames_next();
            if self.pending.len() < n {
                break;
            }
            let chunk: Vec<f32> = self.pending.drain(..n).collect();
            if Self::step(rs, chunk, None, &mut out).is_err() {
                break;
            }
        }
        out
    }

    /// Vide la file interne (fin d'enregistrement).
    pub fn finish(&mut self) -> Vec<f32> {
        let Some(rs) = self.rs.as_mut() else { return Vec::new() };
        let valid = self.pending.len();
        if valid == 0 {
            return Vec::new();
        }
        let mut chunk = std::mem::take(&mut self.pending);
        chunk.resize(rs.input_frames_next(), 0.0);
        let mut out = Vec::new();
        let _ = Self::step(rs, chunk, Some(valid), &mut out);
        out
    }
}

pub fn to_i16(s: f32) -> i16 {
    (s.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

/// Niveau 0..1 (echelle dB, plancher -60 dB) d'un bloc de samples.
pub fn level(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
    ((20.0 * rms.max(1e-6).log10() + 60.0) / 60.0).clamp(0.0, 1.0)
}

pub fn encode_flac(samples: &[i16]) -> Result<Vec<u8>, String> {
    let cfg = Encoder::default().into_verified().map_err(|e| format!("{e:?}"))?;
    let pcm: Vec<i32> = samples.iter().map(|&s| s as i32).collect();
    let src = MemSource::from_samples(&pcm, 1, 16, SAMPLE_RATE as usize);
    let stream = flacenc::encode_with_fixed_block_size(&cfg, src, cfg.block_size).map_err(|e| format!("{e:?}"))?;
    let mut sink = ByteSink::new();
    stream.write(&mut sink).map_err(|e| format!("{e:?}"))?;
    Ok(sink.as_slice().to_vec())
}

#[derive(Debug, Clone)]
pub struct Encoded {
    pub duration_ms: i64,
    pub size_bytes: i64,
    pub sha256: String,
}

/// Encode un fichier PCM brut (s16le, 16 kHz mono) en FLAC. Le .pcm n'est pas supprime ici.
/// ponytail: tout le PCM est charge en memoire (~30 Mo pour 15 min) ; encodage par blocs si besoin de 2 h.
pub fn pcm_file_to_flac(pcm: &Path, flac: &Path) -> Result<Encoded, String> {
    let bytes = std::fs::read(pcm).map_err(|e| e.to_string())?;
    let samples: Vec<i16> = bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    if samples.is_empty() {
        return Err("empty recording".into());
    }
    let data = encode_flac(&samples)?;
    let tmp = flac.with_extension("flac.tmp");
    std::fs::write(&tmp, &data).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, flac).map_err(|e| e.to_string())?;
    Ok(Encoded {
        duration_ms: (samples.len() as i64 * 1000) / SAMPLE_RATE as i64,
        size_bytes: data.len() as i64,
        sha256: hex::encode(Sha256::digest(&data)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(rate: u32, secs: u32) -> Vec<f32> {
        (0..rate * secs).map(|i| 0.5 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin()).collect()
    }

    /// STREAMINFO : (sample_rate, total_samples)
    fn streaminfo(flac: &[u8]) -> (u32, u64) {
        assert_eq!(&flac[..4], b"fLaC");
        let rate = ((flac[18] as u32) << 12) | ((flac[19] as u32) << 4) | (flac[20] as u32 >> 4);
        let total = (((flac[21] & 0x0f) as u64) << 32)
            | ((flac[22] as u64) << 24)
            | ((flac[23] as u64) << 16)
            | ((flac[24] as u64) << 8)
            | flac[25] as u64;
        (rate, total)
    }

    #[test]
    fn resample_48k_to_16k_then_flac_roundtrip() {
        let mut rs = Resample16k::new(48_000).unwrap();
        let mut out = Vec::new();
        for chunk in sine(48_000, 3).chunks(480) {
            out.extend(rs.push(chunk));
        }
        out.extend(rs.finish());
        let expected = 48_000usize; // 3 s a 16 kHz
        assert!(out.len().abs_diff(expected) < 2500, "got {}", out.len());
        assert!(out.iter().any(|s| s.abs() > 0.3), "signal preserved");

        let pcm: Vec<i16> = out.iter().map(|&s| to_i16(s)).collect();
        let flac = encode_flac(&pcm).unwrap();
        let (rate, total) = streaminfo(&flac);
        assert_eq!(rate, 16_000);
        assert_eq!(total as usize, pcm.len());
        assert!(flac.len() < pcm.len() * 2, "compressed");
    }

    #[test]
    fn passthrough_at_16k_and_file_encoding() {
        let mut rs = Resample16k::new(16_000).unwrap();
        let s = sine(16_000, 1);
        assert_eq!(rs.push(&s).len(), s.len());
        let dir = std::env::temp_dir().join(format!("mivory-flac-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pcm_path = dir.join("a.pcm.part");
        let bytes: Vec<u8> = s.iter().flat_map(|&x| to_i16(x).to_le_bytes()).collect();
        std::fs::write(&pcm_path, bytes).unwrap();
        let enc = pcm_file_to_flac(&pcm_path, &dir.join("a.flac")).unwrap();
        assert_eq!(enc.duration_ms, 1000);
        assert_eq!(enc.sha256.len(), 64);
        assert_eq!(enc.size_bytes as usize, std::fs::read(dir.join("a.flac")).unwrap().len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn level_scale() {
        assert_eq!(level(&[0.0; 100]), 0.0);
        assert!(level(&[0.5; 100]) > 0.8);
    }
}
