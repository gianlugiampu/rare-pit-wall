//! I1 (21/12/2026) · Effetto radio leggero sulla voce di Serena (scelta di Gianluca: realistica ma sempre chiara).
//! Voce filtrata come in una radio da box (taglio dei bassi sotto ~300 Hz e degli alti sopra ~3,4 kHz),
//! un filo di saturazione, un fruscio appena udibile, il «click» di quando si preme il tasto all'inizio
//! e quello di quando si lascia alla fine. Tutto calcolato sul PC, senza file audio in più.

use std::sync::atomic::{AtomicU8, Ordering};

/// 0 = voce pulita, 1 = radio leggera
pub static LEVEL: AtomicU8 = AtomicU8::new(1);

pub fn set(level: &str) {
    LEVEL.store(if level == "nessuna" { 0 } else { 1 }, Ordering::SeqCst);
}

pub fn on() -> bool {
    LEVEL.load(Ordering::SeqCst) > 0
}

/// Filtro biquadratico (formule RBJ), un canale
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    fn new(high_pass: bool, freq: f32, rate: f32) -> Biquad {
        let q = std::f32::consts::FRAC_1_SQRT_2;
        let w = 2.0 * std::f32::consts::PI * freq / rate;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * q);
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = if high_pass { ((1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0) } else { ((1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0) };
        Biquad { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: -2.0 * cos / a0, a2: (1.0 - alpha) / a0, x1: 0.0, x2: 0.0, y1: 0.0, y2: 0.0 }
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// Rumore semplice e ripetibile (niente librerie in più)
struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Click del tasto: un colpetto di rumore filtrato che si spegne in pochi millisecondi
fn click(rate: f32, ms: f32, level: f32, noise: &mut Noise) -> Vec<f32> {
    let n = (rate * ms / 1000.0) as usize;
    let mut bp = Biquad::new(true, 900.0, rate);
    (0..n).map(|i| bp.run(noise.next()) * level * (1.0 - i as f32 / n as f32).powi(2)).collect()
}

/// Voce mono (−1…1) → voce da radio, con il click all'inizio e alla fine
pub fn apply(voice: &[f32], rate: u32) -> Vec<f32> {
    let r = rate as f32;
    let mut noise = Noise(0x9e37_79b9 ^ voice.len() as u32);
    let (mut hp1, mut hp2) = (Biquad::new(true, 300.0, r), Biquad::new(true, 300.0, r));
    let (mut lp1, mut lp2) = (Biquad::new(false, 3400.0, r), Biquad::new(false, 3400.0, r));
    let hiss = 0.006;
    let gap = |ms: f32| (r * ms / 1000.0) as usize;
    let mut out = Vec::with_capacity(voice.len() + gap(400.0));
    // tasto premuto: click, poi un attimo di fruscio prima della voce
    out.extend(click(r, 18.0, 0.35, &mut noise));
    out.extend((0..gap(110.0)).map(|_| noise.next() * hiss));
    for &x in voice {
        let y = lp2.run(lp1.run(hp2.run(hp1.run(x))));
        // un filo di saturazione: la voce "compressa" delle radio, senza distorcere
        let sat = (y * 1.8).tanh() / 1.8_f32.tanh();
        out.push(sat * 0.92 + noise.next() * hiss);
    }
    // tasto lasciato: coda di fruscio e click di chiusura
    out.extend((0..gap(60.0)).map(|_| noise.next() * hiss));
    out.extend(click(r, 35.0, 0.25, &mut noise));
    out
}

#[cfg(test)]
mod prove {
    use super::*;

    fn tone(freq: f32, rate: u32, secs: f32) -> Vec<f32> {
        (0..(rate as f32 * secs) as usize).map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin() * 0.5).collect()
    }
    fn energy(v: &[f32]) -> f32 {
        (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt()
    }

    #[test]
    fn taglia_bassi_e_tiene_la_voce() {
        let rate = 22050;
        let skip = (rate as f32 * 0.128) as usize + 2000; // click iniziale + assestamento del filtro
        let low = apply(&tone(80.0, rate, 1.0), rate);
        let mid = apply(&tone(1000.0, rate, 1.0), rate);
        let high = apply(&tone(8000.0, rate, 1.0), rate);
        let (e_low, e_mid, e_high) = (energy(&low[skip..skip + 10000]), energy(&mid[skip..skip + 10000]), energy(&high[skip..skip + 10000]));
        assert!(e_mid > 0.25, "la voce resta forte: {e_mid}");
        assert!(e_low < e_mid / 5.0, "bassi tagliati: {e_low}");
        assert!(e_high < e_mid / 5.0, "alti tagliati: {e_high}");
    }

    #[test]
    fn click_e_niente_oltre_il_massimo() {
        let rate = 22050;
        let out = apply(&tone(1000.0, rate, 0.5), rate);
        assert!(out.len() > (rate as f32 * 0.5) as usize + (rate as f32 * 0.2) as usize);
        assert!(out.iter().all(|x| x.abs() <= 1.0));
        assert!(energy(&out[..300]) > 0.01, "click all'inizio");
    }
}

#[cfg(test)]
mod esempio {
    /// Prova manuale: RPW_RADIO_DIR = cartella con calmo.wav e secco.wav (mono 16 bit) → *-radio.wav
    #[test]
    #[ignore]
    fn crea_esempi() {
        use rodio::Source;
        let dir = std::path::PathBuf::from(std::env::var("RPW_RADIO_DIR").unwrap());
        for name in ["calmo", "secco"] {
            let src = rodio::Decoder::new_wav(std::io::BufReader::new(std::fs::File::open(dir.join(format!("{name}.wav"))).unwrap())).unwrap();
            let rate = src.sample_rate();
            let mono: Vec<f32> = src.convert_samples::<f32>().collect();
            let out = super::apply(&mono, rate);
            let data: Vec<u8> = out.iter().flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
            let mut w = Vec::new();
            w.extend(b"RIFF");
            w.extend(((36 + data.len()) as u32).to_le_bytes());
            w.extend(b"WAVEfmt ");
            w.extend(16u32.to_le_bytes());
            w.extend(1u16.to_le_bytes());
            w.extend(1u16.to_le_bytes());
            w.extend(rate.to_le_bytes());
            w.extend((rate * 2).to_le_bytes());
            w.extend(2u16.to_le_bytes());
            w.extend(16u16.to_le_bytes());
            w.extend(b"data");
            w.extend((data.len() as u32).to_le_bytes());
            w.extend(data);
            std::fs::write(dir.join(format!("{name}-radio.wav")), w).unwrap();
        }
    }
}
