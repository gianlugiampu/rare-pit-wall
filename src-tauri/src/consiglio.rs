//! S3 (30/12/2026, bozza A approvata da Gianluca) · Consiglio di assetto: una modifica alla volta, con il perché.
//! Qui ci sono le regole e la prova in corso; commenti, pista e comandi sono in assetto.rs.
//! FIA F4: i versi delle regolazioni vengono dal manuale iRacing V3 (docs/claude/piano-setup.md del sito);
//! Ligier JS P320 (31/12/2026): stesso metodo, versi dal suo manuale (docs/claude/manuali-setup.md del sito);
//! Ferrari 296 GT3 (31/12/2026): la prima GT3, stesso metodo, versi dal manuale V4, nomi e altezze dal garage di dicembre 2026;
//! Porsche 911 GT3 R (992) (31/12/2026): versi dal manuale V2, nomi e altezze dal garage di dicembre 2026 (il manuale è rimasto agli appoggi);
//! Lamborghini Temerario GT3 (31/12/2026): senza manuale, solo le regolazioni con lo stesso verso su tutte le GT3;
//! altre cinque GT3 (31/12/2026): versi dai manuali (docs/claude/regole-gt3.md del sito), nomi dal garage di dicembre 2026;
//! GTP (31/12/2026): Porsche 963 e BMW M Hybrid V8 dai manuali V2, Ferrari 499P senza manuale (docs/claude/regole-lmp.md del sito);
//! l'ordine e la grandezza dei passi sono una scelta nostra, da rivedere con l'esperienza dei piloti.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Values = BTreeMap<String, String>;

/// CarID iRacing delle auto con le regole. Confronto, prova e diagnosi valgono per tutte;
/// setup di partenza e memoria del team, per ora, solo per la F4
pub const F4: i64 = 148;
pub const LIGIER: i64 = 165;
pub const SFL: i64 = 178;
pub const FERRARI: i64 = 173;
/// Porsche 911 GT3 R (992)
pub const PORSCHE: i64 = 169;
/// Lamborghini Temerario GT3
pub const TEMERARIO: i64 = 220;
/// BMW M4 GT3 EVO
pub const BMW: i64 = 132;
/// Mercedes-AMG GT3 2020
pub const MERCEDES: i64 = 156;
/// Ford Mustang GT3
pub const MUSTANG: i64 = 185;
/// McLaren 720S GT3 EVO
pub const MCLAREN: i64 = 188;
/// Acura NSX GT3 EVO 22
pub const ACURA: i64 = 194;
/// Porsche 963 GTP
pub const P963: i64 = 174;
/// BMW M Hybrid V8
pub const HYBRID: i64 = 159;
/// Ferrari 499P
pub const F499: i64 = 196;
/// tutte le auto con consiglio, setup di partenza e memoria del team
pub const CARS: [i64; 14] = [F4, LIGIER, SFL, FERRARI, PORSCHE, TEMERARIO, BMW, MERCEDES, MUSTANG, MCLAREN, ACURA, P963, HYBRID, F499];
/// giri puliti da fare prima di giudicare
pub const LAPS: u32 = 5;
/// una modifica scartata non si ripropone per un giorno, una al limite per un mese
const DAY: u64 = 86_400;
/// scelte delle molle (N/mm): le prime tre viste nei setup veri, le altre dal manuale (500–1000 lb/in)
const SPRINGS: [f64; 6] = [88.0, 106.0, 124.0, 140.0, 158.0, 175.0];

/// Come si muove una regolazione
enum Kind {
    /// passo conosciuto
    Step,
    /// passo sconosciuto: «il valore subito sopra» o «sotto»
    Next,
    /// parole, dalla più bassa alla più alta
    Words(&'static [&'static str]),
    /// valori che esistono, visti nei setup veri
    List(&'static [f64]),
    /// «Position 2»
    Position,
    /// due lame, «2-3»: si legge come somma × 100 + la prima, così due setup diversi non si confondono
    Pair,
}

struct Adj {
    id: &'static str,
    name: &'static str,
    /// dove si trova nel garage
    path: &'static str,
    keys: &'static [&'static str],
    step: f64,
    min: f64,
    max: f64,
    unit: &'static str,
    dec: usize,
    kind: Kind,
}

const NO: f64 = f64::INFINITY;
const ADJ: [Adj; 12] = [
    Adj { id: "farb", name: "Barra antirollio anteriore", path: "Chassis, Front, ARB Blade", keys: &["Chassis > Front > ArbBlade"], step: 1.0, min: 1.0, max: 5.0, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "rarb", name: "Barra antirollio posteriore", path: "Chassis, Rear, ARB Blade", keys: &["Chassis > Rear > ArbBlade"], step: 1.0, min: 1.0, max: 5.0, unit: "", dec: 0, kind: Kind::Step },
    // il manuale non dice i limiti delle ali e dei freni: se la modifica non si può fare lo dice il pilota
    Adj { id: "fw", name: "Ala anteriore", path: "Tires & Aero, Front Mainplane Angle", keys: &["TiresAero > Aero > FrontMainplaneAngle"], step: 1.0, min: 0.0, max: NO, unit: "°", dec: 0, kind: Kind::Step },
    Adj { id: "rw", name: "Ala posteriore", path: "Tires & Aero, Rear Wing Angle", keys: &["TiresAero > Aero > RearWingAngle"], step: 2.0, min: 0.0, max: NO, unit: "°", dec: 0, kind: Kind::Step },
    Adj { id: "bias", name: "Ripartizione dei freni", path: "Chassis, Front, Brake Pressure Bias", keys: &["Chassis > Front > BrakePressureBias"], step: 0.5, min: 0.0, max: 100.0, unit: "%", dec: 1, kind: Kind::Step },
    Adj { id: "rcomp", name: "Compressione ammortizzatori posteriori", path: "Chassis, Rear, Damper Compression Stiffness", keys: &["Chassis > Rear > DamperCompressionStiffness"], step: 1.0, min: 1.0, max: 10.0, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "fcomp", name: "Compressione ammortizzatori anteriori", path: "Chassis, Front, Damper Compression Stiffness", keys: &["Chassis > Front > DamperCompressionStiffness"], step: 1.0, min: 1.0, max: 10.0, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rreb", name: "Estensione ammortizzatori posteriori", path: "Chassis, Rear, Damper Rebound Stiffness", keys: &["Chassis > Rear > DamperReboundStiffness"], step: 1.0, min: 1.0, max: 10.0, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "push", name: "Puntone anteriore", path: "Chassis, Front, Pushrod Offset", keys: &["Chassis > Front > PushrodOffset"], step: 1.0, min: -NO, max: NO, unit: " mm", dec: 1, kind: Kind::Step },
    Adj { id: "rpush", name: "Puntone posteriore", path: "Chassis, Rear, Pushrod Offset", keys: &["Chassis > Rear > PushrodOffset"], step: 1.0, min: -NO, max: NO, unit: " mm", dec: 1, kind: Kind::Step },
    Adj { id: "rspr", name: "Molle posteriori", path: "Chassis, Left Rear e Right Rear, Spring Rate", keys: &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], step: 18.0, min: 88.0, max: 175.0, unit: " N/mm", dec: 0, kind: Kind::Step },
    Adj { id: "fspr", name: "Molle anteriori", path: "Chassis, Left Front e Right Front, Spring Rate", keys: &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], step: 18.0, min: 88.0, max: 175.0, unit: " N/mm", dec: 0, kind: Kind::Step },
];

