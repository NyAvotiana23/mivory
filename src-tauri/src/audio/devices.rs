//! Micros (cpal). Le micro n'est ouvert que sur action explicite (L-01).
//! Le flux vit dans un thread dedie (les flux cpal ne sont pas Send sur toutes les plateformes).
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
pub struct InputDevice {
    pub name: String,
    pub is_default: bool,
}

fn dev_name(d: &cpal::Device) -> String {
    d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| "?".into())
}

pub fn list() -> Vec<InputDevice> {
    let host = cpal::default_host();
    let def = host.default_input_device().map(|d| dev_name(&d));
    host.input_devices()
        .map(|it| {
            it.map(|d| {
                let name = dev_name(&d);
                InputDevice { is_default: def.as_deref() == Some(name.as_str()), name }
            })
            .collect()
        })
        .unwrap_or_default()
}

/// Micro nomme, ou micro par defaut s'il est absent / non choisi.
fn pick(name: &str) -> Option<cpal::Device> {
    let host = cpal::default_host();
    if !name.is_empty() {
        if let Ok(it) = host.input_devices() {
            for d in it {
                if dev_name(&d) == name {
                    return Some(d);
                }
            }
        }
    }
    host.default_input_device()
}

fn build<T>(dev: &cpal::Device, cfg: cpal::StreamConfig, ch: usize, mut cb: impl FnMut(&[f32]) + Send + 'static) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    use cpal::Sample;
    let mut mono: Vec<f32> = Vec::new();
    dev.build_input_stream(
        cfg,
        move |data: &[T], _| {
            mono.clear();
            mono.extend(data.chunks(ch).map(|f| f.iter().map(|s| (*s).to_sample::<f32>()).sum::<f32>() / ch as f32));
            cb(&mono);
        },
        |e| tracing::warn!("mic stream error: {e}"),
        None,
    )
    .map_err(|e| e.to_string())
}

/// Flux micro actif ; le fermer (drop) libere le micro.
pub struct MicCapture {
    stop: Option<mpsc::Sender<()>>,
    join: Option<JoinHandle<()>>,
    pub sample_rate: u32,
    pub device: String,
}

impl Drop for MicCapture {
    fn drop(&mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// Ouvre le micro et appelle `cb` avec des blocs mono f32 (thread audio : rester leger).
pub fn start(device: &str, cb: impl FnMut(&[f32]) + Send + 'static) -> Result<MicCapture, String> {
    let name = device.to_string();
    let (init_tx, init_rx) = mpsc::channel::<Result<(u32, String), String>>();
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let join = std::thread::spawn(move || {
        let open = || -> Result<(cpal::Stream, u32, String), String> {
            let dev = pick(&name).ok_or("Aucun microphone détecté")?;
            let dname = dev_name(&dev);
            let supported = dev.default_input_config().map_err(|e| e.to_string())?;
            let (ch, rate, fmt) = (supported.channels() as usize, supported.sample_rate(), supported.sample_format());
            let cfg: cpal::StreamConfig = supported.into();
            let stream = match fmt {
                cpal::SampleFormat::F32 => build::<f32>(&dev, cfg, ch, cb)?,
                cpal::SampleFormat::I16 => build::<i16>(&dev, cfg, ch, cb)?,
                cpal::SampleFormat::U16 => build::<u16>(&dev, cfg, ch, cb)?,
                other => return Err(format!("format audio non pris en charge : {other:?}")),
            };
            stream.play().map_err(|e| e.to_string())?;
            Ok((stream, rate, dname))
        };
        match open() {
            Ok((stream, rate, dname)) => {
                let _ = init_tx.send(Ok((rate, dname)));
                let _ = stop_rx.recv();
                drop(stream);
            }
            Err(e) => {
                let _ = init_tx.send(Err(e));
            }
        }
    });
    match init_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok((sample_rate, device))) => Ok(MicCapture { stop: Some(stop_tx), join: Some(join), sample_rate, device }),
        Ok(Err(e)) => {
            let _ = join.join();
            Err(e)
        }
        Err(_) => Err("Le microphone ne répond pas".into()),
    }
}
