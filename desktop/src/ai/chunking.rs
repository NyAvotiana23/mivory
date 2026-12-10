//! Decoupage des audios longs en segments de 30 s avec 1 s de chevauchement (PRD 9.1), puis assemblage.
//! Helper FLAC minimal local a ce module (decodage claxon, encodage flacenc).
use super::{AiError, Segment, Transcript};
use std::future::Future;
use std::io::Cursor;

pub const CHUNK_S: usize = 30;
pub const OVERLAP_S: usize = 1;

pub fn encode_flac(samples: &[i32], channels: u32, bits: u32, sample_rate: u32) -> Result<Vec<u8>, String> {
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;
    let config = flacenc::config::Encoder::default().into_verified().map_err(|e| format!("{e:?}"))?;
    let src = flacenc::source::MemSource::from_samples(samples, channels as usize, bits as usize, sample_rate as usize);
    let stream = flacenc::encode_with_fixed_block_size(&config, src, config.block_size).map_err(|e| format!("{e:?}"))?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream.write(&mut sink).map_err(|e| format!("{e:?}"))?;
    Ok(sink.as_slice().to_vec())
}

/// Decoupe un FLAC. Un audio <= 30 s est renvoye tel quel (un seul element, decalage 0).
/// Retourne `(decalage_ms, flac)`.
pub fn split(flac: &[u8]) -> Result<Vec<(i64, Vec<u8>)>, String> {
    let mut reader = claxon::FlacReader::new(Cursor::new(flac)).map_err(|e| e.to_string())?;
    let info = reader.streaminfo();
    let (ch, sr, bits) = (info.channels as usize, info.sample_rate as usize, info.bits_per_sample);
    let samples: Vec<i32> = reader.samples().collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    let frames = samples.len() / ch.max(1);
    let (chunk, step) = (CHUNK_S * sr, (CHUNK_S - OVERLAP_S) * sr);
    if frames <= chunk {
        return Ok(vec![(0, flac.to_vec())]);
    }
    let mut out = vec![];
    let mut start = 0;
    loop {
        let end = (start + chunk).min(frames);
        let part = encode_flac(&samples[start * ch..end * ch], ch as u32, bits, sr as u32)?;
        out.push(((start * 1000 / sr) as i64, part));
        if end == frames {
            return Ok(out);
        }
        start += step;
    }
}

/// Transcrit `audio` via `f`, en le decoupant si `enabled` et si necessaire (sequentiel).
/// Les textes sont joints sans les mots repetes du chevauchement ; les horodatages decales.
/// ponytail: les segments gardent le doublon du chevauchement (seul le texte analyse est dedoublonne).
pub async fn run_chunked<F, Fut>(audio: Vec<u8>, enabled: bool, f: F) -> Result<Transcript, AiError>
where
    F: Fn(Vec<u8>) -> Fut,
    Fut: Future<Output = Result<Transcript, AiError>>,
{
    if !enabled {
        return f(audio).await;
    }
    let src = audio.clone();
    let parts = tokio::task::spawn_blocking(move || split(&src)).await.map_err(|e| AiError::Invalid(e.to_string()))?;
    // Decodage impossible : on envoie le fichier entier, le fournisseur dira s'il le refuse.
    let parts = match parts {
        Ok(p) if p.len() > 1 => p,
        _ => return f(audio).await,
    };
    let mut all = Transcript::default();
    for (offset, bytes) in parts {
        let t = f(bytes).await?;
        all.text = join_dedup(&all.text, &t.text);
        all.language = all.language.or(t.language);
        all.segments.extend(t.segments.into_iter().map(|s| Segment { start_ms: s.start_ms + offset, end_ms: s.end_ms + offset, text: s.text }));
    }
    Ok(all)
}

/// Mots max repetes par 1 s de chevauchement (debit rapide ~4 mots/s, marge x2).
const MAX_OVERLAP_WORDS: usize = 8;

/// Joint `b` a `a` en retirant le plus long prefixe de `b` (<= 8 mots) egal a la fin de `a`.
/// Comparaison sans casse ni ponctuation : le STT ne ponctue pas pareil les deux morceaux.
fn join_dedup(a: &str, b: &str) -> String {
    let norm = |w: &str| w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let aw: Vec<&str> = a.split_whitespace().collect();
    let bw: Vec<&str> = b.split_whitespace().collect();
    let k = (1..=MAX_OVERLAP_WORDS.min(aw.len()).min(bw.len()))
        .rev()
        .find(|&k| aw[aw.len() - k..].iter().zip(&bw[..k]).all(|(x, y)| norm(x) == norm(y)))
        .unwrap_or(0);
    aw.into_iter().chain(bw.into_iter().skip(k)).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn tone(seconds: usize, sr: usize) -> Vec<u8> {
        let s: Vec<i32> = (0..seconds * sr).map(|i| ((i as f32 * 0.05).sin() * 8000.0) as i32).collect();
        encode_flac(&s, 1, 16, sr as u32).unwrap()
    }

    #[test]
    fn split_30s_with_1s_overlap() {
        assert_eq!(split(&tone(20, 8000)).unwrap().len(), 1);
        let parts = split(&tone(65, 8000)).unwrap();
        assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), vec![0, 29_000, 58_000]);
        // chaque morceau est un FLAC valide
        assert!(parts.iter().all(|(_, b)| claxon::FlacReader::new(Cursor::new(b)).is_ok()));
    }

    #[test]
    fn overlap_words_are_removed() {
        assert_eq!(join_dedup("", "Bonjour tout"), "Bonjour tout");
        assert_eq!(join_dedup("on appelle le client demain", "Demain, matin on envoie"), "on appelle le client demain matin on envoie");
        assert_eq!(join_dedup("acheter du pain", "puis du lait"), "acheter du pain puis du lait");
        assert_eq!(join_dedup("a b c", "a b c"), "a b c");
    }

    #[tokio::test]
    async fn chunks_are_joined_with_offsets() {
        let n = AtomicUsize::new(0);
        let t = run_chunked(tone(65, 8000), true, |_| {
            let i = n.fetch_add(1, Ordering::SeqCst);
            async move {
                Ok(Transcript { text: format!("p{i}"), language: Some("fr".into()), segments: vec![Segment { start_ms: 0, end_ms: 1000, text: format!("p{i}") }] })
            }
        })
        .await
        .unwrap();
        assert_eq!(t.text, "p0 p1 p2");
        assert_eq!(t.segments[2].start_ms, 58_000);
        assert_eq!(t.language.as_deref(), Some("fr"));
        // desactive : un seul appel
        let n2 = AtomicUsize::new(0);
        run_chunked(tone(65, 8000), false, |_| {
            n2.fetch_add(1, Ordering::SeqCst);
            async { Ok(Transcript::default()) }
        })
        .await
        .unwrap();
        assert_eq!(n2.load(Ordering::SeqCst), 1);
    }
}