/// Ligier JS P320: i versi vengono dal manuale iRacing V2. Il manuale non dice di quanto si muovono ali, barre e molle:
/// lì si propone «il valore subito sopra» o «sotto» e quello vero si legge dal gioco. `step` serve solo a capire che è cambiato
const LIGIER_ADJ: [Adj; 18] = [
    Adj { id: "farb", name: "Barra antirollio anteriore, regolazione", path: "Chassis, Front, ARB Setting", keys: &["Chassis > Front > ArbSetting"], step: 1.0, min: 0.0, max: 2.0, unit: "", dec: 0, kind: Kind::Words(&["Soft", "Medium", "Hard"]) },
    Adj { id: "rarb", name: "Barra antirollio posteriore, regolazione", path: "Chassis, Rear, ARB Setting", keys: &["Chassis > Rear > ArbSetting"], step: 1.0, min: 0.0, max: 2.0, unit: "", dec: 0, kind: Kind::Words(&["Soft", "Medium", "Hard"]) },
    Adj { id: "farbsize", name: "Barra antirollio anteriore, misura", path: "Chassis, Front, ARB Size", keys: &["Chassis > Front > ArbSize"], step: 0.1, min: 0.0, max: NO, unit: " mm", dec: 1, kind: Kind::Next },
    Adj { id: "rarbsize", name: "Barra antirollio posteriore, misura", path: "Chassis, Rear, ARB Size", keys: &["Chassis > Rear > ArbSize"], step: 0.1, min: 0.0, max: NO, unit: " mm", dec: 1, kind: Kind::Next },
    Adj { id: "dive", name: "Alette anteriori", path: "Tires & Aero, Front Dive Planes", keys: &["TiresAero > AeroSettings > FrontDivePlanes"], step: 1.0, min: 0.0, max: 2.0, unit: "", dec: 0, kind: Kind::Words(&["LDF", "MDF", "HDF"]) },
    Adj { id: "gurney", name: "Gurney posteriore", path: "Tires & Aero, Deck Gurney Setting", keys: &["TiresAero > AeroSettings > DeckGurneySetting"], step: 1.0, min: 0.0, max: 1.0, unit: "", dec: 0, kind: Kind::Words(&["Off", "On"]) },
    Adj { id: "flap", name: "Flap dell'ala posteriore", path: "Tires & Aero, Rear Wing Flap Angle", keys: &["TiresAero > AeroSettings > RearWingFlapAngle"], step: 0.1, min: -NO, max: NO, unit: "°", dec: 1, kind: Kind::Next },
    Adj { id: "rw", name: "Ala posteriore", path: "Tires & Aero, Rear Wing Angle", keys: &["TiresAero > AeroSettings > RearWingAngle"], step: 0.1, min: -NO, max: NO, unit: "°", dec: 1, kind: Kind::Next },
    Adj { id: "bias", name: "Ripartizione dei freni", path: "Chassis, Brakes/In-Car Misc, Brake Pressure Bias", keys: &["Chassis > BrakesInCarMisc > BrakePressureBias"], step: 0.5, min: 0.0, max: 100.0, unit: "%", dec: 1, kind: Kind::Step },
    Adj { id: "tc", name: "Controllo di trazione", path: "Chassis, Brakes/In-Car Misc, Traction Control", keys: &["Chassis > BrakesInCarMisc > TractionControl"], step: 1.0, min: 0.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "diff", name: "Precarico del differenziale", path: "Chassis, Rear, Diff Preload", keys: &["Chassis > Rear > DiffPreload"], step: 1.0, min: 0.0, max: NO, unit: " Nm", dec: 0, kind: Kind::Next },
    Adj { id: "rreb", name: "Estensione lenta degli ammortizzatori posteriori", path: "Dampers, Left Rear e Right Rear, LS Rbd Damping", keys: &["Dampers > LeftRearDamper > LsRbdDamping", "Dampers > RightRearDamper > LsRbdDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "fcomp", name: "Compressione veloce degli ammortizzatori anteriori", path: "Dampers, Left Front e Right Front, HS Comp Damping", keys: &["Dampers > LeftFrontDamper > HsCompDamping", "Dampers > RightFrontDamper > HsCompDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rcomp", name: "Compressione veloce degli ammortizzatori posteriori", path: "Dampers, Left Rear e Right Rear, HS Comp Damping", keys: &["Dampers > LeftRearDamper > HsCompDamping", "Dampers > RightRearDamper > HsCompDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "heave", name: "Molla centrale anteriore", path: "Chassis, Front, Heave Spring", keys: &["Chassis > Front > HeaveSpring"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
    Adj { id: "third", name: "Molla centrale posteriore", path: "Chassis, Rear, Third Spring", keys: &["Chassis > Rear > ThirdSpring"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
    Adj { id: "fspr", name: "Molle anteriori", path: "Chassis, Left Front e Right Front, Spring Rate", keys: &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
    Adj { id: "rspr", name: "Molle posteriori", path: "Chassis, Left Rear e Right Rear, Spring Rate", keys: &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
];

/// Super Formula Lights: versi dal manuale iRacing V1, passi visti in 91 file di telemetria veri (17 setup).
/// Il manuale non dice quale «Position» della barra posteriore è più rigida: misurato dal rollio, il numero più alto
/// (a parità di molle, da 1 a 4 il posteriore rolla il 13% in meno)
const SFL_ADJ: [Adj; 14] = [
    Adj { id: "farb", name: "Barra antirollio anteriore, lame", path: "Chassis, Front, ARB Blades", keys: &["Chassis > Front > ArbBlades"], step: 100.0, min: 200.0, max: 1099.0, unit: "", dec: 0, kind: Kind::Pair },
    Adj { id: "rarb", name: "Barra antirollio posteriore, braccio", path: "Chassis, Rear, ARB Arm Length", keys: &["Chassis > Rear > ArbArmLength"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Position },
    Adj { id: "fw", name: "Flap anteriore", path: "Tires & Aero, Front Flap Angle", keys: &["TiresAero > AeroSetup > FrontFlapAngle"], step: 1.0, min: 0.0, max: NO, unit: "°", dec: 0, kind: Kind::Step },
    Adj { id: "rw", name: "Flap superiore dell'ala posteriore", path: "Tires & Aero, Rear Upper Flap", keys: &["TiresAero > AeroSetup > RearUpperFlap"], step: 2.0, min: 0.0, max: NO, unit: "°", dec: 0, kind: Kind::Step },
    Adj { id: "beam", name: "Ala posteriore bassa", path: "Tires & Aero, Rear Beam Wing", keys: &["TiresAero > AeroSetup > RearBeamWing"], step: 1.0, min: 0.0, max: NO, unit: "°", dec: 0, kind: Kind::Step },
    Adj { id: "bias", name: "Ripartizione dei freni", path: "Chassis, Brakes/In-Car Misc, Brake Pressure Bias", keys: &["Chassis > BrakesInCarMisc > BrakePressureBias"], step: 0.5, min: 0.0, max: 100.0, unit: "%", dec: 1, kind: Kind::Step },
    Adj { id: "diff", name: "Precarico del differenziale", path: "Chassis, Differential, Preload", keys: &["Chassis > Differential > Preload"], step: 5.0, min: 0.0, max: NO, unit: " Nm", dec: 0, kind: Kind::Step },
    Adj { id: "fcomp", name: "Compressione ammortizzatori anteriori", path: "Chassis, Left Front e Right Front, Comp Damping", keys: &["Chassis > LeftFront > CompDamping", "Chassis > RightFront > CompDamping"], step: 1.0, min: 1.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "freb", name: "Estensione ammortizzatori anteriori", path: "Chassis, Left Front e Right Front, Rbd Damping", keys: &["Chassis > LeftFront > RbdDamping", "Chassis > RightFront > RbdDamping"], step: 1.0, min: 1.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rcomp", name: "Compressione ammortizzatori posteriori", path: "Chassis, Left Rear e Right Rear, Comp Damping", keys: &["Chassis > LeftRear > CompDamping", "Chassis > RightRear > CompDamping"], step: 1.0, min: 1.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "push", name: "Puntone anteriore", path: "Chassis, Front, P-rod Length Offset", keys: &["Chassis > Front > PRodLengthOffset"], step: 1.0, min: -NO, max: NO, unit: " mm", dec: 1, kind: Kind::Step },
    Adj { id: "rpush", name: "Puntone posteriore", path: "Chassis, Rear, P-rod Length Offset", keys: &["Chassis > Rear > PRodLengthOffset"], step: 1.0, min: -NO, max: NO, unit: " mm", dec: 1, kind: Kind::Step },
    Adj { id: "fspr", name: "Barre di torsione anteriori", path: "Chassis, Left Front e Right Front, Torsion Bar O.D.", keys: &["Chassis > LeftFront > TorsionBarOD", "Chassis > RightFront > TorsionBarOD"], step: 0.28, min: 0.0, max: NO, unit: " mm", dec: 2, kind: Kind::List(&[13.25, 13.57, 13.87, 14.16, 14.44]) },
    Adj { id: "rspr", name: "Molle posteriori", path: "Chassis, Left Rear e Right Rear, Spring Rate", keys: &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], step: 8.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::List(&[149.0, 158.0, 166.0, 175.0]) },
];

/// Ferrari 296 GT3: versi dal manuale iRacing V4. Il manuale non dice di quanto si muovono barre, molle e precarico: «il valore subito
/// sopra» o «sotto». I nomi vengono dal garage di dicembre 2026: le altezze
/// si scrivono in mm (il manuale è rimasto agli appoggi delle molle). ABS da 8 a 12 è da bagnato
const FERRARI_ADJ: [Adj; 16] = [
    Adj { id: "farb", name: "Barra antirollio anteriore", path: "Chassis, Front/Brakes/Lights, ARB Blades", keys: &["Chassis > FrontBrakesLights > ArbBlades"], step: 1.0, min: 0.0, max: NO, unit: "°", dec: 0, kind: Kind::Next },
    Adj { id: "rarb", name: "Barra antirollio posteriore", path: "Chassis, Rear, ARB Blades", keys: &["Chassis > Rear > ArbBlades"], step: 1.0, min: 0.0, max: NO, unit: "°", dec: 0, kind: Kind::Next },
    Adj { id: "rw", name: "Ala posteriore", path: "Chassis, Rear, Rear Wing Angle", keys: &["Chassis > Rear > RearWingAngle"], step: 1.0, min: -NO, max: NO, unit: "°", dec: 0, kind: Kind::Step },
    Adj { id: "rrh", name: "Altezza posteriore", path: "Chassis, Left Rear e Right Rear, Ride Height", keys: &["Chassis > LeftRear > RideHeight", "Chassis > RightRear > RideHeight"], step: 2.0, min: 50.0, max: 92.5, unit: " mm", dec: 1, kind: Kind::Step },
    Adj { id: "frh", name: "Altezza anteriore", path: "Chassis, Left Front e Right Front, Ride Height", keys: &["Chassis > LeftFront > RideHeight", "Chassis > RightFront > RideHeight"], step: 1.0, min: 50.0, max: NO, unit: " mm", dec: 1, kind: Kind::Step },
    Adj { id: "bias", name: "Ripartizione dei freni", path: "Chassis, In-Car Adjustments, Brake Pressure Bias", keys: &["Chassis > InCarAdjustments > BrakePressureBias"], step: 0.5, min: 0.0, max: 100.0, unit: "%", dec: 1, kind: Kind::Step },
    Adj { id: "abs", name: "ABS", path: "Chassis, In-Car Adjustments, ABS Setting", keys: &["Chassis > InCarAdjustments > AbsSetting"], step: 1.0, min: 2.0, max: 7.0, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "tc", name: "Controllo di trazione", path: "Chassis, In-Car Adjustments, TC Setting", keys: &["Chassis > InCarAdjustments > TcSetting"], step: 1.0, min: 2.0, max: 12.0, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "diff", name: "Precarico del differenziale", path: "Chassis, Gears/Differential, Diff Preload", keys: &["Chassis > GearsDifferential > DiffPreload"], step: 1.0, min: 0.0, max: NO, unit: " Nm", dec: 0, kind: Kind::Next },
    Adj { id: "flc", name: "Compressione lenta degli ammortizzatori anteriori", path: "Dampers, Front Dampers, Low Speed Compression Damping", keys: &["Dampers > FrontDampers > LowSpeedCompressionDamping"], step: 1.0, min: 0.0, max: 11.0, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "freb", name: "Estensione lenta degli ammortizzatori anteriori", path: "Dampers, Front Dampers, Low Speed Rebound Damping", keys: &["Dampers > FrontDampers > LowSpeedReboundDamping"], step: 1.0, min: 0.0, max: 11.0, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rreb", name: "Estensione lenta degli ammortizzatori posteriori", path: "Dampers, Rear Dampers, Low Speed Rebound Damping", keys: &["Dampers > RearDampers > LowSpeedReboundDamping"], step: 1.0, min: 0.0, max: 11.0, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "fcomp", name: "Compressione veloce degli ammortizzatori anteriori", path: "Dampers, Front Dampers, High Speed Compression Damping", keys: &["Dampers > FrontDampers > HighSpeedCompressionDamping"], step: 1.0, min: 0.0, max: 11.0, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rcomp", name: "Compressione veloce degli ammortizzatori posteriori", path: "Dampers, Rear Dampers, High Speed Compression Damping", keys: &["Dampers > RearDampers > HighSpeedCompressionDamping"], step: 1.0, min: 0.0, max: 11.0, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "fspr", name: "Molle anteriori", path: "Chassis, Left Front e Right Front, Spring Rate", keys: &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
    Adj { id: "rspr", name: "Molle posteriori", path: "Chassis, Left Rear e Right Rear, Spring Rate", keys: &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
];

/// Le altezze si scrivono in mm e restano quelle quando si cambiano le molle (note iRacing 2024 S3 e 2026 S1).
/// Negli ammortizzatori un numero più basso è più rigido, al contrario della Ferrari
const PORSCHE_ADJ: [Adj; 16] = [
    Adj { id: "farb", name: "Barra antirollio anteriore", path: "Chassis, Front/Brakes/Lights, FARB Setting", keys: &["Chassis > FrontBrakesLights > ArbSetting"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "rarb", name: "Barra antirollio posteriore", path: "Chassis, Rear, RARB Setting", keys: &["Chassis > Rear > RarbSetting"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "rw", name: "Ala posteriore", path: "Chassis, Rear, Wing Setting", keys: &["Chassis > Rear > WingSetting"], step: 1.0, min: -NO, max: NO, unit: "°", dec: 1, kind: Kind::Next },
    Adj { id: "frh", name: "Altezza anteriore", path: "Chassis, Left Front e Right Front, Ride Height", keys: &["Chassis > LeftFront > RideHeight", "Chassis > RightFront > RideHeight"], step: 1.0, min: 50.0, max: NO, unit: " mm", dec: 1, kind: Kind::Step },
    Adj { id: "rrh", name: "Altezza posteriore", path: "Chassis, Left Rear e Right Rear, Ride Height", keys: &["Chassis > LeftRear > RideHeight", "Chassis > RightRear > RideHeight"], step: 2.0, min: 50.0, max: NO, unit: " mm", dec: 1, kind: Kind::Step },
    Adj { id: "bias", name: "Ripartizione dei freni", path: "Chassis, In-Car Adjustments, Brake Pressure Bias", keys: &["Chassis > InCarAdjustments > BrakePressureBias"], step: 0.5, min: 0.0, max: 100.0, unit: "%", dec: 1, kind: Kind::Step },
    Adj { id: "tc", name: "Controllo di trazione", path: "Chassis, In-Car Adjustments, TC Setting", keys: &["Chassis > InCarAdjustments > TcSetting"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "diff", name: "Precarico del differenziale", path: "Chassis, Gears/Differential, Diff Preload", keys: &["Chassis > GearsDifferential > DiffPreload"], step: 1.0, min: 0.0, max: NO, unit: " Nm", dec: 0, kind: Kind::Next },
    Adj { id: "flc", name: "Compressione lenta degli ammortizzatori anteriori", path: "Dampers, Front Dampers, Low Speed Compression Damping", keys: &["Dampers > FrontDampers > LowSpeedCompressionDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "freb", name: "Estensione lenta degli ammortizzatori anteriori", path: "Dampers, Front Dampers, Low Speed Rebound Damping", keys: &["Dampers > FrontDampers > LowSpeedReboundDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rlc", name: "Compressione lenta degli ammortizzatori posteriori", path: "Dampers, Rear Dampers, Low Speed Compression Damping", keys: &["Dampers > RearDampers > LowSpeedCompressionDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rreb", name: "Estensione lenta degli ammortizzatori posteriori", path: "Dampers, Rear Dampers, Low Speed Rebound Damping", keys: &["Dampers > RearDampers > LowSpeedReboundDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "fcomp", name: "Compressione veloce degli ammortizzatori anteriori", path: "Dampers, Front Dampers, High Speed Compression Damping", keys: &["Dampers > FrontDampers > HighSpeedCompressionDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rcomp", name: "Compressione veloce degli ammortizzatori posteriori", path: "Dampers, Rear Dampers, High Speed Compression Damping", keys: &["Dampers > RearDampers > HighSpeedCompressionDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "fspr", name: "Molle anteriori", path: "Chassis, Left Front e Right Front, Spring Rate", keys: &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
    Adj { id: "rspr", name: "Molle posteriori", path: "Chassis, Left Rear e Right Rear, Spring Rate", keys: &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
];

/// Il manuale non c'è. Barre e ammortizzatori restano fuori: il verso cambia da una GT3 all'altra (nella Corvette la barra
/// con il numero più alto è la più morbida). ABS e controllo di trazione si fermano a 7: nelle altre GT3 oltre si va sul bagnato
const TEMERARIO_ADJ: [Adj; 9] = [
    Adj { id: "rw", name: "Ala posteriore", path: "Chassis, Rear, Rear Wing Angle", keys: &["Chassis > Rear > RearWingAngle"], step: 1.0, min: -NO, max: NO, unit: "°", dec: 0, kind: Kind::Step },
    Adj { id: "frh", name: "Altezza anteriore", path: "Chassis, Left Front e Right Front, Ride Height", keys: &["Chassis > LeftFront > RideHeight", "Chassis > RightFront > RideHeight"], step: 1.0, min: 50.0, max: NO, unit: " mm", dec: 1, kind: Kind::Step },
    Adj { id: "rrh", name: "Altezza posteriore", path: "Chassis, Left Rear e Right Rear, Ride Height", keys: &["Chassis > LeftRear > RideHeight", "Chassis > RightRear > RideHeight"], step: 2.0, min: 50.0, max: NO, unit: " mm", dec: 1, kind: Kind::Step },
    Adj { id: "bias", name: "Ripartizione dei freni", path: "Chassis, In-Car Adjustments, Brake Pressure Bias", keys: &["Chassis > InCarAdjustments > BrakePressureBias"], step: 0.5, min: 0.0, max: 100.0, unit: "%", dec: 1, kind: Kind::Step },
    Adj { id: "abs", name: "ABS", path: "Chassis, In-Car Adjustments, ABS Setting", keys: &["Chassis > InCarAdjustments > AbsSetting"], step: 1.0, min: 1.0, max: 7.0, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "tc", name: "Controllo di trazione", path: "Chassis, In-Car Adjustments, TC Setting", keys: &["Chassis > InCarAdjustments > TcSetting"], step: 1.0, min: 1.0, max: 7.0, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "diff", name: "Precarico del differenziale", path: "Chassis, Gears/Differential, Diff Preload", keys: &["Chassis > GearsDifferential > DiffPreload"], step: 1.0, min: 0.0, max: NO, unit: " Nm", dec: 0, kind: Kind::Next },
    Adj { id: "fspr", name: "Molle anteriori", path: "Chassis, Left Front e Right Front, Spring Rate", keys: &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
    Adj { id: "rspr", name: "Molle posteriori", path: "Chassis, Left Rear e Right Rear, Spring Rate", keys: &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
];

// ——— Le altre GT3: le voci uguali per tutte, poi una tabella per auto con i suoi nomi, le sue scale e i suoi versi ———
const G_FRH: Adj = Adj { id: "frh", name: "Altezza anteriore", path: "Chassis, Left Front e Right Front, Ride Height", keys: &["Chassis > LeftFront > RideHeight", "Chassis > RightFront > RideHeight"], step: 1.0, min: 50.0, max: NO, unit: " mm", dec: 1, kind: Kind::Step };
const G_BIAS: Adj = Adj { id: "bias", name: "Ripartizione dei freni", path: "Chassis, In-Car Adjustments, Brake Pressure Bias", keys: &["Chassis > InCarAdjustments > BrakePressureBias"], step: 0.5, min: 0.0, max: 100.0, unit: "%", dec: 1, kind: Kind::Step };
const G_DIFF: Adj = Adj { id: "diff", name: "Precarico del differenziale", path: "Chassis, Gears/Differential, Diff Preload", keys: &["Chassis > GearsDifferential > DiffPreload"], step: 1.0, min: 0.0, max: NO, unit: " Nm", dec: 0, kind: Kind::Next };
/// McLaren e Mercedes: senza rapporti la pagina si chiama solo Differential
const G_DIFF_ONLY: Adj = Adj { path: "Chassis, Differential, Diff Preload", keys: &["Chassis > Differential > DiffPreload"], ..G_DIFF };
const G_FSPR: Adj = Adj { id: "fspr", name: "Molle anteriori", path: "Chassis, Left Front e Right Front, Spring Rate", keys: &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next };
const G_RSPR: Adj = Adj { id: "rspr", name: "Molle posteriori", path: "Chassis, Left Rear e Right Rear, Spring Rate", keys: &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next };
const fn g_rrh(step: f64, max: f64) -> Adj {
    Adj { id: "rrh", name: "Altezza posteriore", path: "Chassis, Left Rear e Right Rear, Ride Height", keys: &["Chassis > LeftRear > RideHeight", "Chassis > RightRear > RideHeight"], step, min: 50.0, max, unit: " mm", dec: 1, kind: Kind::Step }
}
const fn g_bar(id: &'static str, path: &'static str, keys: &'static [&'static str], max: f64) -> Adj {
    Adj { id, name: if id.as_bytes()[0] == b'f' { "Barra antirollio anteriore" } else { "Barra antirollio posteriore" }, path, keys, step: 1.0, min: 1.0, max, unit: "", dec: 0, kind: Kind::Step }
}
/// `half` = il garage o il manuale mostrano anche mezzi gradi: lo scatto non si sa
const fn g_wing(path: &'static str, keys: &'static [&'static str], half: bool) -> Adj {
    Adj { id: "rw", name: "Ala posteriore", path, keys, step: 1.0, min: -NO, max: NO, unit: "°", dec: if half { 1 } else { 0 }, kind: if half { Kind::Next } else { Kind::Step } }
}
/// Solo le posizioni da asciutto
const fn g_aid(id: &'static str, min: f64, max: f64) -> Adj {
    let abs = id.as_bytes()[0] == b'a';
    Adj {
        id,
        name: if abs { "ABS" } else { "Controllo di trazione" },
        path: if abs { "Chassis, In-Car Adjustments, ABS Setting" } else { "Chassis, In-Car Adjustments, TC Setting" },
        keys: if abs { &["Chassis > InCarAdjustments > AbsSetting"] } else { &["Chassis > InCarAdjustments > TcSetting"] },
        step: 1.0,
        min,
        max,
        unit: "",
        dec: 0,
        kind: Kind::Step,
    }
}
macro_rules! damper {
    ($id:literal, $name:literal, $end:literal, $what:literal, $key:literal, $min:literal, $max:literal) => {
        Adj { id: $id, name: $name, path: concat!("Dampers, ", $end, " Dampers, ", $what, " Damping"), keys: &[concat!("Dampers > ", $end, "Dampers > ", $key, "Damping")], step: 1.0, min: $min, max: $max, unit: " clic", dec: 0, kind: Kind::Step }
    };
    (wheels $id:literal, $name:literal, $end:literal, $what:literal, $key:literal, $min:literal, $max:literal) => {
        Adj { id: $id, name: $name, path: concat!("Dampers, Left ", $end, " e Right ", $end, ", ", $what, " Damping"), keys: &[concat!("Dampers > Left", $end, " > ", $key, "Damping"), concat!("Dampers > Right", $end, " > ", $key, "Damping")], step: 1.0, min: $min, max: $max, unit: " clic", dec: 0, kind: Kind::Step }
    };
}

/// Il manuale è della versione prima della EVO: barre e ammortizzatori hanno un'altra scala, quindi niente consigli.
/// Altezza dietro da 50 a 95 mm. ABS e controllo di trazione si fermano a 6
const BMW_ADJ: [Adj; 9] = [g_wing("Chassis, Rear, Wing Angle", &["Chassis > Rear > WingAngle"], false), G_FRH, g_rrh(2.0, 95.0), G_BIAS, g_aid("abs", 1.0, 6.0), g_aid("tc", 1.0, 6.0), G_DIFF, G_FSPR, G_RSPR];

/// Barre da D1 (morbida) a D6 davanti e D7 dietro. Controllo di trazione al contrario: il numero più basso aiuta di più.
/// ABS fuori: il manuale dice due cose opposte
const MERCEDES_ADJ: [Adj; 15] = [
    Adj { kind: Kind::Words(&["D1", "D2", "D3", "D4", "D5", "D6"]), min: 0.0, ..g_bar("farb", "Chassis, Front/Brakes/Lights, ARB Setting", &["Chassis > FrontBrakesLights > ArbSetting"], 5.0) },
    Adj { kind: Kind::Words(&["D1", "D2", "D3", "D4", "D5", "D6", "D7"]), min: 0.0, ..g_bar("rarb", "Chassis, Rear, RARB Rate", &["Chassis > Rear > RarbRate"], 6.0) },
    g_wing("Chassis, Rear, Wing Angle", &["Chassis > Rear > WingAngle"], false),
    G_FRH,
    g_rrh(2.0, NO),
    G_BIAS,
    g_aid("tc", 1.0, 11.0),
    G_DIFF_ONLY,
    damper!(wheels "flc", "Compressione lenta degli ammortizzatori anteriori", "Front", "LS Comp", "LsComp", 0.0, 11.0),
    damper!(wheels "freb", "Estensione lenta degli ammortizzatori anteriori", "Front", "LS Rbd", "LsRbd", 0.0, 11.0),
    damper!(wheels "rreb", "Estensione lenta degli ammortizzatori posteriori", "Rear", "LS Rbd", "LsRbd", 0.0, 11.0),
    damper!(wheels "fcomp", "Compressione veloce degli ammortizzatori anteriori", "Front", "HS Comp", "HsComp", 0.0, 11.0),
    damper!(wheels "rcomp", "Compressione veloce degli ammortizzatori posteriori", "Rear", "HS Comp", "HsComp", 0.0, 11.0),
    G_FSPR,
    G_RSPR,
];

const MUSTANG_ADJ: [Adj; 16] = [
    g_bar("farb", "Chassis, Front/Brakes/Lights, ARB Blades", &["Chassis > FrontBrakesLights > ArbBlades"], 5.0),
    g_bar("rarb", "Chassis, Rear, RARB Blades", &["Chassis > Rear > RarbBlades"], 5.0),
    g_wing("Chassis, Rear, Rear Wing Angle", &["Chassis > Rear > RearWingAngle"], true),
    G_FRH,
    g_rrh(2.0, NO),
    G_BIAS,
    g_aid("abs", 2.0, 7.0),
    g_aid("tc", 2.0, 7.0),
    G_DIFF,
    damper!("flc", "Compressione lenta degli ammortizzatori anteriori", "Front", "Low Speed Compression", "LowSpeedCompression", 0.0, 11.0),
    damper!("freb", "Estensione lenta degli ammortizzatori anteriori", "Front", "Low Speed Rebound", "LowSpeedRebound", 0.0, 11.0),
    damper!("rreb", "Estensione lenta degli ammortizzatori posteriori", "Rear", "Low Speed Rebound", "LowSpeedRebound", 0.0, 11.0),
    damper!("fcomp", "Compressione veloce degli ammortizzatori anteriori", "Front", "High Speed Compression", "HighSpeedCompression", 0.0, 11.0),
    damper!("rcomp", "Compressione veloce degli ammortizzatori posteriori", "Rear", "High Speed Compression", "HighSpeedCompression", 0.0, 11.0),
    G_FSPR,
    G_RSPR,
];

/// Negli ammortizzatori un numero più basso è più rigido, come sulla Porsche. Barra anteriore fuori: il manuale si contraddice
const MCLAREN_ADJ: [Adj; 16] = [
    g_bar("rarb", "Chassis, Rear, ARB Blades", &["Chassis > Rear > ArbBlades"], 7.0),
    g_wing("Chassis, Rear, Rear Wing Angle", &["Chassis > Rear > RearWingAngle"], true),
    G_FRH,
    g_rrh(2.0, NO),
    G_BIAS,
    g_aid("abs", 2.0, 7.0),
    g_aid("tc", 2.0, 7.0),
    G_DIFF_ONLY,
    damper!("flc", "Compressione lenta degli ammortizzatori anteriori", "Front", "Low Speed Compression", "LowSpeedCompression", 0.0, 40.0),
    damper!("freb", "Estensione lenta degli ammortizzatori anteriori", "Front", "Low Speed Rebound", "LowSpeedRebound", 0.0, 40.0),
    damper!("rlc", "Compressione lenta degli ammortizzatori posteriori", "Rear", "Low Speed Compression", "LowSpeedCompression", 0.0, 40.0),
    damper!("rreb", "Estensione lenta degli ammortizzatori posteriori", "Rear", "Low Speed Rebound", "LowSpeedRebound", 0.0, 40.0),
    damper!("fcomp", "Compressione veloce degli ammortizzatori anteriori", "Front", "High Speed Compression", "HighSpeedCompression", 0.0, 50.0),
    damper!("rcomp", "Compressione veloce degli ammortizzatori posteriori", "Rear", "High Speed Compression", "HighSpeedCompression", 0.0, 50.0),
    G_FSPR,
    G_RSPR,
];

/// La più sensibile all'altezza dietro: un millimetro alla volta
const ACURA_ADJ: [Adj; 16] = [
    g_bar("farb", "Chassis, Front/Brakes, ARB Blades", &["Chassis > FrontBrakes > ArbBlades"], 8.0),
    g_bar("rarb", "Chassis, Rear, ARB Blades", &["Chassis > Rear > ArbBlades"], 5.0),
    g_wing("Chassis, Rear, Rear Wing Angle", &["Chassis > Rear > RearWingAngle"], false),
    G_FRH,
    g_rrh(1.0, NO),
    G_BIAS,
    g_aid("abs", 2.0, 7.0),
    g_aid("tc", 2.0, 7.0),
    G_DIFF,
    damper!("flc", "Compressione lenta degli ammortizzatori anteriori", "Front", "Low Speed Compression", "LowSpeedCompression", 1.0, 16.0),
    damper!("freb", "Estensione lenta degli ammortizzatori anteriori", "Front", "Low Speed Rebound", "LowSpeedRebound", 1.0, 16.0),
    damper!("rreb", "Estensione lenta degli ammortizzatori posteriori", "Rear", "Low Speed Rebound", "LowSpeedRebound", 1.0, 16.0),
    damper!("fcomp", "Compressione veloce degli ammortizzatori anteriori", "Front", "High Speed Compression", "HighSpeedCompression", 1.0, 16.0),
    damper!("rcomp", "Compressione veloce degli ammortizzatori posteriori", "Rear", "High Speed Compression", "HighSpeedCompression", 1.0, 16.0),
    G_FSPR,
    G_RSPR,
];

/// Le misure delle barre delle GTP: nel garage visti Soft, Medium e Stiff; «staccata» viene dai manuali, il consiglio non la propone
pub const SIZES: &[&str] = &["Disconnected", "Soft", "Medium", "Stiff"];
/// Ferrari 499P: viste A e B, le altre sono previste
pub const LETTERS: &[&str] = &["Disconnected", "A", "B", "C", "D", "E"];
/// Porsche 963: versi dal manuale V2, nomi dal garage del 31/12/2026 (docs/claude/regole-lmp.md del sito)
const P963_ADJ: [Adj; 17] = [
    Adj { id: "rw", name: "Ala posteriore", path: "Tires & Aero, Rear Wing Angle", keys: &["TiresAero > AeroSettings > RearWingAngle"], step: 1.0, min: 0.0, max: NO, unit: "°", dec: 0, kind: Kind::Next },
    Adj { id: "bias", name: "Ripartizione dei freni", path: "Brakes/Drive Unit, Brake Spec, Brake Pressure Bias", keys: &["BrakesDriveUnit > BrakeSpec > BrakePressureBias"], step: 0.5, min: 0.0, max: 100.0, unit: "%", dec: 2, kind: Kind::Step },
    Adj { id: "tcs", name: "Controllo di trazione, Slip", path: "Brakes/Drive Unit, Traction Control, Traction Control Slip", keys: &["BrakesDriveUnit > TractionControl > TractionControlSlip"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "tcg", name: "Controllo di trazione, Gain", path: "Brakes/Drive Unit, Traction Control, Traction Control Gain", keys: &["BrakesDriveUnit > TractionControl > TractionControlGain"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "diff", name: "Precarico del differenziale", path: "Brakes/Drive Unit, Rear Diff Spec, Preload", keys: &["BrakesDriveUnit > RearDiffSpec > Preload"], step: 1.0, min: 0.0, max: NO, unit: " Nm", dec: 0, kind: Kind::Next },
    Adj { id: "heave", name: "Molla centrale anteriore", path: "Chassis, Front, Heave Spring", keys: &["Chassis > Front > HeaveSpring"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
    Adj { id: "third", name: "Molla centrale posteriore", path: "Chassis, Rear, Third Spring", keys: &["Chassis > Rear > ThirdSpring"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
    Adj { id: "rspr", name: "Molle posteriori", path: "Chassis, Left Rear e Right Rear, Spring Rate", keys: &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
    Adj { id: "rpush", name: "Puntone posteriore", path: "Chassis, Rear, Pushrod Length Offset", keys: &["Chassis > Rear > PushrodLengthOffset"], step: 1.0, min: -NO, max: NO, unit: " mm", dec: 1, kind: Kind::Step },
    Adj { id: "rarbsize", name: "Barra antirollio posteriore, misura", path: "Chassis, Rear, ARB Size", keys: &["Chassis > Rear > ArbSize"], step: 1.0, min: 1.0, max: 3.0, unit: "", dec: 0, kind: Kind::Words(SIZES) },
    Adj { id: "farb", name: "Barra antirollio anteriore, regolazione", path: "Chassis, Front, ARB Adj", keys: &["Chassis > Front > ArbAdj"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "rarb", name: "Barra antirollio posteriore, regolazione", path: "Chassis, Rear, ARB Adj", keys: &["Chassis > Rear > ArbAdj"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "roll", name: "Molla di rollio anteriore", path: "Chassis, Front, Roll Spring", keys: &["Chassis > Front > RollSpring"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
    Adj { id: "fcomp", name: "Compressione veloce dell'ammortizzatore centrale anteriore", path: "Dampers, Front Heave, HS Comp Damping", keys: &["Dampers > FrontHeave > HsCompDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rcomp", name: "Compressione veloce degli ammortizzatori posteriori", path: "Dampers, Left Rear e Right Rear, HS Comp Damping", keys: &["Dampers > LeftRear > HsCompDamping", "Dampers > RightRear > HsCompDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rslope", name: "Pendenza della compressione veloce, dietro", path: "Dampers, Left Rear e Right Rear, HS Comp Damp Slope", keys: &["Dampers > LeftRear > HsCompDampSlope", "Dampers > RightRear > HsCompDampSlope"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rreb", name: "Estensione lenta degli ammortizzatori posteriori", path: "Dampers, Left Rear e Right Rear, LS Rbd Damping", keys: &["Dampers > LeftRear > LsRbdDamping", "Dampers > RightRear > LsRbdDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
];
/// BMW M Hybrid V8: come la 963, con barre di torsione e ammortizzatori per ruota davanti
const HYBRID_ADJ: [Adj; 19] = [
    Adj { id: "rw", name: "Ala posteriore", path: "Tires & Aero, Rear Wing Angle", keys: &["TiresAero > AeroSettings > RearWingAngle"], step: 1.0, min: 0.0, max: NO, unit: "°", dec: 0, kind: Kind::Next },
    Adj { id: "bias", name: "Ripartizione dei freni", path: "Brakes/Drive Unit, Brake Spec, Brake Pressure Bias", keys: &["BrakesDriveUnit > BrakeSpec > BrakePressureBias"], step: 0.5, min: 0.0, max: 100.0, unit: "%", dec: 2, kind: Kind::Step },
    Adj { id: "tcs", name: "Controllo di trazione, Slip", path: "Brakes/Drive Unit, Traction Control, Traction Control Slip", keys: &["BrakesDriveUnit > TractionControl > TractionControlSlip"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "tcg", name: "Controllo di trazione, Gain", path: "Brakes/Drive Unit, Traction Control, Traction Control Gain", keys: &["BrakesDriveUnit > TractionControl > TractionControlGain"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "diff", name: "Precarico del differenziale", path: "Brakes/Drive Unit, Rear Diff Spec, Preload", keys: &["BrakesDriveUnit > RearDiffSpec > Preload"], step: 1.0, min: 0.0, max: NO, unit: " Nm", dec: 0, kind: Kind::Next },
    Adj { id: "heave", name: "Molla centrale anteriore", path: "Chassis, Front, Heave Spring", keys: &["Chassis > Front > HeaveSpring"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
    Adj { id: "third", name: "Molla centrale posteriore", path: "Chassis, Rear, Third Spring", keys: &["Chassis > Rear > ThirdSpring"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
    Adj { id: "rspr", name: "Molle posteriori", path: "Chassis, Left Rear e Right Rear, Spring Rate", keys: &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], step: 1.0, min: 0.0, max: NO, unit: " N/mm", dec: 0, kind: Kind::Next },
    Adj { id: "rpush", name: "Puntone posteriore", path: "Chassis, Rear, Pushrod Length Offset", keys: &["Chassis > Rear > PushrodLengthOffset"], step: 1.0, min: -NO, max: NO, unit: " mm", dec: 1, kind: Kind::Step },
    Adj { id: "rarbsize", name: "Barra antirollio posteriore, misura", path: "Chassis, Rear, ARB Size", keys: &["Chassis > Rear > ArbSize"], step: 1.0, min: 1.0, max: 3.0, unit: "", dec: 0, kind: Kind::Words(SIZES) },
    Adj { id: "farb", name: "Barra antirollio anteriore, lame", path: "Chassis, Front, ARB Blades", keys: &["Chassis > Front > ArbBlades"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "farbsize", name: "Barra antirollio anteriore, misura", path: "Chassis, Front, ARB Size", keys: &["Chassis > Front > ArbSize"], step: 1.0, min: 1.0, max: 3.0, unit: "", dec: 0, kind: Kind::Words(SIZES) },
    Adj { id: "rarb", name: "Barra antirollio posteriore, lame", path: "Chassis, Rear, ARB Blades", keys: &["Chassis > Rear > ArbBlades"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "fspr", name: "Barre di torsione anteriori", path: "Chassis, Left Front e Right Front, Torsion Bar O.D.", keys: &["Chassis > LeftFront > TorsionBarOD", "Chassis > RightFront > TorsionBarOD"], step: 0.1, min: 0.0, max: NO, unit: " mm", dec: 2, kind: Kind::Next },
    Adj { id: "fcomp", name: "Compressione veloce degli ammortizzatori anteriori", path: "Chassis, Left Front e Right Front, HS Comp Damping", keys: &["Chassis > LeftFront > HsCompDamping", "Chassis > RightFront > HsCompDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "fslope", name: "Pendenza della compressione veloce, davanti", path: "Chassis, Left Front e Right Front, HS Comp Damp Slope", keys: &["Chassis > LeftFront > HsCompDampSlope", "Chassis > RightFront > HsCompDampSlope"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rcomp", name: "Compressione veloce degli ammortizzatori posteriori", path: "Chassis, Left Rear e Right Rear, HS Comp Damping", keys: &["Chassis > LeftRear > HsCompDamping", "Chassis > RightRear > HsCompDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rslope", name: "Pendenza della compressione veloce, dietro", path: "Chassis, Left Rear e Right Rear, HS Comp Damp Slope", keys: &["Chassis > LeftRear > HsCompDampSlope", "Chassis > RightRear > HsCompDampSlope"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
    Adj { id: "rreb", name: "Estensione lenta degli ammortizzatori posteriori", path: "Chassis, Left Rear e Right Rear, LS Rbd Damping", keys: &["Chassis > LeftRear > LsRbdDamping", "Chassis > RightRear > LsRbdDamping"], step: 1.0, min: 0.0, max: NO, unit: " clic", dec: 0, kind: Kind::Step },
];
/// Ferrari 499P: senza manuale. Molle, torsioni e puntone davanti misurati nel garage; barre antirollio, ammortizzatori e puntone dietro fuori
const F499_ADJ: [Adj; 10] = [
    Adj { id: "rw", name: "Ala posteriore", path: "Tires & Aero, Rear Wing Angle", keys: &["TiresAero > AeroSettings > RearWingAngle"], step: 1.0, min: 0.0, max: NO, unit: "°", dec: 0, kind: Kind::Next },
    Adj { id: "bias", name: "Ripartizione dei freni", path: "Systems, Brake Spec, Brake Pressure Bias", keys: &["Systems > BrakeSpec > BrakePressureBias"], step: 0.5, min: 0.0, max: 100.0, unit: "%", dec: 2, kind: Kind::Step },
    Adj { id: "tcs", name: "Controllo di trazione, Slip", path: "Systems, Traction Control, Traction Control Slip", keys: &["Systems > TractionControl > TractionControlSlip"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "tcg", name: "Controllo di trazione, Gain", path: "Systems, Traction Control, Traction Control Gain", keys: &["Systems > TractionControl > TractionControlGain"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "diff", name: "Precarico del differenziale", path: "Systems, Rear Diff Spec, Preload", keys: &["Systems > RearDiffSpec > Preload"], step: 1.0, min: 0.0, max: NO, unit: " Nm", dec: 0, kind: Kind::Next },
    Adj { id: "heave", name: "Molla centrale anteriore", path: "Chassis, Front, Heave Spring", keys: &["Chassis > Front > HeaveSpring"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "third", name: "Molla centrale posteriore", path: "Chassis, Rear, Heave Spring", keys: &["Chassis > Rear > HeaveSpring"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Step },
    Adj { id: "push", name: "Puntone anteriore", path: "Chassis, Front, Pushrod Length Delta", keys: &["Chassis > Front > PushrodLengthDelta"], step: 1.0, min: -NO, max: NO, unit: " mm", dec: 1, kind: Kind::Step },
    Adj { id: "fspr", name: "Barre di torsione anteriori", path: "Chassis, Left Front e Right Front, Torsion Bar O.D.", keys: &["Chassis > LeftFront > TorsionBarOD", "Chassis > RightFront > TorsionBarOD"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Next },
    Adj { id: "rspr", name: "Barre di torsione posteriori", path: "Chassis, Left Rear e Right Rear, Torsion Bar O.D.", keys: &["Chassis > LeftRear > TorsionBarOD", "Chassis > RightRear > TorsionBarOD"], step: 1.0, min: 1.0, max: NO, unit: "", dec: 0, kind: Kind::Next },
];
const HEIGHT: &str = "Dopo il cambio rimetti le altezze di prima con i puntoni (minimo 20 mm davanti, 30 dietro).";
const LIGIER_HEIGHT: &str = "Dopo il cambio rimetti le altezze di prima con i puntoni (Pushrod Length Adj).";
const SFL_HEIGHT: &str = "Dopo il cambio rimetti le altezze di prima con i puntoni (P-rod Length Offset).";

#[derive(Clone, Copy)]
struct Rule {
    adj: &'static str,
    dir: f64,
    why: &'static str,
    lose: &'static str,
}
const fn r(adj: &'static str, dir: f64, why: &'static str, lose: &'static str) -> Rule {
    Rule { adj, dir, why, lose }
}
const RARB_SOFT: Rule = r("rarb", -1.0, "Più morbida dietro: le posteriori tengono di più.", "L'auto risponde più piano nei cambi di direzione.");
const RSPR_SOFT: Rule = r("rspr", -1.0, "Molle più morbide: più presa quando apri il gas.", "L'auto si muove di più nel veloce.");
const RCOMP_SOFT: Rule = r("rcomp", -1.0, "Più morbidi dietro: più presa in uscita quando apri il gas.", "Posteriore meno pronto nei cambi di direzione.");

/// (problema, strade in ordine)
const RULES: [(&str, &[Rule]); 10] = [
    ("under_slow", &[
        r("farb", -1.0, "Più morbida davanti: le anteriori tengono di più nelle curve lente.", "Sterzo un po' meno pronto e più rollio nel veloce."),
        r("rarb", 1.0, "Più rigida dietro: il posteriore aiuta l'auto a girare.", "Meno presa dietro, soprattutto in uscita."),
        r("fspr", -1.0, "Molle più morbide: più presa meccanica davanti.", "L'auto si muove di più nel veloce."),
    ]),
    ("under_fast", &[
        r("fw", 1.0, "Più carico davanti: è la regolazione più forte nelle curve veloci.", "Il posteriore diventa più leggero nel veloce."),
        r("rw", -1.0, "Meno carico dietro: l'anteriore pesa di più nel veloce, e in rettilineo guadagni.", "Posteriore più leggero nei curvoni."),
    ]),
    ("over_slow", &[RARB_SOFT, RSPR_SOFT]),
    ("over_fast", &[
        r("rw", 1.0, "Più carico dietro: il posteriore è più fermo nel veloce.", "Meno velocità in rettilineo."),
        r("fw", -1.0, "Meno carico davanti: l'equilibrio torna verso il posteriore.", "Un po' meno velocità in tutte le curve veloci."),
    ]),
    ("brake", &[
        r("bias", 1.0, "Più freno davanti: il posteriore resta più fermo in frenata.", "Le anteriori si bloccano più facilmente."),
        r("rreb", 1.0, "Il posteriore si alza più piano quando freni: frenata più stabile.", "Troppa può staccare la gomma da terra sulle buche."),
    ]),
    ("lock", &[r("bias", -1.0, "Meno freno davanti: le anteriori si bloccano più tardi.", "Il posteriore è un po' meno stabile in frenata.")]),
    ("traction", &[RCOMP_SOFT, RARB_SOFT, RSPR_SOFT]),
    ("bottom", &[
        r("push", 1.0, "Alza l'auto davanti: il fondo tocca di meno.", "Meno carico davanti: può comparire sottosterzo nel veloce."),
        r("fspr", 1.0, "Molle più rigide: l'auto si abbassa meno in velocità.", "Meno presa sullo sconnesso."),
    ]),
    // tocca dietro: le stesse due strade, sull'altro asse
    ("bottom_rear", &[
        r("rpush", 1.0, "Alza l'auto dietro: il fondo tocca di meno.", "Il posteriore può diventare più leggero nel veloce. L'altezza dietro non può superare 40 mm."),
        r("rspr", 1.0, "Molle più rigide: l'auto si abbassa meno in velocità.", "Meno trazione in uscita dalle curve lente."),
    ]),
    ("kerb", &[r("fcomp", -1.0, "Più morbidi davanti: più presa e colpi più dolci.", "Inserimento un po' meno pronto."), RCOMP_SOFT]),
];

const L_RARB_SOFT: Rule = r("rarb", -1.0, "Più morbida dietro: le posteriori tengono di più.", "L'auto risponde più piano e può sottosterzare un po'.");
const L_RARBSIZE_SOFT: Rule = r("rarbsize", -1.0, "Barra più sottile dietro: più presa al posteriore.", "Più rollio e sterzo meno pronto.");
const L_RSPR_SOFT: Rule = r("rspr", -1.0, "Molle più morbide dietro: più presa quando apri il gas.", "Il posteriore si abbassa di più nel veloce e l'equilibrio cambia.");

const LIGIER_RULES: [(&str, &[Rule]); 10] = [
    ("under_slow", &[
        r("farb", -1.0, "Più morbida davanti: le anteriori tengono di più.", "Più rollio e sterzo un po' meno pronto."),
        r("rarb", 1.0, "Più rigida dietro: il posteriore aiuta l'auto a girare.", "Meno presa dietro, soprattutto in uscita."),
        r("farbsize", -1.0, "Barra più sottile davanti: più presa alle anteriori.", "Più rollio e sterzo un po' meno pronto."),
        r("diff", -1.0, "Meno precarico: l'auto gira meglio in ingresso e a centro curva.", "Posteriore meno fermo quando lasci il gas."),
        r("fspr", -1.0, "Molle più morbide davanti: più presa meccanica.", "L'auto si abbassa di più davanti nel veloce."),
    ]),
    ("under_fast", &[
        r("dive", 1.0, "Più carico davanti: l'equilibrio si sposta in avanti.", "Un po' di velocità in rettilineo, e il posteriore diventa più leggero nel veloce."),
        r("flap", -1.0, "Meno carico dietro: l'anteriore pesa di più nel veloce, e in rettilineo guadagni.", "Posteriore più leggero nei curvoni."),
        r("rw", -1.0, "Meno carico dietro, in modo più deciso del flap.", "Posteriore più leggero nei curvoni."),
    ]),
    ("over_slow", &[
        L_RARB_SOFT,
        r("farb", 1.0, "Più rigida davanti: l'equilibrio torna verso il posteriore.", "Meno presa davanti nelle curve lente."),
        L_RARBSIZE_SOFT,
        L_RSPR_SOFT,
    ]),
    ("over_fast", &[
        r("gurney", 1.0, "Più carico dietro e più carico in tutto.", "Meno velocità in rettilineo."),
        r("flap", 1.0, "Più carico dietro: il posteriore è più fermo nel veloce.", "Meno velocità in rettilineo."),
        r("rw", 1.0, "Più carico dietro, in modo più deciso del flap.", "Meno velocità in rettilineo."),
        r("dive", -1.0, "Meno carico davanti: l'equilibrio torna verso il posteriore.", "Meno velocità in tutte le curve veloci."),
    ]),
    ("brake", &[
        r("bias", 1.0, "Più freno davanti: il posteriore resta più fermo in frenata.", "Le anteriori si bloccano più facilmente."),
        r("rreb", 1.0, "Il posteriore si alza più piano quando freni: frenata più stabile.", "Troppa può staccare la gomma da terra sulle buche."),
        r("diff", 1.0, "Più precarico: il posteriore è più fermo quando lasci il gas.", "Più sottosterzo in ingresso e a centro curva."),
    ]),
    ("lock", &[r("bias", -1.0, "Meno freno davanti: le anteriori si bloccano più tardi.", "Il posteriore è un po' meno stabile in frenata.")]),
    ("traction", &[r("tc", 1.0, "Il controllo di trazione interviene prima: le posteriori pattinano meno.", "Se interviene troppo perdi spinta in uscita."), L_RARB_SOFT, L_RARBSIZE_SOFT, L_RSPR_SOFT]),
    // il manuale non dice da che parte il puntone alza l'auto: si passa dalle molle centrali
    ("bottom", &[
        r("heave", 1.0, "Più rigida: davanti l'auto si abbassa meno in velocità, senza cambiare il rollio.", "Meno presa sullo sconnesso, e l'auto può saltellare."),
        r("fspr", 1.0, "Molle più rigide davanti: l'auto si abbassa meno.", "Meno presa davanti nelle curve lente."),
    ]),
    ("bottom_rear", &[
        r("third", 1.0, "Più rigida: dietro l'auto si abbassa meno in velocità, senza cambiare il rollio.", "Meno presa sullo sconnesso, e l'auto può saltellare."),
        r("rspr", 1.0, "Molle più rigide dietro: l'auto si abbassa meno.", "Meno trazione in uscita dalle curve lente."),
    ]),
    ("kerb", &[
        r("fcomp", -1.0, "Più morbidi davanti sui colpi: cordoli e buche si sentono meno.", "In velocità l'auto è meno ferma e può toccare."),
        r("rcomp", -1.0, "Più morbidi dietro sui colpi: la ruota segue meglio cordoli e buche.", "In velocità l'auto è meno ferma e può toccare."),
    ]),
];

const S_RARB_SOFT: Rule = r("rarb", -1.0, "Barra più morbida dietro: le posteriori tengono di più.", "L'auto risponde più piano nei cambi di direzione.");
const S_RSPR_SOFT: Rule = r("rspr", -1.0, "Molle più morbide dietro: più presa meccanica.", "Il posteriore si abbassa di più nel veloce e l'equilibrio cambia.");

const SFL_RULES: [(&str, &[Rule]); 10] = [
    ("under_slow", &[
        r("farb", -1.0, "Più morbida davanti: le anteriori tengono di più.", "Più rollio e sterzo un po' meno pronto."),
        r("rarb", 1.0, "Più rigida dietro: il posteriore aiuta l'auto a girare.", "Meno presa dietro, soprattutto in uscita."),
        r("fspr", -1.0, "Barre di torsione più morbide: più presa meccanica davanti.", "Davanti l'auto si muove di più nel veloce."),
        r("fcomp", -1.0, "Più morbidi davanti: il peso arriva più piano sulle anteriori e l'auto spinge meno.", "Davanti l'auto affonda di più in frenata."),
        r("freb", -1.0, "Estensione più morbida davanti: quando apri il gas le anteriori tengono più a lungo.", "Davanti l'auto si alza di più in accelerazione."),
        r("diff", -1.0, "Meno precarico: l'auto gira meglio in ingresso.", "Posteriore meno fermo in frenata, e più sottosterzo quando apri il gas."),
    ]),
    ("under_fast", &[
        r("fw", 1.0, "Più carico davanti: l'equilibrio si sposta in avanti.", "Il posteriore diventa più leggero nel veloce."),
        r("beam", -1.0, "Meno carico dietro: l'anteriore pesa di più nel veloce.", "Posteriore più leggero nei curvoni."),
        r("rw", -1.0, "Meno carico dietro, e in rettilineo guadagni.", "Posteriore più leggero nei curvoni."),
    ]),
    ("over_slow", &[S_RARB_SOFT, r("farb", 1.0, "Più rigida davanti: l'equilibrio torna verso il posteriore.", "Meno presa davanti nelle curve lente."), S_RSPR_SOFT]),
    ("over_fast", &[
        r("beam", 1.0, "Più carico dietro: il posteriore è più fermo nel veloce.", "Un po' meno velocità in rettilineo."),
        r("rw", 1.0, "Più carico dietro: il posteriore è più fermo nel veloce.", "Meno velocità in rettilineo."),
        r("fw", -1.0, "Meno carico davanti: l'equilibrio torna verso il posteriore.", "Un po' meno velocità in tutte le curve veloci."),
    ]),
    ("brake", &[
        r("bias", 1.0, "Più freno davanti: il posteriore resta più fermo in frenata.", "Le anteriori si bloccano più facilmente."),
        r("diff", 1.0, "Più precarico: il posteriore è più fermo in frenata.", "Più sottosterzo in ingresso, e il posteriore scivola di più quando apri il gas."),
    ]),
    ("lock", &[r("bias", -1.0, "Meno freno davanti: le anteriori si bloccano più tardi.", "Il posteriore è un po' meno stabile in frenata.")]),
    ("traction", &[
        S_RARB_SOFT,
        S_RSPR_SOFT,
        r("diff", -1.0, "Meno precarico: il posteriore scivola meno quando apri il gas.", "Posteriore meno fermo in frenata."),
        r("rcomp", 1.0, "Più rigidi dietro: quando apri il gas il peso arriva prima sulle posteriori.", "Un po' più di sottosterzo in uscita."),
    ]),
    ("bottom", &[
        r("push", 1.0, "Alza l'auto davanti: il fondo tocca di meno.", "Meno carico: quest'auto rende di più bassa davanti."),
        r("fspr", 1.0, "Barre di torsione più rigide: davanti l'auto si abbassa meno in velocità.", "Più sottosterzo nelle curve lente."),
    ]),
    ("bottom_rear", &[
        r("rpush", 1.0, "Alza l'auto dietro: il fondo tocca di meno.", "Cambia l'equilibrio nel veloce: ricontrollalo."),
        r("rspr", 1.0, "Molle più rigide: dietro l'auto si abbassa meno in velocità.", "Meno presa in uscita dalle curve lente."),
    ]),
    ("kerb", &[
        r("fspr", -1.0, "Barre di torsione più morbide: davanti l'auto assorbe meglio cordoli e buche.", "Davanti l'auto si muove di più nel veloce."),
        r("rspr", -1.0, "Molle più morbide: dietro l'auto assorbe meglio cordoli e buche.", "Il posteriore si abbassa di più nel veloce."),
    ]),
];

const G_RARB_SOFT: Rule = r("rarb", -1.0, "Più morbida dietro: le posteriori tengono di più.", "L'auto risponde più piano nei cambi di direzione.");
const G_RSPR_SOFT: Rule = r("rspr", -1.0, "Molle più morbide dietro: più presa meccanica.", "In velocità il posteriore si abbassa di più e l'equilibrio cambia.");

const FERRARI_RULES: [(&str, &[Rule]); 10] = [
    ("under_slow", &[
        r("farb", -1.0, "Più morbida davanti: le anteriori tengono di più.", "Più rollio e sterzo un po' meno pronto."),
        r("rarb", 1.0, "Più rigida dietro: il posteriore aiuta l'auto a girare.", "Meno presa dietro, soprattutto in uscita."),
        r("diff", -1.0, "Meno precarico: senza gas l'auto gira meglio.", "Posteriore meno fermo quando lasci il gas."),
        r("flc", -1.0, "Più morbidi davanti: in frenata e in ingresso l'auto spinge meno.", "Davanti l'auto affonda di più in frenata."),
        r("freb", -1.0, "Estensione più morbida davanti: quando apri il gas le anteriori tengono più a lungo.", "Davanti l'auto si alza di più in accelerazione."),
        r("fspr", -1.0, "Molle più morbide davanti: più presa meccanica.", "In velocità l'auto si abbassa di più davanti."),
    ]),
    ("under_fast", &[
        r("rw", -1.0, "Meno ala dietro: l'anteriore pesa di più nel veloce, e in rettilineo guadagni.", "Posteriore più leggero nei curvoni."),
        r("frh", -1.0, "Davanti più bassa: più carico, e l'equilibrio si sposta in avanti.", "Il fondo può toccare. Sotto 50 mm iRacing non la accetta."),
        r("rrh", 1.0, "Dietro più alta: nel veloce l'equilibrio si sposta in avanti.", "Posteriore più leggero nel veloce e in frenata."),
    ]),
    ("over_slow", &[G_RARB_SOFT, r("farb", 1.0, "Più rigida davanti: l'equilibrio torna verso il posteriore.", "Meno presa davanti nelle curve lente."), G_RSPR_SOFT]),
    ("over_fast", &[
        r("rw", 1.0, "Più ala dietro: il posteriore è più fermo nel veloce.", "Meno velocità in rettilineo."),
        r("rrh", -1.0, "Dietro più bassa: nel veloce l'equilibrio torna verso il posteriore.", "Un po' meno carico in tutto."),
        r("frh", 1.0, "Davanti più alta: l'equilibrio torna verso il posteriore.", "Un po' meno carico in tutto."),
    ]),
    ("brake", &[
        r("bias", 1.0, "Più freno davanti: il posteriore resta più fermo in frenata.", "Le anteriori si bloccano più facilmente."),
        r("diff", 1.0, "Più precarico: il posteriore è più fermo quando lasci il gas.", "Più sottosterzo senza gas, e il posteriore scivola di più quando apri."),
        r("rreb", 1.0, "Il posteriore si alza più piano quando freni: frenata più stabile.", "Se è troppa arriva il sottosterzo."),
    ]),
    ("lock", &[
        r("bias", -1.0, "Meno freno davanti: le anteriori si bloccano più tardi.", "Il posteriore è un po' meno stabile in frenata."),
        r("abs", 1.0, "L'ABS aiuta di più: le ruote si bloccano meno.", "Se interviene troppo la frenata si allunga."),
    ]),
    ("traction", &[
        r("tc", 1.0, "Il controllo di trazione interviene prima: le posteriori pattinano meno.", "Se interviene troppo perdi spinta in uscita."),
        G_RARB_SOFT,
        G_RSPR_SOFT,
        r("diff", -1.0, "Meno precarico: il posteriore scivola meno quando apri il gas.", "Posteriore meno fermo quando lasci il gas."),
    ]),
    ("bottom", &[
        r("frh", 1.0, "Davanti più alta: il fondo tocca di meno.", "Meno carico, soprattutto davanti."),
        r("fspr", 1.0, "Molle più rigide davanti: in velocità l'auto si abbassa meno.", "Meno presa davanti nelle curve lente."),
    ]),
    ("bottom_rear", &[
        r("rrh", 1.0, "Dietro più alta: il fondo tocca di meno.", "Posteriore più leggero nel veloce."),
        r("rspr", 1.0, "Molle più rigide dietro: in velocità l'auto si abbassa meno.", "Meno presa in uscita dalle curve lente."),
    ]),
    ("kerb", &[
        r("fcomp", -1.0, "Più morbidi davanti sui colpi: cordoli e buche si sentono meno.", "In velocità l'altezza è meno costante."),
        r("rcomp", -1.0, "Più morbidi dietro sui colpi: la ruota segue meglio cordoli e buche.", "In velocità l'altezza è meno costante."),
    ]),
];

const PORSCHE_RULES: [(&str, &[Rule]); 10] = [
    ("under_slow", &[
        r("farb", -1.0, "Più morbida davanti: le anteriori tengono di più.", "Più rollio e sterzo un po' meno pronto."),
        r("rarb", 1.0, "Più rigida dietro: il posteriore aiuta l'auto a girare.", "Meno presa dietro, soprattutto in uscita."),
        r("diff", -1.0, "Meno precarico: senza gas l'auto gira meglio.", "Posteriore meno fermo quando lasci il gas."),
        r("flc", 1.0, "Un numero più alto è più morbido: in frenata e in ingresso l'auto spinge meno.", "Davanti l'auto affonda di più in frenata."),
        r("freb", 1.0, "Un numero più alto è più morbido: quando apri il gas le anteriori tengono più a lungo.", "Davanti l'auto si alza di più in accelerazione."),
        r("fspr", -1.0, "Molle più morbide davanti: più presa meccanica.", "In velocità l'auto si abbassa di più davanti."),
    ]),
    ("under_fast", &[
        r("rw", -1.0, "Meno ala dietro: l'anteriore pesa di più nel veloce, e in rettilineo guadagni.", "Posteriore più leggero nei curvoni."),
        r("frh", -1.0, "Davanti più bassa: più carico, e l'equilibrio si sposta in avanti.", "Il fondo può toccare. Sotto 50 mm iRacing non la accetta."),
        r("rrh", 1.0, "Dietro più alta: nel veloce l'equilibrio si sposta in avanti.", "Posteriore più leggero nel veloce, e un po' meno velocità in rettilineo."),
    ]),
    ("over_slow", &[G_RARB_SOFT, r("farb", 1.0, "Più rigida davanti: l'equilibrio torna verso il posteriore.", "Meno presa davanti nelle curve lente."), G_RSPR_SOFT]),
    ("over_fast", &[
        r("rw", 1.0, "Più ala dietro: il posteriore è più fermo nel veloce.", "Meno velocità in rettilineo."),
        r("rrh", -1.0, "Dietro più bassa: nel veloce l'equilibrio torna verso il posteriore.", "Un po' meno carico in tutto."),
        r("frh", 1.0, "Davanti più alta: l'equilibrio torna verso il posteriore.", "Un po' meno carico in tutto."),
    ]),
    ("brake", &[
        r("bias", 1.0, "Più freno davanti: il posteriore resta più fermo in frenata.", "Le anteriori si bloccano più facilmente."),
        r("diff", 1.0, "Più precarico: il posteriore è più fermo quando lasci il gas.", "Più sottosterzo senza gas, e il posteriore può partire di colpo se apri forte."),
        r("rreb", -1.0, "Un numero più basso è più rigido: il posteriore si alza più piano quando freni.", "Un po' più di sottosterzo in ingresso."),
    ]),
    ("lock", &[r("bias", -1.0, "Meno freno davanti: le anteriori si bloccano più tardi.", "Il posteriore è un po' meno stabile in frenata.")]),
    ("traction", &[
        r("tc", 1.0, "Il controllo di trazione interviene di più: le posteriori pattinano meno.", "Se interviene troppo perdi spinta in uscita."),
        G_RARB_SOFT,
        r("rlc", -1.0, "Un numero più basso è più rigido: quando apri il gas il peso arriva prima sulle posteriori.", "Dietro l'auto copia meno le ondulazioni."),
        G_RSPR_SOFT,
    ]),
    ("bottom", &[
        r("frh", 1.0, "Davanti più alta: il fondo tocca di meno.", "Meno carico, soprattutto davanti."),
        r("fspr", 1.0, "Molle più rigide davanti: in velocità l'auto si abbassa meno.", "Meno presa davanti nelle curve lente."),
    ]),
    ("bottom_rear", &[
        r("rrh", 1.0, "Dietro più alta: il fondo tocca di meno.", "Posteriore più leggero nel veloce."),
        r("rspr", 1.0, "Molle più rigide dietro: in velocità l'auto si abbassa meno.", "Meno presa in uscita dalle curve lente."),
    ]),
    ("kerb", &[
        r("fcomp", 1.0, "Un numero più alto è più morbido: davanti cordoli e buche si sentono meno.", "In velocità l'altezza è meno costante e il fondo può toccare."),
        r("rcomp", 1.0, "Un numero più alto è più morbido: dietro la ruota segue meglio cordoli e buche.", "In velocità l'altezza è meno costante e il fondo può toccare."),
    ]),
];

const T_RSPR_SOFT: Rule = r("rspr", -1.0, "Molle più morbide dietro: più presa meccanica.", "In velocità il posteriore si abbassa di più e l'equilibrio cambia.");
const T_FSPR_SOFT: Rule = r("fspr", -1.0, "Molle più morbide davanti: più presa meccanica.", "In velocità l'auto si abbassa di più davanti.");

const TEMERARIO_RULES: [(&str, &[Rule]); 10] = [
    ("under_slow", &[
        T_FSPR_SOFT,
        r("diff", -1.0, "Meno precarico: senza gas l'auto gira meglio.", "Posteriore meno fermo quando lasci il gas."),
        r("rspr", 1.0, "Molle più rigide dietro: il posteriore aiuta l'auto a girare.", "Meno presa dietro, soprattutto in uscita."),
    ]),
    ("under_fast", &[
        r("rw", -1.0, "Meno ala dietro: l'anteriore pesa di più nel veloce, e in rettilineo guadagni.", "Posteriore più leggero nei curvoni."),
        r("frh", -1.0, "Davanti più bassa: più carico, e l'equilibrio si sposta in avanti.", "Il fondo può toccare. Sotto 50 mm iRacing non la accetta."),
        r("rrh", 1.0, "Dietro più alta: nel veloce l'equilibrio si sposta in avanti.", "Posteriore più leggero nel veloce, e un po' meno velocità in rettilineo."),
    ]),
    ("over_slow", &[T_RSPR_SOFT, r("fspr", 1.0, "Molle più rigide davanti: l'equilibrio torna verso il posteriore.", "Meno presa davanti nelle curve lente.")]),
    ("over_fast", &[
        r("rw", 1.0, "Più ala dietro: il posteriore è più fermo nel veloce.", "Meno velocità in rettilineo."),
        r("rrh", -1.0, "Dietro più bassa: nel veloce l'equilibrio torna verso il posteriore.", "Un po' meno carico in tutto."),
        r("frh", 1.0, "Davanti più alta: l'equilibrio torna verso il posteriore.", "Un po' meno carico in tutto."),
    ]),
    ("brake", &[
        r("bias", 1.0, "Più freno davanti: il posteriore resta più fermo in frenata.", "Le anteriori si bloccano più facilmente."),
        r("diff", 1.0, "Più precarico: il posteriore è più fermo quando lasci il gas.", "Più sottosterzo senza gas, e il posteriore può partire di colpo se apri forte."),
    ]),
    ("lock", &[
        r("bias", -1.0, "Meno freno davanti: le anteriori si bloccano più tardi.", "Il posteriore è un po' meno stabile in frenata."),
        r("abs", 1.0, "L'ABS aiuta di più: le ruote si bloccano meno.", "Se interviene troppo la frenata si allunga."),
    ]),
    ("traction", &[r("tc", 1.0, "Il controllo di trazione interviene di più: le posteriori pattinano meno.", "Se interviene troppo perdi spinta in uscita."), T_RSPR_SOFT]),
    ("bottom", &[
        r("frh", 1.0, "Davanti più alta: il fondo tocca di meno.", "Meno carico, soprattutto davanti."),
        r("fspr", 1.0, "Molle più rigide davanti: in velocità l'auto si abbassa meno.", "Meno presa davanti nelle curve lente."),
    ]),
    ("bottom_rear", &[
        r("rrh", 1.0, "Dietro più alta: il fondo tocca di meno.", "Posteriore più leggero nel veloce."),
        r("rspr", 1.0, "Molle più rigide dietro: in velocità l'auto si abbassa meno.", "Meno presa in uscita dalle curve lente."),
    ]),
    ("kerb", &[T_FSPR_SOFT, T_RSPR_SOFT]),
];

type Rules = &'static [(&'static str, &'static [Rule])];
/// Regolazioni e regole di un'auto: vuote se per quell'auto non ci sono ancora
/// Le strade della Ferrari, tranne il controllo di trazione: qui un numero più basso aiuta di più
const MERCEDES_RULES: [(&str, &[Rule]); 10] = [
    FERRARI_RULES[0],
    FERRARI_RULES[1],
    FERRARI_RULES[2],
    FERRARI_RULES[3],
    FERRARI_RULES[4],
    ("lock", &[r("bias", -1.0, "Meno freno davanti: le anteriori si bloccano più tardi.", "Il posteriore è un po' meno stabile in frenata.")]),
    ("traction", &[
        r("tc", -1.0, "Un numero più basso interviene di più: le posteriori pattinano meno.", "Se interviene troppo perdi spinta in uscita."),
        G_RARB_SOFT,
        G_RSPR_SOFT,
        r("diff", -1.0, "Meno precarico: il posteriore scivola meno quando apri il gas.", "Posteriore meno fermo quando lasci il gas."),
    ]),
    FERRARI_RULES[7],
    FERRARI_RULES[8],
    FERRARI_RULES[9],
];
/// Le strade della Porsche (ammortizzatori con il numero basso rigido), con l'ABS e senza la barra anteriore
const MCLAREN_RULES: [(&str, &[Rule]); 10] = [
    ("under_slow", &[
        r("rarb", 1.0, "Più rigida dietro: il posteriore aiuta l'auto a girare.", "Meno presa dietro, soprattutto in uscita."),
        r("diff", -1.0, "Meno precarico: senza gas l'auto gira meglio.", "Posteriore meno fermo quando lasci il gas."),
        r("flc", 1.0, "Un numero più alto è più morbido: in frenata e in ingresso l'auto spinge meno.", "Davanti l'auto affonda di più in frenata."),
        r("freb", 1.0, "Un numero più alto è più morbido: quando apri il gas le anteriori tengono più a lungo.", "Davanti l'auto si alza di più in accelerazione."),
        r("fspr", -1.0, "Molle più morbide davanti: più presa meccanica.", "In velocità l'auto si abbassa di più davanti."),
    ]),
    PORSCHE_RULES[1],
    ("over_slow", &[G_RARB_SOFT, G_RSPR_SOFT]),
    PORSCHE_RULES[3],
    PORSCHE_RULES[4],
    FERRARI_RULES[5],
    PORSCHE_RULES[6],
    PORSCHE_RULES[7],
    PORSCHE_RULES[8],
    PORSCHE_RULES[9],
];

const GTP_WING: &str = "Più di uno scatto no: meglio ripartire da un altro setup iRacing, con più o meno carico.";
const L_WING_LESS: Rule = r("rw", -1.0, "Meno ala dietro: l'anteriore pesa di più nel veloce, e in rettilineo guadagni.", "Posteriore più leggero nei curvoni.");
const L_WING_MORE: Rule = r("rw", 1.0, "Più ala dietro: il posteriore è più fermo nel veloce.", "Meno velocità in rettilineo.");
const L_DIFF_LESS: Rule = r("diff", -1.0, "Meno precarico: senza gas e a centro curva l'auto gira meglio.", "Posteriore meno fermo in ingresso.");
const L_FARB_SOFT: Rule = r("farb", -1.0, "Più morbida davanti: le anteriori tengono di più.", "Più rollio e sterzo un po' meno pronto.");
const L_FARB_STIFF: Rule = r("farb", 1.0, "Più rigida davanti: l'equilibrio torna verso il posteriore.", "Meno presa davanti nelle curve lente.");
const L_RARB_STIFF: Rule = r("rarb", 1.0, "Più rigida dietro: il posteriore aiuta l'auto a girare.", "Meno presa dietro, soprattutto in uscita.");
const L_PUSH_UP: Rule = r("rpush", 1.0, "Dietro più alta: nel veloce l'equilibrio si sposta in avanti, quasi senza toccare carico e resistenza.", "Posteriore più leggero nel veloce.");
const L_PUSH_DOWN: Rule = r("rpush", -1.0, "Dietro più bassa: nel veloce l'equilibrio torna verso il posteriore, quasi senza toccare carico e resistenza.", "Il fondo dietro può toccare.");
const L_BRAKE: &[Rule] = &[
    r("bias", 1.0, "Più freno davanti: il posteriore resta più fermo in frenata.", "Le anteriori si bloccano più facilmente."),
    r("diff", 1.0, "Più precarico: il posteriore è più fermo quando lasci il gas.", "Più sottosterzo in ingresso e a centro curva."),
    r("rreb", 1.0, "Il posteriore si alza più piano quando freni: frenata più stabile.", "Se è troppa la ruota può staccarsi sulle buche."),
];
const L_LOCK: &[Rule] = &[r("bias", -1.0, "Meno freno davanti: le anteriori si bloccano più tardi.", "Il posteriore è un po' meno stabile in frenata.")];
const L_SLIP: Rule = r("tcs", 1.0, "Interviene con meno pattinamento: le posteriori slittano meno.", "Se interviene troppo perdi spinta in uscita.");
const L_GAIN: Rule = r("tcg", 1.0, "Quando interviene toglie più potenza: il pattinamento finisce prima.", "Se è troppo l'uscita è più lenta.");
const L_TRACTION: &[Rule] = &[L_SLIP, L_GAIN, L_RARB_SOFT, r("rarbsize", -1.0, "Barra più morbida dietro: più presa al posteriore.", "Più rollio e sterzo meno pronto."), L_RSPR_SOFT];
const L_OVER_SLOW: &[Rule] = &[L_RARB_SOFT, L_FARB_STIFF, r("rarbsize", -1.0, "Barra più morbida dietro: più presa al posteriore.", "Più rollio e sterzo meno pronto."), L_RSPR_SOFT];
const L_REAR_LOW: &[Rule] = &[
    r("third", 1.0, "Più rigida: dietro l'auto si abbassa meno in velocità, senza cambiare il rollio.", "Meno presa sullo sconnesso."),
    r("rpush", 1.0, "Dietro più alta: il fondo tocca di meno.", "Aggiunge sovrasterzo nel veloce."),
];
const L_FCOMP: Rule = r("fcomp", -1.0, "Più morbidi davanti sui colpi: cordoli e buche si sentono meno.", "In velocità l'altezza è meno costante.");
const L_RCOMP: Rule = r("rcomp", -1.0, "Più morbidi dietro sui colpi: la ruota segue meglio cordoli e buche.", "In velocità l'altezza è meno costante.");
const L_RSLOPE: Rule = r("rslope", -1.0, "Meno pendenza dietro: i colpi forti, come i cordoli, si assorbono meglio.", "In velocità l'altezza è meno costante.");

const P963_RULES: [(&str, &[Rule]); 10] = [
    ("under_slow", &[L_FARB_SOFT, L_RARB_STIFF, L_DIFF_LESS, r("roll", -1.0, "Molla di rollio più morbida: più presa davanti nelle curve lente.", "Più rollio nel veloce.")]),
    ("under_fast", &[L_WING_LESS, L_PUSH_UP]),
    ("over_slow", L_OVER_SLOW),
    ("over_fast", &[L_WING_MORE, L_PUSH_DOWN]),
    ("brake", L_BRAKE),
    ("lock", L_LOCK),
    ("traction", L_TRACTION),
    ("bottom", &[r("heave", 1.0, "Più rigida: davanti l'auto si abbassa meno in velocità, senza cambiare il rollio.", "Sullo sconnesso l'auto può saltellare.")]),
    ("bottom_rear", L_REAR_LOW),
    ("kerb", &[L_FCOMP, L_RCOMP, L_RSLOPE]),
];
const HYBRID_RULES: [(&str, &[Rule]); 10] = [
    ("under_slow", &[
        L_FARB_SOFT,
        L_RARB_STIFF,
        r("farbsize", -1.0, "Barra più morbida davanti: più presa alle anteriori.", "Più rollio e sterzo un po' meno pronto."),
        L_DIFF_LESS,
        r("fspr", -1.0, "Barre di torsione più morbide davanti: più presa meccanica.", "In velocità l'auto si abbassa di più davanti."),
    ]),
    ("under_fast", &[L_WING_LESS, L_PUSH_UP]),
    ("over_slow", L_OVER_SLOW),
    ("over_fast", &[L_WING_MORE, L_PUSH_DOWN]),
    ("brake", L_BRAKE),
    ("lock", L_LOCK),
    ("traction", L_TRACTION),
    ("bottom", &[r("heave", 1.0, "Più rigida: davanti l'auto si abbassa meno in velocità, senza cambiare il rollio.", "Su quest'auto va tenuta più morbida che si può: solo se tocca davvero.")]),
    ("bottom_rear", L_REAR_LOW),
    ("kerb", &[L_FCOMP, L_RCOMP, r("fslope", -1.0, "Meno pendenza davanti: i colpi forti, come i cordoli, si assorbono meglio.", "In velocità l'altezza è meno costante."), L_RSLOPE]),
];
const F499_RULES: [(&str, &[Rule]); 10] = [
    ("under_slow", &[L_DIFF_LESS, r("fspr", -1.0, "Barre di torsione più morbide davanti: più presa meccanica.", "In velocità l'auto si abbassa di più davanti.")]),
    ("under_fast", &[L_WING_LESS]),
    ("over_slow", &[r("rspr", -1.0, "Barre di torsione più morbide dietro: più presa meccanica.", "In velocità il posteriore si abbassa di più e l'equilibrio cambia.")]),
    ("over_fast", &[L_WING_MORE]),
    ("brake", &[L_BRAKE[0], L_BRAKE[1]]),
    ("lock", L_LOCK),
    ("traction", &[L_SLIP, L_GAIN, r("rspr", -1.0, "Barre di torsione più morbide dietro: più presa quando apri il gas.", "In velocità il posteriore si abbassa di più e l'equilibrio cambia.")]),
    ("bottom", &[
        r("heave", 1.0, "Più rigida: davanti l'auto si abbassa meno in velocità.", "Sullo sconnesso l'auto può saltellare."),
        r("push", 1.0, "Davanti più alta: il fondo tocca di meno.", "Meno carico davanti."),
        r("fspr", 1.0, "Barre di torsione più rigide davanti: in velocità l'auto si abbassa meno.", "Meno presa davanti nelle curve lente."),
    ]),
    ("bottom_rear", &[
        r("third", 1.0, "Più rigida: dietro l'auto si abbassa meno in velocità.", "Meno presa sullo sconnesso."),
        r("rspr", 1.0, "Barre di torsione più rigide dietro: in velocità l'auto si abbassa meno.", "Meno presa in uscita dalle curve lente."),
    ]),
    ("kerb", &[
        r("heave", -1.0, "Più morbida davanti: buche e cordoli si assorbono meglio.", "In velocità davanti può toccare."),
        r("third", -1.0, "Più morbida dietro: buche e cordoli si assorbono meglio.", "In velocità dietro può toccare."),
    ]),
];
/// Barra staccata: le lame non fanno niente
fn detached(id: &str, v: &Values) -> bool {
    let end = match id {
        "farb" => "Front",
        "rarb" => "Rear",
        _ => return false,
    };
    ["ArbSize", "ArbSetting"].iter().filter_map(|k| v.get(&format!("Chassis > {end} > {k}"))).any(|x| meaning(x) == "disconnected")
}

fn book(car: i64) -> (&'static [Adj], Rules) {
    match car {
        F4 => (&ADJ, &RULES),
        LIGIER => (&LIGIER_ADJ, &LIGIER_RULES),
        SFL => (&SFL_ADJ, &SFL_RULES),
        FERRARI => (&FERRARI_ADJ, &FERRARI_RULES),
        PORSCHE => (&PORSCHE_ADJ, &PORSCHE_RULES),
        TEMERARIO => (&TEMERARIO_ADJ, &TEMERARIO_RULES),
        // le stesse strade della Temerario: niente barre né ammortizzatori
        BMW => (&BMW_ADJ, &TEMERARIO_RULES),
        MERCEDES => (&MERCEDES_ADJ, &MERCEDES_RULES),
        // numero più alto = più rigido, come sulla Ferrari
        MUSTANG => (&MUSTANG_ADJ, &FERRARI_RULES),
        ACURA => (&ACURA_ADJ, &FERRARI_RULES),
        MCLAREN => (&MCLAREN_ADJ, &MCLAREN_RULES),
        P963 => (&P963_ADJ, &P963_RULES),
        HYBRID => (&HYBRID_ADJ, &HYBRID_RULES),
        F499 => (&F499_ADJ, &F499_RULES),
        _ => (&[], &[]),
    }
}
/// Per quest'auto il consiglio c'è?
pub fn knows(car: i64) -> bool {
    !book(car).0.is_empty()
}

/// Per le prove: le regolazioni del consiglio lette in questo setup
#[cfg(test)]
pub fn readable(car: i64, v: &Values) -> Vec<(&'static str, f64)> {
    book(car).0.iter().filter_map(|a| Some((a.id, a.read(v, None)?))).collect()
}

fn adj(car: i64, id: &str) -> Option<&'static Adj> {
    book(car).0.iter().find(|a| a.id == id)
}

/// Primo numero di un valore iRacing: «-17.0 mm» → -17
pub fn num(s: &str) -> Option<f64> {
    let t: String = s.trim().trim_start_matches('+').chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-')).collect();
    t.parse().ok()
}

/// iRacing in italiano scrive «Media», «DF alto», «Extra corto» invece di «Medium», «High DF», «Extra Short»: si confronta il
/// significato di ogni parola, in qualunque ordine. Visti davvero: morbida, media/medio, alto, corto, lunga, nessuno; gli altri sono previsti
fn meaning(x: &str) -> String {
    const STEMS: [(&str, &[&str]); 17] = [
        ("soft", &["morbid"]),
        ("medium", &["medi"]),
        ("hard", &["stiff", "rigid", "dur"]),
        ("high", &["alt"]),
        ("low", &["bass"]),
        ("short", &["cort"]),
        ("long", &["lung", "tall"]),
        ("none", &["nessun"]),
        ("small", &["piccol"]),
        ("large", &["grand"]),
        ("friction", &["attrit"]),
        ("disconnected", &["scolleg", "disconn"]),
        ("less", &["meno", "minor"]),
        ("more", &["più", "maggior"]),
        ("locking", &["blocc"]),
        ("off", &["spent", "disattiv"]),
        ("on", &["acces", "attiv"]),
    ];
    let mut v: Vec<String> = x.to_lowercase().split_whitespace().map(|w| STEMS.iter().find(|(_, s)| s.iter().any(|s| w.starts_with(s))).map_or(w, |(k, _)| k).to_string()).collect();
    v.sort();
    v.concat()
}
/// Il posto di una parola del garage nell'elenco, in inglese o in italiano
pub fn word_at(words: &[&str], x: &str) -> Option<usize> {
    let x = meaning(x);
    words.iter().position(|w| meaning(w) == x)
}
/// «Position 2», «Posizione 2»
pub fn position(x: &str) -> Option<f64> {
    num(x.trim().rsplit(' ').next()?)
}
/// «2-3», le due lame in un numero solo
pub fn pair(x: &str) -> Option<f64> {
    let (a, b) = x.trim().split_once('-')?;
    let (a, b) = (a.trim().parse::<u8>().ok()?, b.trim().parse::<u8>().ok()?);
    Some((a as f64 + b as f64) * 100.0 + a as f64)
}

/// Le due lame dal numero di `Kind::Pair`
pub fn blades(x: f64) -> (i64, i64) {
    let x = x.round() as i64;
    (x % 100, x / 100 - x % 100)
}

impl Adj {
    /// valore di adesso; a destra e a sinistra diversi (o voce mancante) = non si consiglia
    fn read(&self, v: &Values, bias: Option<f32>) -> Option<f64> {
        if self.id == "bias" {
            // la ripartizione si cambia anche in macchina: vale quella che usa l'auto
            if let Some(b) = bias.filter(|b| (30.0..80.0).contains(b)) {
                // GTP: scatti di un quarto di punto (53,75%)
                let k = if self.dec == 2 { 20.0 } else { 10.0 };
                return Some((b as f64 * k).round() / k);
            }
        }
        let mut it = self.keys.iter().map(|k| {
            let x = v.get(*k)?;
            match self.kind {
                Kind::Words(w) => word_at(w, x).map(|i| i as f64),
                Kind::Position => position(x),
                Kind::Pair => pair(x),
                _ => num(x),
            }
        });
        let first = it.next()??;
        it.all(|x| x == Some(first)).then_some(first)
    }

    fn target(&self, from: f64, dir: f64) -> Option<f64> {
        let to = if let Kind::List(l) = self.kind {
            let gap = self.step * 0.4;
            if dir > 0.0 { l.iter().copied().find(|x| *x > from + gap)? } else { l.iter().rev().copied().find(|x| *x < from - gap)? }
        } else if let Kind::Pair = self.kind {
            // una lama alla volta: si tocca quella che tiene le due più vicine
            let (a, b) = blades(from);
            let (a, b) = if dir > 0.0 { if a < b { (a + 1, b) } else { (a, b + 1) } } else if a > 0 && a >= b { (a - 1, b) } else { (a, b - 1) };
            if !(1..=5).contains(&a) || !(1..=5).contains(&b) {
                return None;
            }
            ((a + b) * 100 + a) as f64
        } else if !matches!(self.kind, Kind::Step) {
            from + dir * self.step
        } else if self.id.ends_with("spr") {
            // lo scatto dopo tra quelli che esistono
            if dir > 0.0 { SPRINGS.iter().copied().find(|x| *x > from + 5.0)? } else { SPRINGS.iter().rev().copied().find(|x| *x < from - 5.0)? }
        } else if self.id == "rw" && dir < 0.0 && self.min >= 0.0 {
            // vicino allo zero basta quello che resta
            if from < 1.0 { return None } else { (from - self.step).max(0.0) }
        } else if self.id == "frh" && dir < 0.0 {
            // vicino al minimo basta quello che resta
            if from < self.min + 0.5 { return None } else { (from - self.step).max(self.min) }
        } else {
            from + dir * self.step
        };
        (to >= self.min - 1e-6 && to <= self.max + 1e-6).then_some(to)
    }

    fn show(&self, x: f64, unit: bool) -> String {
        match self.kind {
            Kind::Position => return format!("Position {x:.0}"),
            Kind::Pair => return format!("{}-{}", blades(x).0, blades(x).1),
            _ => {}
        }
        if let Kind::Words(w) = self.kind {
            return w.get(x as usize).unwrap_or(&"").to_string();
        }
        format!("{x:.*}{}", self.dec, if unit { self.unit } else { "" }).replace('.', ",")
    }

    /// valore da mettere: se il passo non si conosce e non è ancora montato, a parole
    fn goal(&self, from: f64, to: f64, set: bool) -> String {
        match self.kind {
            Kind::Next if !set => format!("il valore subito {}", if to > from { "sopra" } else { "sotto" }),
            _ => self.show(to, true),
        }
    }
    fn say_goal(&self, from: f64, to: f64, set: bool) -> String {
        match self.kind {
            Kind::Next if !set => format!("al valore subito {}", if to > from { "sopra" } else { "sotto" }),
            _ => format!("a {}", self.say(to)),
        }
    }

    /// parole per la voce: «106 newton»… bastano i numeri
    fn say(&self, x: f64) -> String {
        match self.kind {
            Kind::Position => return format!("posizione {x:.0}"),
            Kind::Pair => return format!("{} e {}", blades(x).0, blades(x).1),
            _ => {}
        }
        if let Kind::Words(_) = self.kind {
            return match self.show(x, false).as_str() {
                "LDF" => "basso carico".into(),
                "MDF" => "medio carico".into(),
                "HDF" => "alto carico".into(),
                w => w.to_lowercase(),
            };
        }
        format!("{x:.*}", self.dec).replace(',', ".").trim_end_matches(".0").replace('.', ",").replace('-', "meno ")
    }
}

/// Una strada da proporre
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Opt {
    pub id: &'static str,
    pub name: &'static str,
    pub path: &'static str,
    /// da → a, già scritti
    pub from: String,
    pub to: String,
    pub why: &'static str,
    pub lose: String,
    #[serde(skip)]
    pub say: String,
    #[serde(skip)]
    pub nums: (f64, f64),
    /// S6: cosa ne sa il team (None = il sito non ha ancora risposto)
    pub team: Option<crate::condivisi::Line>,
}

/// La prova in corso
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Trial {
    pub car: i64,
    pub track: i64,
    /// commento da cui nasce (vuoto = dalla telemetria)
    pub note: String,
    pub problem: String,
    pub title: String,
    /// dove guardare se migliora
    pub watch: String,
    pub adj: String,
    pub from: f64,
    pub to: f64,
    /// setup di partenza: serve a vedere se è cambiato anche altro
    base: Values,
    /// letto da iRacing il valore nuovo
    pub set: bool,
    pub laps: u32,
    /// non è andata meglio: si aspetta che rimetta il valore di prima
    pub back: bool,
    pub others: bool,
    /// S4: quando è cominciata, commento e punto del giro (per confrontare i giri prima e dopo)
    pub at: u64,
    pub said: crate::assetto::Said,
    pub pct: Option<f64>,
    /// parere del pilota: "yes" | "eq" | "no", vuoto = non ancora detto
    pub feel: String,
}

/// Una prova finita
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Try {
    pub at: u64,
    pub car: i64,
    pub track: i64,
    pub note: String,
    pub problem: String,
    pub adj: String,
    pub from: f64,
    pub to: f64,
    /// "yes" | "eq" | "no" | "lim"
    pub result: String,
    /// S4: cosa diceva il confronto (vuoto = non c'era) e il parere del pilota
    pub verdict: String,
    pub feel: String,
    /// S6: già sul sito, o da non mandare
    pub sent: bool,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Book {
    pub trial: Option<Trial>,
    pub tries: Vec<Try>,
}

/// A chi e a cosa serve il consiglio
#[derive(Clone, Copy)]
pub struct Now<'a> {
    pub car: i64,
    pub track: i64,
    pub values: &'a Values,
    pub bias: Option<f32>,
    pub fixed: bool,
    pub at: u64,
}

/// Voci che cambiano da sole insieme alla modifica
fn derived(key: &str, id: &str) -> bool {
    const ALWAYS: [&str; 21] = ["CornerWeight", "RideHeight", "AeroCalculator", "FuelLevel", "CrossWeight", "NoseWeight", "Defl", "HeadlightLedColor", "FuelLowWarning", "DisplayPage", "AeroBalanceCalc", "NightLedStrip", "EnduranceLights", "SplitterHeight", "DrlColor", "PowerSteering", "LightColor", "HeadlightColorId", "FuelTarget", "HybridConfig", "SpeedIn"];
    const HEIGHTS: [&str; 11] = ["PushrodOffset", "PRodLengthOffset", "TorsionBarPreload", "PushrodLengthAdj", "PerchOffset", "Camber", "Caster", "ToeIn", "PushrodLengthOffset", "PushrodLengthDelta", "TorsionBarTurns"];
    ALWAYS.iter().any(|x| key.contains(x)) || (matches!(id, "push" | "rpush" | "fspr" | "rspr" | "heave" | "third" | "roll" | "frh" | "rrh") && HEIGHTS.iter().any(|x| key.contains(x)))
}

impl Book {
    /// Le strade per un problema, in ordine: via quelle al limite, già provate senza risultato o che non si leggono
    pub fn options(&self, problem: &str, n: &Now) -> Vec<Opt> {
        let rules = book(n.car).1.iter().find(|(k, _)| *k == problem).map(|(_, r)| *r).unwrap_or(&[]);
        rules
            .iter()
            .filter(|r| !n.fixed || r.adj == "bias")
            .filter_map(|r| {
                let a = adj(n.car, r.adj).filter(|a| !detached(a.id, n.values))?;
                let from = a.read(n.values, n.bias)?;
                let to = a.target(from, r.dir)?;
                let tried = self.tries.iter().any(|t| {
                    let same = t.car == n.car && t.adj == r.adj && (t.to - t.from) * r.dir > 0.0 && (t.from - from).abs() < a.step * 0.4;
                    let age = n.at.saturating_sub(t.at);
                    same && match t.result.as_str() {
                        "lim" => age < 30 * DAY,
                        "eq" | "no" => t.track == n.track && t.problem == problem && age < DAY,
                        _ => false,
                    }
                });
                if tried {
                    return None;
                }
                let lose = match (n.car, r.adj) {
                    (F4, "fspr" | "rspr") => format!("{} {HEIGHT}", r.lose),
                    (LIGIER, "fspr" | "rspr" | "heave" | "third") => format!("{} {LIGIER_HEIGHT}", r.lose),
                    (SFL, "fspr" | "rspr") => format!("{} {SFL_HEIGHT}", r.lose),
                    (P963 | HYBRID, "fspr" | "rspr" | "heave" | "third") => format!("{} Dopo il cambio rimetti le altezze di prima con i puntoni (Pushrod Length Offset).", r.lose),
                    (F499, "fspr" | "rspr" | "heave" | "third") => format!("{} Dopo il cambio rimetti le altezze di prima con i puntoni (Pushrod Length Delta).", r.lose),
                    (P963, "roll") => format!("{} Poi riporta la molla quasi senza precarico (Roll Perch Offset), se no il setup non passa i controlli.", r.lose),
                    (P963 | HYBRID | F499, "rw") => format!("{} {GTP_WING}", r.lose),
                    _ => r.lose.to_string(),
                };
                Some(Opt {
                    id: a.id,
                    name: a.name,
                    path: if n.fixed { "In macchina, con i tasti del bilanciamento freni" } else { a.path },
                    from: a.show(from, matches!(a.kind, Kind::Next)),
                    to: a.goal(from, to, false),
                    why: r.why,
                    lose,
                    say: format!("{}: da {} {}", a.name, a.say(from), a.say_goal(from, to, false)),
                    nums: (from, to),
                    team: None,
                })
            })
            .collect()
    }

    fn log(&mut self, t: Try) {
        self.tries.push(t);
        let n = self.tries.len().saturating_sub(300);
        self.tries.drain(..n);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start(&mut self, o: &Opt, n: &Now, problem: &str, note: &str, title: &str, watch: &str, said: &crate::assetto::Said, pct: Option<f64>) {
        self.trial = Some(Trial {
            car: n.car,
            track: n.track,
            note: note.into(),
            problem: problem.into(),
            title: title.into(),
            watch: watch.into(),
            adj: o.id.into(),
            from: o.nums.0,
            to: o.nums.1,
            base: n.values.clone(),
            at: n.at,
            said: said.clone(),
            pct,
            ..Default::default()
        });
    }

    /// Modifica impossibile: si salta
    pub fn limit(&mut self, o: &Opt, n: &Now, problem: &str, note: &str) {
        self.log(Try { at: n.at, car: n.car, track: n.track, note: note.into(), problem: problem.into(), adj: o.id.into(), from: o.nums.0, to: o.nums.1, result: "lim".into(), ..Default::default() });
    }

    /// Prova di questa pista e di quest'auto
    pub fn running(&self, car: i64, track: i64) -> Option<&Trial> {
        self.trial.as_ref().filter(|t| t.car == car && t.track == track)
    }

    /// Overlay del garage: il valore ancora da mettere (o da rimettere)
    pub fn to_change(&self, car: i64, track: i64, values: &Values, bias: Option<f32>) -> crate::garage::Left {
        use crate::garage::Left;
        let Some(t) = self.running(car, track).filter(|t| t.back || !t.set) else { return Left::Rows(vec![]) };
        let Some(a) = adj(car, &t.adj) else { return Left::Gone };
        let Some(x) = a.read(values, bias) else { return Left::Unread };
        let value = if t.back { a.show(t.from, true) } else { a.goal(t.from, t.to, false) };
        Left::Rows(vec![serde_json::json!({ "page": a.path, "name": a.name, "value": value, "now": a.show(x, true) })])
    }

    /// Setup letto da iRacing: cambio fatto, tolto o rimesso com'era. true = qualcosa è cambiato
    pub fn read(&mut self, car: i64, track: i64, values: &Values, bias: Option<f32>) -> bool {
        let Some(t) = self.trial.as_mut().filter(|t| t.car == car && t.track == track) else { return false };
        let Some(a) = adj(car, &t.adj) else { return false };
        let Some(x) = a.read(values, bias) else { return false };
        let tol = a.step * 0.4;
        if t.back {
            if (x - t.from).abs() < tol {
                self.trial = None;
                return true;
            }
            return false;
        }
        let set = (x - t.from) * (t.to - t.from).signum() >= tol;
        let others = t.base.keys().chain(values.keys()).any(|k| !a.keys.contains(&k.as_str()) && !derived(k, a.id) && t.base.get(k) != values.get(k));
        let changed = set != t.set || others != t.others || (set && (x - t.to).abs() > 1e-6);
        if set != t.set || (set && (x - t.to).abs() > tol) {
            t.laps = 0; // i giri valgono solo con lo stesso valore
        }
        if set {
            t.to = x; // il valore che ha messo davvero
        }
        (t.set, t.others) = (set, others);
        changed
    }

    /// Un giro pulito con la modifica montata
    pub fn lap(&mut self, car: i64, track: i64) -> bool {
        match self.trial.as_mut().filter(|t| t.car == car && t.track == track && t.set && !t.back) {
            Some(t) => {
                t.laps += 1;
                true
            }
            None => false,
        }
    }

    /// Parere del pilota: "yes" | "eq" | "no"; "" = fa altri giri. false = non c'è niente da giudicare
    pub fn feel(&mut self, feel: &str, car: i64, track: i64) -> bool {
        let Some(t) = self.trial.as_mut().filter(|t| t.car == car && t.track == track && t.set && !t.back) else { return false };
        if feel.is_empty() {
            t.laps = 0;
        } else if t.laps == 0 && t.feel.is_empty() || !["yes", "eq", "no"].contains(&feel) {
            return false;
        }
        t.feel = feel.into();
        true
    }

    /// Il pilota decide: si tiene, oppure si rimette com'era. None = la modifica non è montata
    pub fn decide(&mut self, keep: bool, verdict: &str, car: i64, track: i64, at: u64) -> Option<Trial> {
        let t = self.running(car, track).filter(|t| t.set && !t.back)?.clone();
        let result = if keep { "yes" } else if t.feel == "eq" { "eq" } else { "no" };
        self.log(Try { at, car, track, note: t.note.clone(), problem: t.problem.clone(), adj: t.adj.clone(), from: t.from, to: t.to, result: result.into(), verdict: verdict.into(), feel: t.feel.clone(), sent: false });
        if keep {
            self.trial = None;
        } else if let Some(x) = self.trial.as_mut() {
            x.back = true;
        }
        Some(t)
    }

    /// Problema segnalato (o visto) a quest'ora: risolto dopo?
    pub fn solved_after(&self, problem: &str, car: i64, track: i64, at: i64) -> bool {
        self.tries.iter().any(|t| t.problem == problem && t.car == car && t.track == track && t.result == "yes" && t.at as i64 > at)
    }

    /// Prove dell'ultimo giorno su questa pista, le più recenti prima: (modifica, com'è andata)
    pub fn history(&self, car: i64, track: i64, now: u64) -> Vec<(String, &'static str)> {
        self.tries
            .iter()
            .rev()
            .filter(|t| t.car == car && t.track == track && now.saturating_sub(t.at) < DAY)
            .filter_map(|t| {
                let a = adj(t.car, &t.adj)?;
                let r = match t.result.as_str() {
                    "yes" => "Tenuta",
                    "eq" => "Uguale, tolta",
                    "no" => "Tolta",
                    _ => "Al limite, saltata",
                };
                Some((format!("{}: {} diventa {}", a.name, a.show(t.from, false), a.goal(t.from, t.to, t.result != "lim")), r))
            })
            .collect()
    }
}

impl Trial {
    /// setup di partenza della prova
    pub fn before(&self) -> &Values {
        &self.base
    }
    /// L'uscita è con il setup di prima (false) o con quello nuovo (true)? None = un altro setup
    pub fn side(&self, d: &crate::diagnosi::Diag) -> Option<bool> {
        let a = adj(self.car, &self.adj)?;
        let x = a.read(&d.values, (d.bias > 0.0).then_some(d.bias))?;
        let near = |y: f64| (x - y).abs() < a.step * 0.4;
        if near(self.to) {
            return Some(true);
        }
        let same = self.base.keys().chain(d.values.keys()).all(|k| a.keys.contains(&k.as_str()) || derived(k, a.id) || self.base.get(k) == d.values.get(k));
        (near(self.from) && same).then_some(false)
    }
    pub fn json(&self, fixed: bool) -> serde_json::Value {
        let Some(a) = adj(self.car, &self.adj) else { return serde_json::Value::Null };
        serde_json::json!({
            "title": self.title, "watch": self.watch, "name": a.name, "path": if fixed { "In macchina, con i tasti del bilanciamento freni" } else { a.path },
            "from": a.show(self.from, self.back), "to": a.goal(self.from, self.to, self.set), "set": self.set, "laps": self.laps, "need": LAPS, "back": self.back, "feel": self.feel, "others": self.others,
        })
    }
    pub fn say(&self) -> String {
        let Some(a) = adj(self.car, &self.adj) else { return String::new() };
        if self.back {
            return format!("Prima rimetti {} a {}", a.name.to_lowercase(), a.say(self.from));
        }
        format!("{}: da {} {}", a.name, a.say(self.from), a.say_goal(self.from, self.to, self.set))
    }
    /// perché e cosa si può perdere
    pub fn reason(&self) -> String {
        book(self.car)
            .1
            .iter()
            .filter(|(k, _)| *k == self.problem)
            .flat_map(|(_, r)| r.iter())
            .find(|r| r.adj == self.adj)
            .map(|r| format!("{} {}", r.why, r.lose))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Values {
        // valori di un setup vero di F4, senza dati personali
        [
            ("Chassis > Front > ArbBlade", "5"),
            ("Chassis > Rear > ArbBlade", "3"),
            ("TiresAero > Aero > FrontMainplaneAngle", "2 deg"),
            ("TiresAero > Aero > RearWingAngle", "10 deg"),
            ("Chassis > Front > BrakePressureBias", "57.2%"),
            ("Chassis > Rear > DamperCompressionStiffness", "+10 clicks"),
            ("Chassis > Front > DamperCompressionStiffness", "+7 clicks"),
            ("Chassis > Rear > DamperReboundStiffness", "+10 clicks"),
            ("Chassis > Front > PushrodOffset", "7.0 mm"),
            ("Chassis > Rear > PushrodOffset", "-17.0 mm"),
            ("Chassis > LeftRear > SpringRate", "106 N/mm"),
            ("Chassis > RightRear > SpringRate", "106 N/mm"),
            ("Chassis > LeftFront > SpringRate", "106 N/mm"),
            ("Chassis > RightFront > SpringRate", "106 N/mm"),
            ("Chassis > LeftFront > RideHeight", "20.1 mm"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .into()
    }
    fn now(v: &Values) -> Now<'_> {
        Now { car: F4, track: 1, values: v, bias: None, fixed: false, at: 1_000_000 }
    }
    fn ids(o: &[Opt]) -> Vec<&'static str> {
        o.iter().map(|x| x.id).collect()
    }

    #[test]
    fn strade_e_limiti() {
        let (b, mut v) = (Book::default(), setup());
        let o = b.options("under_slow", &now(&v));
        assert_eq!(ids(&o), ["farb", "rarb", "fspr"]);
        assert_eq!((o[0].from.as_str(), o[0].to.as_str()), ("5", "4"));
        assert_eq!((o[2].from.as_str(), o[2].to.as_str()), ("106", "88 N/mm"));
        assert!(o[2].lose.contains("altezze"));
        // estensione posteriore già a 10: resta solo la ripartizione
        let o = b.options("brake", &now(&v));
        assert_eq!((ids(&o), o[0].to.as_str()), (vec!["bias"], "57,7%"));
        assert_eq!(o[0].say, "Ripartizione dei freni: da 57,2 a 57,7");
        // ogni regola usa una regolazione che esiste e si legge
        for (k, r) in &RULES {
            assert!(!b.options(k, &now(&v)).is_empty(), "{k}");
            assert!(r.iter().all(|r| adj(F4, r.adj).is_some_and(|a| a.read(&v, None).is_some())), "{k}");
        }
        assert_eq!(b.options("bottom_rear", &now(&v))[0].to, "-16,0 mm");
        // barra al minimo, molle al minimo, ala a zero
        v.insert("Chassis > Front > ArbBlade".into(), "1".into());
        v.insert("Chassis > LeftFront > SpringRate".into(), "88 N/mm".into());
        assert_eq!(ids(&b.options("under_slow", &now(&v))), ["rarb"]); // molle diverse a destra e a sinistra: non si toccano
        v.insert("Chassis > RightFront > SpringRate".into(), "88 N/mm".into());
        assert_eq!(ids(&b.options("under_slow", &now(&v))), ["rarb"]);
        v.insert("TiresAero > Aero > RearWingAngle".into(), "0 deg".into());
        assert_eq!(ids(&b.options("under_fast", &now(&v))), ["fw"]);
        v.insert("TiresAero > Aero > RearWingAngle".into(), "1 deg".into());
        assert_eq!(b.options("under_fast", &now(&v))[1].to, "0°");
        // setup fisso: solo i freni
        let f = Now { fixed: true, bias: Some(57.24), ..now(&v) };
        assert_eq!(ids(&b.options("lock", &f)), ["bias"]);
        assert!(b.options("under_slow", &f).is_empty());
    }

    #[test]
    fn una_prova_per_volta() {
        let (mut b, base) = (Book::default(), setup());
        let n = now(&base);
        let o = b.options("under_slow", &n);
        b.start(&o[0], &n, "under_slow", "nota1", "Curva 5", "Curva 5", &Default::default(), None);
        // niente ancora cambiato: non si contano giri e non si giudica
        assert!(!b.read(F4, 1, &base, None) && !b.lap(F4, 1) && !b.feel("yes", F4, 1) && b.decide(true, "", F4, 1, 5).is_none());
        let mut v = base.clone();
        v.insert("Chassis > Front > ArbBlade".into(), "4".into());
        v.insert("Chassis > LeftFront > RideHeight".into(), "20.4 mm".into());
        assert!(b.read(F4, 1, &v, None));
        assert!(b.trial.as_ref().is_some_and(|t| t.set && !t.others)); // l'altezza cambia da sola
        assert!(!b.read(F4, 1, &v, None));
        // un'altra modifica insieme: si avvisa
        v.insert("TiresAero > Aero > RearWingAngle".into(), "8 deg".into());
        assert!(b.read(F4, 1, &v, None) && b.trial.as_ref().unwrap().others);
        // altra pista: non conta
        assert!(!b.lap(F4, 2) && b.lap(F4, 1));
        // parere, altri giri, di nuovo parere
        assert!(b.feel("yes", F4, 1) && b.feel("", F4, 1) && !b.feel("no", F4, 1) && b.lap(F4, 1) && b.feel("no", F4, 1));
        assert!(b.decide(false, "no", F4, 1, 1_000_000).is_some());
        assert!(b.decide(false, "no", F4, 1, 1_000_000).is_none()); // una volta sola
        assert!(b.trial.as_ref().unwrap().say().contains("rimetti barra antirollio anteriore a 5"));
        assert!(b.read(F4, 1, &base, None) && b.trial.is_none());
        assert_eq!(ids(&b.options("under_slow", &n)), ["rarb", "fspr"]);
        // il giorno dopo si può riprovare
        assert_eq!(b.options("under_slow", &Now { at: 1_000_000 + DAY, ..n }).len(), 3);
        // al limite: si salta anche per un altro problema e su un'altra pista
        let o = b.options("over_slow", &n);
        b.limit(&o[0], &n, "over_slow", "");
        assert_eq!(b.options("traction", &Now { track: 9, ..n }).iter().filter(|x| x.id == "rarb").count(), 0);
        // verso opposto: si può
        assert!(ids(&b.options("under_slow", &n)).contains(&"rarb"));
        // meglio: il commento è risolto
        let o = b.options("under_slow", &n);
        b.start(&o[0], &n, "under_slow", "nota1", "", "", &Default::default(), None);
        v = base.clone();
        v.insert("Chassis > Rear > ArbBlade".into(), "4".into());
        b.read(F4, 1, &v, None);
        b.lap(F4, 1);
        assert!(b.feel("yes", F4, 1) && b.decide(true, "yes", F4, 1, 1_000_001).is_some() && b.trial.is_none() && b.solved_after("under_slow", F4, 1, 900_000) && !b.solved_after("under_slow", F4, 1, 1_000_001));
        assert_eq!(b.history(F4, 1, 1_000_002)[0], ("Barra antirollio posteriore: 3 diventa 4".to_string(), "Tenuta"));
        assert_eq!(b.history(F4, 1, 1_000_002).len(), 3);
        // si salva e si rilegge
        let t = serde_json::to_string(&b).unwrap();
        assert_eq!(serde_json::from_str::<Book>(&t).unwrap().tries.len(), 3);
    }

    /// setup vero della Ligier, senza dati personali
    fn ligier() -> Values {
        let mut v: Values = [
            ("TiresAero > AeroSettings > FrontDivePlanes", "HDF"),
            ("TiresAero > AeroSettings > DeckGurneySetting", "On"),
            ("TiresAero > AeroSettings > RearWingAngle", "11.5°"),
            ("TiresAero > AeroSettings > RearWingFlapAngle", "2.0 deg"),
            ("Chassis > Front > ArbSetting", "Medium"),
            ("Chassis > Rear > ArbSetting", "Medium"),
            ("Chassis > Front > ArbSize", "14.5 mm"),
            ("Chassis > Rear > ArbSize", "16.0 mm"),
            ("Chassis > Front > HeaveSpring", "105 N/mm"),
            ("Chassis > Front > HeaveSpringDefl", "13.6 mm 56.9 mm"),
            ("Chassis > Front > PushrodLengthAdj", "16.5 mm"),
            ("Chassis > Rear > ThirdSpring", "219 N/mm"),
            ("Chassis > Rear > DiffPreload", "80 Nm"),
            ("Chassis > BrakesInCarMisc > BrakePressureBias", "59.0%"),
            ("Chassis > BrakesInCarMisc > TractionControl", "2 (TC)"),
            ("Chassis > BrakesInCarMisc > CrossWeight", "49.9%"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .into();
        for (side, spring, ls, hs) in [("LeftFront", "166 N/mm", "24 clicks", "29 clicks"), ("RightFront", "166 N/mm", "24 clicks", "29 clicks"), ("LeftRear", "245 N/mm", "32 clicks", "46 clicks"), ("RightRear", "245 N/mm", "32 clicks", "46 clicks")] {
            v.insert(format!("Chassis > {side} > SpringRate"), spring.into());
            v.insert(format!("Dampers > {side}Damper > LsRbdDamping"), ls.into());
            v.insert(format!("Dampers > {side}Damper > HsCompDamping"), hs.into());
        }
        v
    }

    #[test]
    fn ligier_strade_e_prova() {
        let (mut b, base) = (Book::default(), ligier());
        let n = Now { car: LIGIER, ..now(&base) };
        assert!(knows(LIGIER) && knows(F4) && !knows(1));
        // stessi problemi della F4, ogni regolazione esiste e si legge
        for ((k, r), (f, _)) in LIGIER_RULES.iter().zip(&RULES) {
            assert_eq!(k, f);
            assert!(!b.options(k, &n).is_empty(), "{k}");
            assert!(r.iter().all(|r| adj(LIGIER, r.adj).is_some_and(|a| a.read(&base, None).is_some())), "{k}");
            println!("{k}: {}", b.options(k, &n).iter().map(|o| format!("{} [{} → {}]", o.name, o.from, o.to)).collect::<Vec<_>>().join(" · "));
        }
        assert!(LIGIER_ADJ.iter().all(|a| LIGIER_RULES.iter().any(|(_, r)| r.iter().any(|r| r.adj == a.id))));
        let o = b.options("under_slow", &n);
        assert_eq!((ids(&o), o[0].from.as_str(), o[0].to.as_str()), (vec!["farb", "rarb", "farbsize", "diff", "fspr"], "Medium", "Soft"));
        assert_eq!((o[2].from.as_str(), o[2].to.as_str(), o[2].say.as_str()), ("14,5 mm", "il valore subito sotto", "Barra antirollio anteriore, misura: da 14,5 al valore subito sotto"));
        // alette già al massimo e gurney già montato: si passa all'ala
        assert_eq!(ids(&b.options("under_fast", &n)), ["flap", "rw"]);
        assert_eq!(ids(&b.options("over_fast", &n)), ["flap", "rw", "dive"]);
        assert_eq!(b.options("traction", &n)[0].to, "3");
        assert_eq!((b.options("kerb", &n)[0].to.as_str(), b.options("brake", &n)[1].to.as_str()), ("28 clic", "33 clic"));
        assert_eq!(b.options("lock", &n)[0].to, "58,5%");
        // una ripartizione dal vivo che non è una percentuale non vale
        assert_eq!(b.options("lock", &Now { bias: Some(2.0), ..n })[0].from, "59,0");
        assert_eq!(b.options("lock", &Now { fixed: true, ..n }).len(), 1);
        assert!(b.options("traction", &Now { fixed: true, ..n }).is_empty());
        assert!(b.options("bottom", &n)[0].lose.contains("Pushrod Length Adj"));

        // passo sconosciuto: vale quello messo nel garage
        let o = b.options("under_fast", &n);
        b.start(&o[0], &n, "under_fast", "", "", "", &Default::default(), None);
        assert_eq!(b.trial.as_ref().unwrap().json(false)["to"], "il valore subito sotto");
        let mut v = base.clone();
        v.insert("TiresAero > AeroSettings > RearWingFlapAngle".into(), "2.5 deg".into());
        b.read(LIGIER, 1, &v, None);
        assert!(!b.trial.as_ref().unwrap().set); // dalla parte sbagliata
        v.insert("TiresAero > AeroSettings > RearWingFlapAngle".into(), "1.0 deg".into());
        assert!(b.read(LIGIER, 1, &v, None));
        assert_eq!(b.trial.as_ref().unwrap().json(false)["to"], "1,0°");
        assert!(!b.lap(F4, 1) && b.lap(LIGIER, 1) && b.feel("no", LIGIER, 1) && b.decide(false, "no", LIGIER, 1, 1_000_000).is_some());
        assert_eq!(b.trial.as_ref().unwrap().say(), "Prima rimetti flap dell'ala posteriore a 2");
        assert!(b.read(LIGIER, 1, &base, None) && b.trial.is_none());
        assert_eq!(b.history(LIGIER, 1, 1_000_001)[0].0, "Flap dell'ala posteriore: 2,0 diventa 1,0°");
        assert_eq!(ids(&b.options("under_fast", &n)), ["rw"]);

        // parole, e voci che si muovono da sole
        let o = b.options("bottom", &n);
        b.start(&o[0], &n, "bottom", "", "", "", &Default::default(), None);
        v = base.clone();
        v.insert("Chassis > Front > HeaveSpring".into(), "120 N/mm".into());
        v.insert("Chassis > Front > HeaveSpringDefl".into(), "11.9 mm 56.9 mm".into());
        v.insert("Chassis > Front > PushrodLengthAdj".into(), "16.0 mm".into());
        assert!(b.read(LIGIER, 1, &v, None) && b.trial.as_ref().is_some_and(|t| t.set && !t.others));
        assert!(b.trial.as_ref().unwrap().reason().starts_with("Più rigida: davanti"));
        // parola che non si conosce o lati diversi: non si propone
        v = base.clone();
        v.insert("Chassis > Front > ArbSetting".into(), "?".into());
        v.insert("Chassis > LeftFront > SpringRate".into(), "150 N/mm".into());
        assert_eq!(ids(&b.options("under_slow", &Now { values: &v, ..n })), ["rarb", "farbsize", "diff"]);
    }

    /// setup vero della Super Formula Lights, senza dati personali
    fn sfl() -> Values {
        let mut v: Values = [
            ("TiresAero > AeroSetup > FrontFlapAngle", "21 deg"),
            ("TiresAero > AeroSetup > RearUpperFlap", "21 deg"),
            ("TiresAero > AeroSetup > RearBeamWing", "12 deg"),
            ("Chassis > Front > PRodLengthOffset", "-10.0 mm"),
            ("Chassis > Front > ArbBlades", "3-3"),
            ("Chassis > Rear > PRodLengthOffset", "28.0 mm"),
            ("Chassis > Rear > ArbArmLength", "Position 3"),
            ("Chassis > BrakesInCarMisc > BrakePressureBias", "57.0%"),
            ("Chassis > Differential > Preload", "50 Nm"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .into();
        for (side, key, x) in [("Front", "TorsionBarOD", "13.87 mm"), ("Front", "CompDamping", "5 clicks"), ("Front", "RbdDamping", "3 clicks"), ("Rear", "SpringRate", "166 N/mm"), ("Rear", "CompDamping", "5 clicks")] {
            for lr in ["Left", "Right"] {
                v.insert(format!("Chassis > {lr}{side} > {key}"), x.into());
            }
        }
        v
    }

    #[test]
    fn sfl_strade_e_prova() {
        let (mut b, base) = (Book::default(), sfl());
        let n = Now { car: SFL, ..now(&base) };
        for ((k, r), (f, _)) in SFL_RULES.iter().zip(&RULES) {
            assert_eq!(k, f);
            assert_eq!(b.options(k, &n).len(), r.len(), "{k}");
            println!("{k}: {}", b.options(k, &n).iter().map(|o| format!("{} [{} → {}]", o.name, o.from, o.to)).collect::<Vec<_>>().join(" · "));
        }
        assert!(SFL_ADJ.iter().all(|a| SFL_RULES.iter().any(|(_, r)| r.iter().any(|r| r.adj == a.id))));
        let o = b.options("under_slow", &n);
        let to = |i: usize| (o[i].from.clone(), o[i].to.clone());
        assert_eq!((to(0), to(1), to(2)), (("3-3".into(), "2-3".into()), ("Position 3".into(), "Position 4".into()), ("13,87".into(), "13,57 mm".into())));
        assert_eq!(o[0].say, "Barra antirollio anteriore, lame: da 3 e 3 a 2 e 3");
        // lame: tutte le strade restano tra 1 e 5
        let a = adj(SFL, "farb").unwrap();
        let go = |x: &str, d: f64| a.read(&Values::from([("Chassis > Front > ArbBlades".to_string(), x.to_string())]), None).and_then(|f| a.target(f, d)).map(|t| a.show(t, true));
        let w = |x: &str| Some(x.to_string());
        assert_eq!([go("2-3", -1.0), go("2-3", 1.0), go("1-4", -1.0), go("2-5", 1.0), go("4-2", -1.0), go("1-1", -1.0), go("5-5", 1.0)], [w("2-2"), w("3-3"), w("1-3"), w("3-5"), w("3-2"), None, None]);
        // la prova: una lama, poi il puntone rimesso dopo le molle non conta come altra modifica
        b.start(&o[0], &n, "under_slow", "", "", "", &Default::default(), None);
        let mut v = base.clone();
        v.insert("Chassis > Front > ArbBlades".into(), "2-3".into());
        assert!(b.read(SFL, 1, &v, None) && b.trial.as_ref().is_some_and(|t| t.set && !t.others));
        assert!(b.lap(SFL, 1) && b.feel("no", SFL, 1) && b.decide(false, "no", SFL, 1, 1_000_000).is_some());
        assert!(b.read(SFL, 1, &base, None) && b.trial.is_none());
        assert_eq!(b.history(SFL, 1, 1_000_001)[0].0, "Barra antirollio anteriore, lame: 3-3 diventa 2-3");
        let o = b.options("traction", &n);
        b.start(o.iter().find(|x| x.id == "rspr").unwrap(), &n, "traction", "", "", "", &Default::default(), None);
        v = base.clone();
        for k in ["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"] {
            v.insert(k.into(), "158 N/mm".into());
        }
        v.insert("Chassis > Rear > PRodLengthOffset".into(), "29.0 mm".into());
        assert!(b.read(SFL, 1, &v, None) && b.trial.as_ref().is_some_and(|t| t.set && !t.others));
    }

    #[test]
    fn ferrari_strade_e_prova() {
        let base = crate::partenza::tests::ferrari(10, false);
        let mut b = Book::default();
        let n = Now { car: FERRARI, ..now(&base) };
        for ((k, r), (f, _)) in FERRARI_RULES.iter().zip(&RULES) {
            assert_eq!(k, f);
            assert_eq!(b.options(k, &n).len(), r.len(), "{k}");
            println!("{k}: {}", b.options(k, &n).iter().map(|o| format!("{} [{} → {}]", o.name, o.from, o.to)).collect::<Vec<_>>().join(" · "));
        }
        assert!(FERRARI_ADJ.iter().all(|a| FERRARI_RULES.iter().any(|(_, r)| r.iter().any(|r| r.adj == a.id))));
        let to = |k: &str, i: usize| b.options(k, &n)[i].to.clone();
        assert_eq!([to("under_slow", 0), to("under_fast", 0), to("under_fast", 1), to("under_fast", 2), to("bottom", 0), to("lock", 1), to("traction", 0)], ["il valore subito sotto", "9°", "51,4 mm", "68,1 mm", "53,4 mm", "5", "5"]);
        // l'ala va anche sotto zero; l'ABS non passa alle posizioni da bagnato
        let go = |id: &str, x: f64, d: f64| adj(FERRARI, id).unwrap().target(x, d);
        assert_eq!((go("rw", 0.0, -1.0), go("abs", 7.0, 1.0), go("abs", 9.0, 1.0), go("tc", 12.0, 1.0), go("frh", 50.4, -1.0), go("rrh", 92.0, 1.0)), (Some(-1.0), None, None, None, None, None));
        // la prova dell'ala: il calcolatore aerodinamico e le luci si muovono da soli
        let o = b.options("under_fast", &n);
        b.start(&o[0], &n, "under_fast", "", "", "", &Default::default(), None);
        let mut v = base.clone();
        v.insert("Chassis > Rear > RearWingAngle".into(), "9 degrees".into());
        v.insert("TiresAero > AeroBalanceCalc > RearWingAngle".into(), "9 degrees".into());
        v.insert("TiresAero > AeroBalanceCalc > FrontDownforce".into(), "42.1%".into());
        v.insert("Chassis > FrontBrakesLights > NightLedStripColor".into(), "Purple".into());
        assert!(b.read(FERRARI, 1, &v, None) && b.trial.as_ref().is_some_and(|t| t.set && !t.others));
    }

    #[test]
    fn porsche_strade_e_prova() {
        let base = crate::partenza::tests::porsche("11.7", false);
        let mut b = Book::default();
        let n = Now { car: PORSCHE, ..now(&base) };
        for ((k, r), (f, _)) in PORSCHE_RULES.iter().zip(&RULES) {
            assert_eq!(k, f);
            assert_eq!(b.options(k, &n).len(), r.len(), "{k}");
            println!("{k}: {}", b.options(k, &n).iter().map(|o| format!("{} [{} → {}]", o.name, o.from, o.to)).collect::<Vec<_>>().join(" · "));
        }
        assert!(PORSCHE_ADJ.iter().all(|a| PORSCHE_RULES.iter().any(|(_, r)| r.iter().any(|r| r.adj == a.id))));
        let to = |k: &str, i: usize| b.options(k, &n)[i].to.clone();
        assert_eq!([to("under_slow", 0), to("under_fast", 0), to("under_fast", 1), to("under_fast", 2), to("traction", 0)], ["3", "il valore subito sotto", "50,0 mm", "74,0 mm", "5"]);
        // sotto 50 mm davanti non si va, e da 50 non si scende
        let go = |id: &str, x: f64, d: f64| adj(PORSCHE, id).unwrap().target(x, d);
        assert_eq!((go("frh", 50.0, -1.0), go("frh", 53.0, -1.0), go("rarb", 1.0, -1.0), go("fcomp", 0.0, -1.0)), (None, Some(52.0), None, None));
        // la prova delle molle: altezze, splitter, campanatura e convergenza si muovono da sole
        let o = b.options("over_slow", &n);
        b.start(o.iter().find(|x| x.id == "rspr").unwrap(), &n, "over_slow", "", "", "", &Default::default(), None);
        let mut v = base.clone();
        for (k, x) in [("LeftRear > SpringRate", "280 N/mm"), ("RightRear > SpringRate", "280 N/mm"), ("LeftRear > RideHeight", "71.8 mm"), ("RightRear > Camber", "-2.7 deg"), ("FrontBrakesLights > FrontSplitterHeight", "52.3 mm"), ("FrontBrakesLights > NightLedStripColor", "Red")] {
            v.insert(format!("Chassis > {k}"), x.into());
        }
        assert!(b.read(PORSCHE, 1, &v, None) && b.trial.as_ref().is_some_and(|t| t.set && !t.others));
        // l'altezza dietro: 73,9 al posto di 74,0 va bene, è il valore che c'è
        let mut b = Book::default();
        let o = b.options("bottom_rear", &n);
        b.start(&o[0], &n, "bottom_rear", "", "", "", &Default::default(), None);
        let mut v = base.clone();
        for k in ["Left", "Right"] {
            v.insert(format!("Chassis > {k}Rear > RideHeight"), "73.9 mm".into());
        }
        assert!(b.read(PORSCHE, 1, &v, None) && b.trial.as_ref().is_some_and(|t| t.set && !t.others));
    }

    #[test]
    fn temerario_strade_e_prova() {
        let base = crate::partenza::tests::temerario(11, false);
        let mut b = Book::default();
        let n = Now { car: TEMERARIO, ..now(&base) };
        for ((k, r), (f, _)) in TEMERARIO_RULES.iter().zip(&RULES) {
            assert_eq!(k, f);
            assert_eq!(b.options(k, &n).len(), r.len(), "{k}");
            println!("{k}: {}", b.options(k, &n).iter().map(|o| format!("{} [{} → {}]", o.name, o.from, o.to)).collect::<Vec<_>>().join(" · "));
        }
        assert!(TEMERARIO_ADJ.iter().all(|a| TEMERARIO_RULES.iter().any(|(_, r)| r.iter().any(|r| r.adj == a.id))));
        let to = |k: &str, i: usize| b.options(k, &n)[i].to.clone();
        assert_eq!([to("under_fast", 0), to("under_fast", 1), to("lock", 1), to("traction", 0)], ["10°", "50,0 mm", "6", "6"]);
        // niente consigli su barre e ammortizzatori, e mai le posizioni da bagnato
        assert!(["farb", "rarb", "flc", "freb", "rreb", "fcomp", "rcomp"].iter().all(|id| adj(TEMERARIO, id).is_none()));
        assert_eq!((adj(TEMERARIO, "abs").unwrap().target(7.0, 1.0), adj(TEMERARIO, "tc").unwrap().target(7.0, 1.0)), (None, None));
        // la prova dell'ala: luci, servosterzo e calcolatore non contano, una barra sì
        let o = b.options("under_fast", &n);
        b.start(&o[0], &n, "under_fast", "", "", "", &Default::default(), None);
        let mut v = base.clone();
        for (k, x) in [("Chassis > Rear > RearWingAngle", "10 gradi"), ("TiresAero > AeroBalanceCalc > RearWingAngle", "10 gradi"), ("Chassis > FrontBrakesLights > DrlColor", "Red"), ("Chassis > InCarAdjustments > PowerSteeringAssist", "3")] {
            v.insert(k.into(), x.into());
        }
        assert!(b.read(TEMERARIO, 1, &v, None) && b.trial.as_ref().is_some_and(|t| t.set && !t.others));
        v.insert("Chassis > Rear > ArbBlades".into(), "2".into());
        b.read(TEMERARIO, 1, &v, None);
        assert!(b.trial.as_ref().is_some_and(|t| t.others));
    }

    #[test]
    fn altre_gt3_strade_e_versi() {
        for car in [BMW, MERCEDES, MUSTANG, MCLAREN, ACURA] {
            let base = crate::partenza::tests::gt3(car, "8", false);
            let b = Book::default();
            let n = Now { car, ..now(&base) };
            let (adjs, rules) = book(car);
            for ((k, r), (f, _)) in rules.iter().zip(&RULES) {
                assert_eq!(k, f);
                assert_eq!(b.options(k, &n).len(), r.len(), "{car} {k}");
                println!("{car} {k}: {}", b.options(k, &n).iter().map(|o| format!("{} [{} → {}]", o.name, o.from, o.to)).collect::<Vec<_>>().join(" · "));
            }
            assert!(adjs.iter().all(|a| rules.iter().any(|(_, r)| r.iter().any(|r| r.adj == a.id))), "{car}");
            // la prova dell'ala: luci e calcolatore aerodinamico si muovono da soli, le molle no
            let (o, wing) = (b.options("over_fast", &n), adj(car, "rw").unwrap().keys[0]);
            let mut b = Book::default();
            b.start(&o[0], &n, "over_fast", "", "", "", &Default::default(), None);
            let mut v = base.clone();
            v.insert(wing.into(), "9 degrees".into());
            for k in ["RearWingAngle", "WingSetting", "FrontDownforce"] {
                v.insert(format!("TiresAero > AeroBalanceCalc > {k}"), "9 degrees".into());
            }
            v.insert("Chassis > FrontBrakes > FrontSplitterHeight".into(), "51.0 mm".into());
            v.insert("Chassis > FrontBrakesLights > NightLedStripColor".into(), "Red".into());
            assert!(b.read(car, 1, &v, None) && b.trial.as_ref().is_some_and(|t| t.set && !t.others), "{car}");
            v.insert("Chassis > LeftRear > SpringRate".into(), "300 N/mm".into());
            v.insert("Chassis > RightRear > SpringRate".into(), "300 N/mm".into());
            b.read(car, 1, &v, None);
            assert!(b.trial.as_ref().is_some_and(|t| t.others), "{car}");
        }
        // «più rigido» in numeri, auto per auto (regole-gt3.md): sbagliare qui dà il consiglio al contrario
        let dir = |car: i64, k: &str, id: &str| book(car).1.iter().find(|x| x.0 == k).and_then(|x| x.1.iter().find(|r| r.adj == id)).map(|r| r.dir);
        for (car, soft) in [(MUSTANG, -1.0), (ACURA, -1.0), (MERCEDES, -1.0), (MCLAREN, 1.0)] {
            for (k, id) in [("under_slow", "flc"), ("under_slow", "freb"), ("kerb", "fcomp"), ("kerb", "rcomp")] {
                assert_eq!(dir(car, k, id), Some(soft), "{car} {id}");
            }
            assert_eq!((dir(car, "brake", "rreb"), dir(car, "over_slow", "rarb")), (Some(-soft), Some(-1.0)), "{car}");
        }
        assert_eq!([MUSTANG, ACURA, MCLAREN, BMW, MERCEDES].map(|c| dir(c, "traction", "tc").unwrap()), [1.0, 1.0, 1.0, 1.0, -1.0]);
        // quello che non si sa resta fuori
        assert!(["farb", "rarb", "flc", "freb", "rreb", "fcomp", "rcomp"].iter().all(|id| adj(BMW, id).is_none()));
        assert!(adj(MCLAREN, "farb").is_none() && adj(MERCEDES, "abs").is_none());
        // i limiti
        let go = |car, id: &str, x, d| adj(car, id).unwrap().target(x, d);
        assert_eq!([go(MUSTANG, "farb", 5.0, 1.0), go(ACURA, "rarb", 5.0, 1.0), go(MCLAREN, "rarb", 7.0, 1.0), go(MERCEDES, "farb", 5.0, 1.0), go(MERCEDES, "tc", 1.0, -1.0), go(ACURA, "abs", 7.0, 1.0), go(BMW, "rrh", 94.0, 1.0)], [None; 7]);
        assert_eq!((go(ACURA, "rrh", 60.0, 1.0), go(MUSTANG, "rrh", 60.0, 1.0), go(MERCEDES, "rarb", 3.0, -1.0)), (Some(61.0), Some(62.0), Some(2.0)));
    }

    #[test]
    fn gtp_strade_e_versi() {
        for (car, tips) in [(P963, 17), (HYBRID, 19), (F499, 10)] {
            let base = crate::partenza::tests::gtp(car, "15", false);
            let b = Book::default();
            let n = Now { car, ..now(&base) };
            let (adjs, rules) = book(car);
            assert_eq!(adjs.len(), tips, "{car}");
            for ((k, r), (f, _)) in rules.iter().zip(&RULES) {
                assert_eq!(k, f);
                assert_eq!(b.options(k, &n).len(), r.len(), "{car} {k}");
                println!("{car} {k}: {}", b.options(k, &n).iter().map(|o| format!("{} [{} → {}]", o.name, o.from, o.to)).collect::<Vec<_>>().join(" · "));
            }
            assert!(adjs.iter().all(|a| rules.iter().any(|(_, r)| r.iter().any(|r| r.adj == a.id))), "{car}");
            // molla centrale più rigida: appoggi, puntoni e deflessioni si muovono con lei; l'ala no
            let o = b.options("bottom", &n);
            let mut b = Book::default();
            b.start(&o[0], &n, "bottom", "", "", "", &Default::default(), None);
            let mut v = base.clone();
            v.insert("Chassis > Front > HeaveSpring".into(), if car == F499 { "4" } else { "240 N/mm" }.into());
            for k in ["Chassis > Front > PushrodLengthOffset", "Chassis > Front > PushrodLengthDelta", "Chassis > Front > HeavePerchOffset", "Chassis > LeftFront > RideHeight", "Chassis > Front > HeaveSpringDefl", "BrakesDriveUnit > Fuel > FuelTarget", "Systems > HybridConfig > HybridRearDriveEnabled"] {
                v.insert(k.into(), "-3.0 mm".into());
            }
            assert!(b.read(car, 1, &v, None) && b.trial.as_ref().is_some_and(|t| t.set && !t.others), "{car}");
            v.insert("TiresAero > AeroSettings > RearWingAngle".into(), "14 degrees".into());
            b.read(car, 1, &v, None);
            assert!(b.trial.as_ref().is_some_and(|t| t.others), "{car}");
        }
        let dir = |car: i64, k: &str, id: &str| book(car).1.iter().find(|x| x.0 == k).and_then(|x| x.1.iter().find(|r| r.adj == id)).map(|r| r.dir);
        for car in [P963, HYBRID] {
            assert_eq!([dir(car, "under_slow", "farb"), dir(car, "over_slow", "rarb"), dir(car, "under_fast", "rpush"), dir(car, "over_fast", "rpush"), dir(car, "kerb", "fcomp"), dir(car, "brake", "rreb")], [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0].map(Some), "{car}");
        }
        // 499P: quello che non si è visto nel garage resta fuori
        assert!(["farb", "rarb", "farbsize", "rarbsize", "rpush", "fcomp", "rcomp", "rreb"].iter().all(|id| adj(F499, id).is_none()));
        // barra staccata: le lame non si consigliano, e staccarla non si propone mai
        let mut v = crate::partenza::tests::gtp(P963, "15", false);
        v.insert("Chassis > Front > ArbSetting".into(), "Disconnected".into());
        let b = Book::default();
        assert_eq!(b.options("under_slow", &Now { car: P963, ..now(&v) })[0].id, "rarb");
        let go = |car, id: &str, x, d| adj(car, id).unwrap().target(x, d);
        assert_eq!([go(HYBRID, "farbsize", 1.0, -1.0), go(P963, "rarbsize", 1.0, -1.0), go(HYBRID, "farb", 1.0, -1.0), go(F499, "heave", 1.0, -1.0)], [None; 4]);
        // la ripartizione letta dall'auto tiene i quarti di punto
        assert_eq!(adj(F499, "bias").unwrap().read(&v, Some(53.75)), Some(53.75));
    }
}
