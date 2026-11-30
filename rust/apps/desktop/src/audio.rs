//! Sortie audio du bureau : un fil possède le périphérique (rodio), les annonces lui arrivent par canal.

use hc_ui::platform::AudioSink;
use std::io::Cursor;
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};

enum Msg {
    Play(&'static [u8]),
    Stop,
}

pub struct Rodio {
    tx: Mutex<Sender<Msg>>,
    ok: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Rodio {
    pub fn new() -> Self {
        let (tx, rx) = channel::<Msg>();
        let ok = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let flag = ok.clone();
        std::thread::spawn(move || {
            let mut device: Option<rodio::MixerDeviceSink> = None;
            let mut player: Option<rodio::Player> = None;
            while let Ok(msg) = rx.recv() {
                match msg {
                    Msg::Stop => {
                        if let Some(p) = player.take() {
                            p.stop();
                        }
                    }
                    Msg::Play(ogg) => {
                        if device.is_none() {
                            device = rodio::DeviceSinkBuilder::open_default_sink().ok();
                        }
                        let Some(d) = &device else {
                            flag.store(false, std::sync::atomic::Ordering::Relaxed);
                            continue;
                        };
                        match rodio::Decoder::try_from(Cursor::new(ogg)) {
                            Ok(src) => {
                                if let Some(p) = player.take() {
                                    p.stop();
                                }
                                let p = rodio::Player::connect_new(d.mixer());
                                p.append(src);
                                player = Some(p);
                                flag.store(true, std::sync::atomic::Ordering::Relaxed);
                            }
                            Err(_) => flag.store(false, std::sync::atomic::Ordering::Relaxed),
                        }
                    }
                }
            }
        });
        Self { tx: Mutex::new(tx), ok }
    }
}

impl AudioSink for Rodio {
    fn play(&self, _id: &str, ogg: &'static [u8]) -> bool {
        // Le résultat de l'ouverture du périphérique n'est connu qu'après coup : l'échec précédent est signalé.
        let was_ok = self.ok.load(std::sync::atomic::Ordering::Relaxed);
        let _ = self.tx.lock().unwrap().send(Msg::Play(ogg));
        was_ok
    }

    fn stop(&self) {
        let _ = self.tx.lock().unwrap().send(Msg::Stop);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn embedded_clips_decode() {
        for id in ["arrive", "preview", "start", "gps_lost", "right_now", "round_3_200", "keep_left_800", "uturn_100"] {
            let ogg = hc_ui::platform::clip(id).unwrap_or_else(|| panic!("clip {id} absent"));
            let dec = rodio::Decoder::try_from(std::io::Cursor::new(ogg));
            assert!(dec.is_ok(), "{id} ne se décode pas");
        }
        assert!(hc_ui::platform::clip("../etc/passwd").is_none());
    }
}
