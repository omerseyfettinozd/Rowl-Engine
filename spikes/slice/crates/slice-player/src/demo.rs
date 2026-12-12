//! Built-in demo game (`--demo`, and the Android default until slice-core
//! is wired): background, two sprites, two textbox lines, then a 3-choice
//! screen (one locked), then the ended screen. Save/Load use slot 1 and
//! keep the step in memory so the player wiring can be exercised end to end.

use slice_frame::{ChoiceButton, Frame, Game, ImageRef, Input, MusicReq, Sprite, TextBox};

pub struct DemoGame {
    frame: Frame,
    step: usize,
    saved: Option<usize>,
}

fn sprites(dim_first: bool) -> Vec<Sprite> {
    let dim = if dim_first {
        [0.65, 0.65, 0.65, 1.0]
    } else {
        [1.0, 1.0, 1.0, 1.0]
    };
    vec![
        Sprite {
            id: "margot".to_string(),
            image: ImageRef {
                asset: "asset:images/margot.jpg".to_string(),
            },
            x: 0.30,
            y_bottom: 1.0,
            height: 0.78,
            flip_x: false,
            tint: dim,
        },
        Sprite {
            id: "evelyn".to_string(),
            image: ImageRef {
                asset: "asset:images/margot.jpg".to_string(),
            },
            x: 0.68,
            y_bottom: 1.0,
            height: 0.78,
            flip_x: true,
            tint: [0.85, 0.9, 1.0, 1.0],
        },
    ]
}

fn music() -> Option<MusicReq> {
    Some(MusicReq {
        asset: "asset:music/meadow.ogg".to_string(),
        looped: true,
        volume: 0.7,
    })
}

impl DemoGame {
    pub fn new() -> Self {
        let mut g = Self {
            frame: Frame::default(),
            step: 0,
            saved: None,
        };
        g.rebuild();
        g.frame.revision = 1;
        g
    }

    fn rebuild(&mut self) {
        let f = &mut self.frame;
        f.background = Some(ImageRef {
            asset: "asset:images/meadow.jpg".to_string(),
        });
        f.notice = None;
        match self.step {
            0 => {
                f.sprites = sprites(false);
                f.textbox = Some(TextBox {
                    speaker: Some("Margot".to_string()),
                    speaker_color: [1.0, 0.85, 0.6, 1.0],
                    text: "Çayırda akşam rüzgârı esiyor; ışığı söndürmeden önce son bir kez anlat. \
                           Işığı söndür, çğıöşü! İĞÜŞÖÇ ığüşöç — hikâye senin seçmeni bekliyor."
                        .to_string(),
                    line_id: "demo.0".to_string(),
                });
                f.choices = Vec::new();
                f.ended = false;
                f.music = music();
            }
            1 => {
                f.sprites = sprites(true);
                f.textbox = Some(TextBox {
                    speaker: Some("Evelyn".to_string()),
                    speaker_color: [0.65, 0.8, 1.0, 1.0],
                    text: "İkinci satır: F5 kaydeder, F9 yükler, R baştan başlatır. \
                           Seçimde 1-3 tuşları da geçerlidir; kilitli düğme açılamaz."
                        .to_string(),
                    line_id: "demo.1".to_string(),
                });
                f.choices = Vec::new();
                f.ended = false;
                f.music = music();
            }
            2 => {
                f.sprites = sprites(false);
                f.textbox = Some(TextBox {
                    speaker: None,
                    speaker_color: [1.0, 1.0, 1.0, 1.0],
                    text: "Bir yol seç: düğmeye bas, dokun ya da 1-3 tuşlarından birini kullan.".to_string(),
                    line_id: "demo.2".to_string(),
                });
                f.choices = vec![
                    ChoiceButton {
                        id: "orman".to_string(),
                        text: "Ormana yürü".to_string(),
                        enabled: true,
                        hint: Some("Margot ile".to_string()),
                    },
                    ChoiceButton {
                        id: "gol".to_string(),
                        text: "Göle git".to_string(),
                        enabled: true,
                        hint: None,
                    },
                    ChoiceButton {
                        id: "kiler".to_string(),
                        text: "Kilere gir".to_string(),
                        enabled: false,
                        hint: Some("Anahtar yok".to_string()),
                    },
                ];
                f.ended = false;
                f.music = music();
            }
            _ => {
                f.sprites = sprites(false);
                f.textbox = None;
                f.choices = Vec::new();
                f.ended = true;
                f.music = None;
            }
        }
    }

    fn set_step(&mut self, step: usize) {
        self.step = step;
        self.rebuild();
        self.frame.revision += 1;
    }
}

impl Default for DemoGame {
    fn default() -> Self {
        Self::new()
    }
}

impl Game for DemoGame {
    fn frame(&self) -> &Frame {
        &self.frame
    }

    fn input(&mut self, input: Input) -> Result<(), String> {
        match input {
            Input::Advance => match self.step {
                0 => self.set_step(1),
                1 => self.set_step(2),
                // On the choice screen Advance does not move; on the
                // ended screen only Restart leaves.
                _ => {}
            },
            Input::Choose(id) => {
                if self.step != 2 {
                    return Err("Şu an seçim yok".to_string());
                }
                match self.frame.choices.iter().find(|c| c.id == id) {
                    Some(c) if c.enabled => {
                        self.frame.sfx.push("sfx/click.ogg".to_string());
                        self.set_step(3);
                    }
                    Some(_) => return Err("Bu seçim kilitli".to_string()),
                    None => return Err("Bilinmeyen seçim".to_string()),
                }
            }
            Input::Save(slot) => {
                if slot != 1 {
                    return Err(format!("Desteklenmeyen kayıt yuvası: {slot}"));
                }
                self.saved = Some(self.step);
                self.frame.notice = Some("Kaydedildi (yuva 1)".to_string());
                self.frame.revision += 1;
            }
            Input::Load(slot) => {
                if slot != 1 {
                    return Err(format!("Desteklenmeyen kayıt yuvası: {slot}"));
                }
                match self.saved {
                    Some(s) => {
                        self.set_step(s);
                        self.frame.notice = Some("Yüklendi (yuva 1)".to_string());
                    }
                    None => return Err("Kayıt bulunamadı (yuva 1)".to_string()),
                }
            }
            Input::Restart => self.set_step(0),
        }
        Ok(())
    }

    fn tick(&mut self, _dt: f32) {}

    fn take_sfx(&mut self) -> Vec<String> {
        std::mem::take(&mut self.frame.sfx)
    }
}
