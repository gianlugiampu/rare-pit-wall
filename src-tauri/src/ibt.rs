//! S2 (29/12/2026) · Lettura dei file di telemetria di iRacing (.ibt), 60 letture al secondo.
//! Un file può pesare centinaia di MB: si legge a pezzi e si tengono solo i canali che servono.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const WHEELS: [&str; 4] = ["LF", "RF", "LR", "RR"];
/// canali di tutta l'auto e canali di ogni ruota (il nome vero è «LF» + canale)
const CAR: [&str; 19] = [
    "IsOnTrack", "OnPitRoad", "PlayerTrackSurface", "Lap", "LapDistPct", "LapDist", "Speed", "Throttle", "Brake", "Gear", "SteeringWheelAngle", "YawRate", "LatAccel", "LongAccel", "FuelLevel",
    "TrackTempCrew", "TrackWetness", "SessionNum", "dcBrakeBias",
];
const WHEEL: [&str; 11] = ["speed", "pressure", "tempL", "tempM", "tempR", "tempCL", "tempCM", "tempCR", "rideHeight", "shockDefl", "shockVel"];
/// oltre un'ora si guarda solo l'ultima parte
const MAX: usize = 60 * 3600;

pub struct Tel {
    pub yaml: String,
    /// inizio della registrazione (secondi dal 1970)
    pub start: i64,
    pub rate: f64,
    pub n: usize,
    cols: HashMap<String, Vec<f32>>,
}

impl Tel {
    /// Un canale (vuoto se l'auto non ce l'ha)
    pub fn c(&self, name: &str) -> &[f32] {
        self.cols.get(name).map(|v| v.as_slice()).unwrap_or(&[])
    }
    pub fn w(&self, wheel: usize, name: &str) -> &[f32] {
        self.c(&format!("{}{name}", WHEELS[wheel]))
    }
    #[cfg(test)]
    pub fn fake(n: usize, cols: Vec<(String, Vec<f32>)>) -> Tel {
        Tel { yaml: String::new(), start: 0, rate: 60.0, n, cols: cols.into_iter().collect() }
    }
}

fn i32_at(b: &[u8], o: usize) -> i32 {
    b.get(o..o + 4).map(|x| i32::from_le_bytes(x.try_into().unwrap())).unwrap_or(0)
}

fn text(y: &[u8]) -> String {
    match std::str::from_utf8(y) {
        Ok(t) => t.to_string(),
        Err(_) => y.iter().map(|b| *b as char).collect(),
    }
}

/// Solo l'inizio della registrazione e le informazioni della sessione (i dati non si leggono: è immediato)
pub fn head(path: &Path) -> Option<(i64, String)> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut h = [0u8; 144];
    f.read_exact(&mut h).ok()?;
    let (len, off) = (i32_at(&h, 16).max(0) as usize, i32_at(&h, 20).max(0) as u64);
    if i32_at(&h, 0) != 2 || len > 8 << 20 {
        return None;
    }
    let mut y = vec![0u8; len];
    f.seek(SeekFrom::Start(off)).ok()?;
    f.read_exact(&mut y).ok()?;
    Some((i64::from_le_bytes(h[112..120].try_into().unwrap()), text(&y[..y.iter().position(|b| *b == 0).unwrap_or(len)])))
}

pub fn read(path: &Path) -> Option<Tel> {
    let mut f = std::fs::File::open(path).ok()?;
    let size = f.metadata().ok()?.len() as usize;
    let mut h = [0u8; 144];
    f.read_exact(&mut h).ok()?;
    let g = |k: usize| i32_at(&h, k * 4).max(0) as usize;
    let (rate, yaml_len, yaml_off, nv, vars_off, len, data) = (g(2), g(4), g(5), g(6), g(7), g(9), i32_at(&h, 52).max(0) as usize);
    if g(0) != 2 || nv == 0 || nv > 2000 || len == 0 || len > 65536 || data == 0 || data >= size || yaml_off + yaml_len > size || yaml_len > 8 << 20 {
        return None;
    }
    let start = i64::from_le_bytes(h[112..120].try_into().unwrap());
    let mut take = |off: usize, n: usize| -> Option<Vec<u8>> {
        let mut b = vec![0u8; n];
        f.seek(SeekFrom::Start(off as u64)).ok()?;
        f.read_exact(&mut b).ok()?;
        Some(b)
    };
    let vh = take(vars_off, nv * 144)?;
    let y = take(yaml_off, yaml_len)?;
    let y = &y[..y.iter().position(|b| *b == 0).unwrap_or(y.len())];
    let yaml = text(y);
    let want: std::collections::HashSet<String> = CAR.iter().map(|s| s.to_string()).chain(WHEELS.iter().flat_map(|w| WHEEL.iter().map(move |c| format!("{w}{c}")))).collect();
    // (nome, tipo, posizione nel record)
    let vars: Vec<(String, i32, usize)> = vh
        .chunks(144)
        .filter_map(|v| {
            let name = String::from_utf8_lossy(&v[16..48]);
            let name = name.trim_end_matches('\0').to_string();
            let (t, o) = (i32_at(v, 0), i32_at(v, 4).max(0) as usize);
            let w = [1, 1, 4, 4, 4, 8].get(t as usize).copied()?;
            (want.contains(&name) && o + w <= len).then_some((name, t, o))
        })
        .collect();
    let all = (size - data) / len;
    let skip = all.saturating_sub(MAX);
    let n = all - skip;
    let mut cols: Vec<Vec<f32>> = vars.iter().map(|_| Vec::with_capacity(n)).collect();
    f.seek(SeekFrom::Start((data + skip * len) as u64)).ok()?;
    const BLOCK: usize = 2048;
    let mut buf = vec![0u8; BLOCK * len];
    let mut left = n;
    while left > 0 {
        let k = left.min(BLOCK);
        f.read_exact(&mut buf[..k * len]).ok()?;
        for rec in buf[..k * len].chunks(len) {
            for ((_, t, o), col) in vars.iter().zip(cols.iter_mut()) {
                col.push(match t {
                    0 | 1 => rec[*o] as f32,
                    4 => f32::from_le_bytes(rec[*o..o + 4].try_into().unwrap()),
                    5 => f64::from_le_bytes(rec[*o..o + 8].try_into().unwrap()) as f32,
                    _ => i32_at(rec, *o) as f32,
                });
            }
        }
        left -= k;
    }
    Some(Tel { yaml, start, rate: if rate > 0 { rate as f64 } else { 60.0 }, n, cols: vars.into_iter().map(|v| v.0).zip(cols).collect() })
}

/// Un giro intero e pulito: sempre in pista, senza box né uscite
#[derive(Clone, Copy, Debug)]
pub struct LapAt {
    pub a: usize,
    pub b: usize,
    pub secs: f64,
}

/// (giri puliti, giri interi)
pub fn laps(t: &Tel) -> (Vec<LapAt>, usize) {
    let (lap, pct, on, pit, sf) = (t.c("Lap"), t.c("LapDistPct"), t.c("IsOnTrack"), t.c("OnPitRoad"), t.c("PlayerTrackSurface"));
    if [lap, pct, on, pit, sf].iter().any(|c| c.len() != t.n) || t.n == 0 {
        return (vec![], 0);
    }
    let (mut out, mut whole, mut a) = (vec![], 0, 0);
    for i in 1..=t.n {
        if i < t.n && lap[i] == lap[a] {
            continue;
        }
        let secs = (i - a) as f64 / t.rate;
        if secs > 20.0 && pct[a] < 0.02 && pct[i - 1] > 0.98 && i < t.n {
            whole += 1;
            // 3 = in pista
            if (a..i).all(|k| on[k] > 0.0 && pit[k] == 0.0 && sf[k] == 3.0) {
                out.push(LapAt { a, b: i, secs });
            }
        }
        a = i;
    }
    // un giro molto più lento degli altri (testacoda in pista, traffico, giro di raffreddamento) falsa le medie
    let best = out.iter().map(|l| l.secs).fold(f64::MAX, f64::min);
    out.retain(|l| l.secs < best * 1.05);
    (out, whole)
}

/// Cartella delle telemetrie di iRacing (Documenti\iRacing\telemetry, anche con Documenti su OneDrive)
pub fn dir() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var("USERPROFILE").ok()?);
    [home.join("Documents"), home.join("OneDrive").join("Documents"), home.join("OneDrive").join("Documenti")]
        .into_iter()
        .map(|d| d.join("iRacing").join("telemetry"))
        .find(|d| d.exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(v: &mut Vec<f32>, p: f64) -> f32 {
        if v.is_empty() {
            return f32::NAN;
        }
        v.sort_by(|a, b| a.total_cmp(b));
        v[((v.len() - 1) as f64 * p) as usize]
    }

    #[test]
    fn giri_puliti() {
        // cinque giri da 30 s: il secondo con un'uscita, il quarto molto lento, l'ultimo non finito
        let (mut lap, mut pct, mut sf) = (vec![], vec![], vec![]);
        for (l, secs) in [(1, 30), (2, 30), (3, 30), (4, 40), (5, 31), (6, 30)] {
            let n = secs * 60;
            for i in 0..if l == 6 { n / 2 } else { n } {
                lap.push(l as f32);
                pct.push(i as f32 / n as f32);
                sf.push(if l == 2 && i == 500 { 0.0 } else { 3.0 });
            }
        }
        let n = lap.len();
        let c = |k: &str, v: Vec<f32>| (k.to_string(), v);
        let t = Tel::fake(n, vec![c("Lap", lap), c("LapDistPct", pct), c("PlayerTrackSurface", sf), c("IsOnTrack", vec![1.0; n]), c("OnPitRoad", vec![0.0; n])]);
        let (l, whole) = laps(&t);
        assert_eq!((l.iter().map(|x| x.secs).collect::<Vec<_>>(), whole), (vec![30.0, 30.0, 31.0], 5));
        assert_eq!(laps(&Tel::fake(0, vec![])).0.len(), 0);
    }

    #[test]
    fn file_non_valido() {
        let p = std::env::temp_dir().join(format!("rare-prova-{}.ibt", std::process::id()));
        for bytes in [vec![], vec![0u8; 100], vec![255u8; 5000]] {
            std::fs::write(&p, bytes).unwrap();
            assert!(read(&p).is_none());
        }
        let _ = std::fs::remove_file(&p);
    }

    /// Misure sui file veri: IBT_DIR, IBT_CAR (inizio del nome). Serve a scegliere le soglie.
    #[test]
    #[ignore]
    fn misure() {
        let car = std::env::var("IBT_CAR").unwrap_or("formulair04".into());
        let mut fs: Vec<_> = std::fs::read_dir(dir().unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(&car)).collect();
        fs.sort();
        for p in fs {
            if std::fs::metadata(&p).unwrap().len() < 25_000_000 {
                continue;
            }
            let Some(t) = read(&p) else { println!("illeggibile {p:?}"); continue };
            let (l, whole) = laps(&t);
            if l.len() < 3 {
                continue;
            }
            let ix: Vec<usize> = l.iter().skip(if l.len() > 4 { 2 } else { 1 }).flat_map(|x| x.a..x.b).collect();
            let nl = l.len() - if l.len() > 4 { 2 } else { 1 };
            print!("{} giri {}/{whole}", &p.file_stem().unwrap().to_string_lossy()[..30.min(p.file_stem().unwrap().len())], l.len());
            let v = t.c("Speed");
            for w in 0..4 {
                let cor: Vec<usize> = ix.iter().copied().filter(|i| t.c("LatAccel")[*i].abs() > 10.0).collect();
                let av = |c: &str| cor.iter().map(|i| t.w(w, c)[*i] as f64).sum::<f64>() / cor.len().max(1) as f64;
                let (o, i) = if w % 2 == 0 { ("tempL", "tempR") } else { ("tempR", "tempL") };
                let col = |c: &str| -> Vec<f32> { ix.iter().map(|i| t.w(w, c)[*i]).collect() };
                let mut rh = col("rideHeight");
                let mut sh = col("shockDefl");
                print!(
                    " | {} {:.0}/{:.0}/{:.0} P{:.0} rh {:.1} {:.1} {:.0} sh {:.0}..{:.0}",
                    WHEELS[w], av(o), av("tempM"), av(i), pc(&mut col("pressure"), 0.5), pc(&mut rh, 0.0) * 1e3, pc(&mut rh, 0.005) * 1e3, pc(&mut rh, 0.5) * 1e3, pc(&mut sh, 0.005) * 1e3, pc(&mut sh, 0.995) * 1e3
                );
            }
            let cnt = |w: usize, f: &dyn Fn(usize, f32) -> bool| ix.iter().filter(|i| v[**i] > 12.0 && f(**i, t.w(w, "speed")[**i] / v[**i])).count() as f64 / t.rate / nl as f64;
            print!(" | blocca");
            for w in 0..4 {
                print!(" {:.2}", cnt(w, &|i, r| t.c("Brake")[i] > 0.2 && r < 0.9));
            }
            print!(" | pattina");
            for w in 2..4 {
                print!(" {:.2}", cnt(w, &|i, r| t.c("Throttle")[i] > 0.5 && r > 1.08));
            }
            println!();
        }
    }
}
