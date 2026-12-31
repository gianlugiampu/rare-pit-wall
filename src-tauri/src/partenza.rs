//! S5 (30/12/2026, bozza approvata da Gianluca: A, e B solo sulle piste nuove) · Setup di partenza della FIA F4,
//! e dal 31/12/2026 della Ligier JS P320, della Super Formula Lights e della Ferrari 296 GT3.
//! I setup già usati su ogni pista vengono dai file di telemetria sul PC e dalle uscite dal vivo. Pista conosciuta: una
//! base e la scheda dei valori nell'ordine del garage. Pista nuova: due basi, più carico e più scarico, da provare.
//! La «pista simile» non si sceglie da sola: sui dati veri indovinava le ali 7 volte su 14 (docs/claude/piano-setup.md del sito).
//! Ligier: finché si conosce un solo setup, «più scarico» è lo stesso con meno alette e senza gurney (scelta di Gianluca, 31/12/2026).
//! GT3 (Porsche esclusa): allo stesso modo, due gradi di ala in meno.

use crate::consiglio::{blades, num, pair, position, word_at, Try, Values, ACURA, BMW, CARS, F4, F499, FERRARI, HYBRID, LIGIER, MCLAREN, MERCEDES, MUSTANG, P963, PORSCHE, SFL, TEMERARIO};
use crate::diagnosi::Diag;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// i valori della scheda, per nome breve
pub type Sheet = BTreeMap<String, f64>;

struct Item {
    /// uguale a quello delle modifiche in consiglio.rs, dove c'è
    id: &'static str,
    name: &'static str,
    page: &'static str,
    keys: &'static [&'static str],
    unit: &'static str,
    dec: usize,
    how: How,
}
/// come iRacing scrive il valore
enum How {
    Num,
    /// a parole, dal meno al più: nella scheda vale il posto
    Words(&'static [&'static str]),
    /// «2-3»
    Blades,
    /// «Position 2»
    Position,
    /// «45 coast/80 drive»
    Ramps,
    /// «50/75»: gli stessi due numeri, senza parole
    Slash,
}
const fn i(id: &'static str, name: &'static str, page: &'static str, keys: &'static [&'static str], unit: &'static str, dec: usize) -> Item {
    Item { id, name, page, keys, unit, dec, how: How::Num }
}
const fn w(id: &'static str, name: &'static str, page: &'static str, keys: &'static [&'static str], words: &'static [&'static str]) -> Item {
    Item { id, name, page, keys, unit: "", dec: 0, how: How::Words(words) }
}
const fn h(id: &'static str, name: &'static str, page: &'static str, keys: &'static [&'static str], how: How) -> Item {
    Item { id, name, page, keys, unit: "", dec: 0, how }
}
const AERO: &str = "Tires & Aero";
const FRONT: &str = "Chassis, Front";
const FW: &str = "Chassis, Left Front e Right Front";
const RW: &str = "Chassis, Left Rear e Right Rear";
const REAR: &str = "Chassis, Rear";
/// nell'ordine delle schermate del garage
const ITEMS: [Item; 20] = [
    i("cold", "Pressione a freddo, tutte", AERO, &["TiresAero > LeftFront > ColdPressure", "TiresAero > RightFront > ColdPressure", "TiresAero > LeftRear > ColdPressure", "TiresAero > RightRear > ColdPressure"], " kPa", 0),
    i("fw", "Ala anteriore", AERO, &["TiresAero > Aero > FrontMainplaneAngle"], "°", 0),
    i("rw", "Ala posteriore", AERO, &["TiresAero > Aero > RearWingAngle"], "°", 0),
    i("push", "Puntone anteriore", FRONT, &["Chassis > Front > PushrodOffset"], " mm", 1),
    i("farb", "Barra anteriore", FRONT, &["Chassis > Front > ArbBlade"], "", 0),
    i("fcomp", "Compressione anteriore", FRONT, &["Chassis > Front > DamperCompressionStiffness"], " clic", 0),
    i("freb", "Estensione anteriore", FRONT, &["Chassis > Front > DamperReboundStiffness"], " clic", 0),
    i("bias", "Ripartizione dei freni", FRONT, &["Chassis > Front > BrakePressureBias"], "%", 1),
    i("fspr", "Molle anteriori", FW, &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], " N/mm", 0),
    i("caster", "Caster", FW, &["Chassis > LeftFront > Caster", "Chassis > RightFront > Caster"], "°", 1),
    i("fcam", "Campanatura anteriore", FW, &["Chassis > LeftFront > Camber", "Chassis > RightFront > Camber"], "°", 1),
    i("ftoe", "Convergenza anteriore", FW, &["Chassis > LeftFront > ToeIn", "Chassis > RightFront > ToeIn"], " mm", 1),
    i("rspr", "Molle posteriori", RW, &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], " N/mm", 0),
    i("rcam", "Campanatura posteriore", RW, &["Chassis > LeftRear > Camber", "Chassis > RightRear > Camber"], "°", 1),
    i("rtoe", "Convergenza posteriore", RW, &["Chassis > LeftRear > ToeIn", "Chassis > RightRear > ToeIn"], " mm", 1),
    i("fuel", "Benzina", REAR, &["Chassis > Rear > FuelLevel"], " L", 0),
    i("rpush", "Puntone posteriore", REAR, &["Chassis > Rear > PushrodOffset"], " mm", 1),
    i("rarb", "Barra posteriore", REAR, &["Chassis > Rear > ArbBlade"], "", 0),
    i("rcomp", "Compressione posteriore", REAR, &["Chassis > Rear > DamperCompressionStiffness"], " clic", 0),
    i("rreb", "Estensione posteriore", REAR, &["Chassis > Rear > DamperReboundStiffness"], " clic", 0),
];

const MISC: &str = "Chassis, Brakes/In-Car Misc";
const DAMP: &str = "Dampers";
/// Ligier: le voci diverse a destra e a sinistra anche nel setup di serie (appoggi delle molle, compressione lenta dietro) sono separate.
/// «RightFront» delle gomme è scritto così da iRacing. Fuori: gomme da asciutto o bagnato, che dipendono dal meteo, e i valori calcolati
const LIGIER_ITEMS: [Item; 41] = [
    i("cold", "Pressione iniziale, tutte", AERO, &["TiresAero > LeftFrontTire > StartingPressure", "TiresAero > RightFront > StartingPressure", "TiresAero > LeftRearTire > StartingPressure", "TiresAero > RightRearTire > StartingPressure"], " kPa", 0),
    w("dive", "Alette anteriori", AERO, &["TiresAero > AeroSettings > FrontDivePlanes"], &["LDF", "MDF", "HDF"]),
    w("gurney", "Gurney posteriore", AERO, &["TiresAero > AeroSettings > DeckGurneySetting"], &["Off", "On"]),
    i("rw", "Ala posteriore", AERO, &["TiresAero > AeroSettings > RearWingAngle"], "°", 1),
    i("flap", "Flap dell'ala posteriore", AERO, &["TiresAero > AeroSettings > RearWingFlapAngle"], "°", 1),
    i("heave", "Molla centrale anteriore", FRONT, &["Chassis > Front > HeaveSpring"], " N/mm", 0),
    i("heavep", "Appoggio della molla centrale anteriore", FRONT, &["Chassis > Front > HeavePerchOffset"], " mm", 1),
    i("push", "Puntone anteriore", FRONT, &["Chassis > Front > PushrodLengthAdj"], " mm", 1),
    i("farbsize", "Barra anteriore, misura", FRONT, &["Chassis > Front > ArbSize"], " mm", 1),
    w("farb", "Barra anteriore, regolazione", FRONT, &["Chassis > Front > ArbSetting"], &["Soft", "Medium", "Hard"]),
    i("ftoe", "Convergenza anteriore", FRONT, &["Chassis > Front > ToeIn"], " mm", 1),
    i("fspr", "Molle anteriori", FW, &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], " N/mm", 0),
    i("lfp", "Appoggio molla anteriore, sinistra", FW, &["Chassis > LeftFront > SpringPerchOffset"], " mm", 1),
    i("rfp", "Appoggio molla anteriore, destra", FW, &["Chassis > RightFront > SpringPerchOffset"], " mm", 1),
    i("fcam", "Campanatura anteriore", FW, &["Chassis > LeftFront > Camber", "Chassis > RightFront > Camber"], "°", 1),
    i("rspr", "Molle posteriori", RW, &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], " N/mm", 0),
    i("lrp", "Appoggio molla posteriore, sinistra", RW, &["Chassis > LeftRear > SpringPerchOffset"], " mm", 1),
    i("rrp", "Appoggio molla posteriore, destra", RW, &["Chassis > RightRear > SpringPerchOffset"], " mm", 1),
    i("rcam", "Campanatura posteriore", RW, &["Chassis > LeftRear > Camber", "Chassis > RightRear > Camber"], "°", 1),
    i("rtoe", "Convergenza posteriore", RW, &["Chassis > LeftRear > ToeIn", "Chassis > RightRear > ToeIn"], " mm", 1),
    i("fcyl", "Pompa freno anteriore", MISC, &["Chassis > BrakesInCarMisc > FrontMasterCyl"], " mm", 1),
    i("rcyl", "Pompa freno posteriore", MISC, &["Chassis > BrakesInCarMisc > RearMasterCyl"], " mm", 1),
    i("bias", "Ripartizione dei freni", MISC, &["Chassis > BrakesInCarMisc > BrakePressureBias"], "%", 1),
    i("tc", "Controllo di trazione", MISC, &["Chassis > BrakesInCarMisc > TractionControl"], "", 0),
    i("gas", "Forma del gas", MISC, &["Chassis > BrakesInCarMisc > ThrottleShape"], "", 0),
    i("fuel", "Benzina", REAR, &["Chassis > Rear > FuelLevel"], " L", 0),
    i("third", "Molla centrale posteriore", REAR, &["Chassis > Rear > ThirdSpring"], " N/mm", 0),
    i("thirdp", "Appoggio della molla centrale posteriore", REAR, &["Chassis > Rear > ThirdPerchOffset"], " mm", 1),
    i("rpush", "Puntone posteriore", REAR, &["Chassis > Rear > PushrodLengthAdj"], " mm", 1),
    i("rarbsize", "Barra posteriore, misura", REAR, &["Chassis > Rear > ArbSize"], " mm", 1),
    w("rarb", "Barra posteriore, regolazione", REAR, &["Chassis > Rear > ArbSetting"], &["Soft", "Medium", "Hard"]),
    i("diff", "Precarico del differenziale", REAR, &["Chassis > Rear > DiffPreload"], " Nm", 0),
    i("flc", "Anteriori, compressione lenta", DAMP, &["Dampers > LeftFrontDamper > LsCompDamping", "Dampers > RightFrontDamper > LsCompDamping"], " clic", 0),
    i("fcomp", "Anteriori, compressione veloce", DAMP, &["Dampers > LeftFrontDamper > HsCompDamping", "Dampers > RightFrontDamper > HsCompDamping"], " clic", 0),
    i("freb", "Anteriori, estensione lenta", DAMP, &["Dampers > LeftFrontDamper > LsRbdDamping", "Dampers > RightFrontDamper > LsRbdDamping"], " clic", 0),
    i("fhr", "Anteriori, estensione veloce", DAMP, &["Dampers > LeftFrontDamper > HsRbdDamping", "Dampers > RightFrontDamper > HsRbdDamping"], " clic", 0),
    i("lrlc", "Posteriore sinistro, compressione lenta", DAMP, &["Dampers > LeftRearDamper > LsCompDamping"], " clic", 0),
    i("rrlc", "Posteriore destro, compressione lenta", DAMP, &["Dampers > RightRearDamper > LsCompDamping"], " clic", 0),
    i("rcomp", "Posteriori, compressione veloce", DAMP, &["Dampers > LeftRearDamper > HsCompDamping", "Dampers > RightRearDamper > HsCompDamping"], " clic", 0),
    i("rreb", "Posteriori, estensione lenta", DAMP, &["Dampers > LeftRearDamper > LsRbdDamping", "Dampers > RightRearDamper > LsRbdDamping"], " clic", 0),
    i("rhr", "Posteriori, estensione veloce", DAMP, &["Dampers > LeftRearDamper > HsRbdDamping", "Dampers > RightRearDamper > HsRbdDamping"], " clic", 0),
];
/// quello che dà carico alla Ligier, e che si toglie per la base più scarica
const LOAD: [&str; 4] = ["dive", "gurney", "rw", "flap"];

const DIFF: &str = "Chassis, Differential";
/// Super Formula Lights: destra e sinistra separate solo dove un setup vero le aveva diverse (campanatura anteriore).
/// Rapporti, barre e gurney: alcune parole vengono dal manuale e non sono ancora state viste in un setup
const SFL_ITEMS: [Item; 39] = [
    i("cold", "Pressione a freddo, tutte", AERO, &["TiresAero > LeftFront > ColdPressure", "TiresAero > RightFront > ColdPressure", "TiresAero > LeftRear > ColdPressure", "TiresAero > RightRear > ColdPressure"], " kPa", 0),
    w("pack", "Pacchetto aerodinamico", AERO, &["TiresAero > AeroSetup > AeroPackage"], &["Low DF", "Medium DF", "High DF"]),
    w("fconf", "Tipo di flap anteriore", AERO, &["TiresAero > AeroSetup > FrontFlapConfig"], &["Low DF", "Medium DF", "High DF"]),
    i("fw", "Flap anteriore", AERO, &["TiresAero > AeroSetup > FrontFlapAngle"], "°", 0),
    w("fgur", "Gurney del flap anteriore", AERO, &["TiresAero > AeroSetup > FrontFlapGurney"], &["None", "5 mm", "10 mm"]),
    i("rw", "Flap superiore posteriore", AERO, &["TiresAero > AeroSetup > RearUpperFlap"], "°", 0),
    i("beam", "Ala posteriore bassa", AERO, &["TiresAero > AeroSetup > RearBeamWing"], "°", 0),
    i("heave", "Molla centrale anteriore", FRONT, &["Chassis > Front > HeaveSpring"], " N/mm", 0),
    i("heavep", "Appoggio della molla centrale anteriore", FRONT, &["Chassis > Front > HeavePerchOffset"], " mm", 1),
    i("push", "Puntone anteriore", FRONT, &["Chassis > Front > PRodLengthOffset"], " mm", 1),
    w("farbsize", "Barra anteriore, misura", FRONT, &["Chassis > Front > ArbSize"], &["Disconnected", "Soft", "Medium", "Stiff"]),
    w("farm", "Barra anteriore, braccio", FRONT, &["Chassis > Front > ArbArmLength"], &["Short", "Medium", "Long"]),
    h("farb", "Barra anteriore, lame", FRONT, &["Chassis > Front > ArbBlades"], How::Blades),
    i("fcyl", "Pompa freno anteriore", MISC, &["Chassis > BrakesInCarMisc > FrontMasterCyl"], " mm", 1),
    i("rcyl", "Pompa freno posteriore", MISC, &["Chassis > BrakesInCarMisc > RearMasterCyl"], " mm", 1),
    i("bias", "Ripartizione dei freni", MISC, &["Chassis > BrakesInCarMisc > BrakePressureBias"], "%", 1),
    i("fuel", "Benzina", MISC, &["Chassis > BrakesInCarMisc > FuelLevel"], " L", 0),
    w("gears", "Rapporti", MISC, &["Chassis > BrakesInCarMisc > GearStack"], &["Extra Short", "Short", "Medium", "Long", "Extra Long"]),
    i("fspr", "Barre di torsione anteriori", FW, &["Chassis > LeftFront > TorsionBarOD", "Chassis > RightFront > TorsionBarOD"], " mm", 2),
    i("fpre", "Precarico delle barre di torsione", FW, &["Chassis > LeftFront > TorsionBarPreload", "Chassis > RightFront > TorsionBarPreload"], " giri", 3),
    i("fcomp", "Compressione anteriore", FW, &["Chassis > LeftFront > CompDamping", "Chassis > RightFront > CompDamping"], " clic", 0),
    i("freb", "Estensione anteriore", FW, &["Chassis > LeftFront > RbdDamping", "Chassis > RightFront > RbdDamping"], " clic", 0),
    i("lfcam", "Campanatura anteriore, sinistra", FW, &["Chassis > LeftFront > Camber"], "°", 1),
    i("rfcam", "Campanatura anteriore, destra", FW, &["Chassis > RightFront > Camber"], "°", 1),
    i("ftoe", "Convergenza anteriore", FW, &["Chassis > LeftFront > ToeIn", "Chassis > RightFront > ToeIn"], " mm", 1),
    i("rsprp", "Appoggio delle molle posteriori", RW, &["Chassis > LeftRear > SpringPerchOffset", "Chassis > RightRear > SpringPerchOffset"], " mm", 1),
    i("rspr", "Molle posteriori", RW, &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], " N/mm", 0),
    i("rcomp", "Compressione posteriore", RW, &["Chassis > LeftRear > CompDamping", "Chassis > RightRear > CompDamping"], " clic", 0),
    i("rreb", "Estensione posteriore", RW, &["Chassis > LeftRear > RbdDamping", "Chassis > RightRear > RbdDamping"], " clic", 0),
    i("rcam", "Campanatura posteriore", RW, &["Chassis > LeftRear > Camber", "Chassis > RightRear > Camber"], "°", 1),
    i("rtoe", "Convergenza posteriore", RW, &["Chassis > LeftRear > ToeIn", "Chassis > RightRear > ToeIn"], " mm", 1),
    i("third", "Molla centrale posteriore", REAR, &["Chassis > Rear > ThirdSpring"], " N/mm", 0),
    i("thirdp", "Appoggio della molla centrale posteriore", REAR, &["Chassis > Rear > ThirdPerchOffset"], " mm", 1),
    i("rpush", "Puntone posteriore", REAR, &["Chassis > Rear > PRodLengthOffset"], " mm", 1),
    w("rarbsize", "Barra posteriore, misura", REAR, &["Chassis > Rear > ArbSize"], &["Disconnected", "Soft", "Medium", "Stiff"]),
    h("rarb", "Barra posteriore, braccio", REAR, &["Chassis > Rear > ArbArmLength"], How::Position),
    h("ramps", "Rampe", DIFF, &["Chassis > Differential > RampAngles"], How::Ramps),
    i("faces", "Facce di attrito", DIFF, &["Chassis > Differential > ClutchFrictionFaces"], "", 0),
    i("diff", "Precarico", DIFF, &["Chassis > Differential > Preload"], " Nm", 0),
];

const GEARS: &str = "Chassis, Gears/Differential";
/// Ferrari 296 GT3: destra e sinistra insieme, il manuale le vuole uguali. «Low» e «High friction» e i rapporti IMSA vengono dal manuale,
/// non ancora visti in un setup. Nomi dal garage di dicembre 2026; della misura delle barre si sono viste «Large» e «Small». Fuori: gomme da asciutto o bagnato, luci, pagina del cruscotto e i valori calcolati
const FERRARI_ITEMS: [Item; 35] = [
    i("cold", "Pressione iniziale, tutte", AERO, &["TiresAero > LeftFront > StartingPressure", "TiresAero > RightFront > StartingPressure", "TiresAero > LeftRear > StartingPressure", "TiresAero > RightRear > StartingPressure"], " kPa", 0),
    i("farb", "Barra anteriore", FBL, &["Chassis > FrontBrakesLights > ArbBlades"], "°", 0),
    w("farbsize", "Barra anteriore, misura", FBL, &["Chassis > FrontBrakesLights > ArbOptions"], &["Small", "Medium", "Large"]),
    i("ftoe", "Convergenza anteriore, totale", FBL, &["Chassis > FrontBrakesLights > TotalToeIn"], " mm", 1),
    i("fcyl", "Pompa freno anteriore", FBL, &["Chassis > FrontBrakesLights > FrontMasterCyl"], " mm", 1),
    i("rcyl", "Pompa freno posteriore", FBL, &["Chassis > FrontBrakesLights > RearMasterCyl"], " mm", 1),
    w("pads", "Pastiglie dei freni", FBL, &["Chassis > FrontBrakesLights > BrakePads"], &["Low friction", "Medium friction", "High friction"]),
    i("bias", "Ripartizione dei freni", ICA, &["Chassis > InCarAdjustments > BrakePressureBias"], "%", 1),
    i("abs", "ABS", ICA, &["Chassis > InCarAdjustments > AbsSetting"], "", 0),
    i("tc", "Controllo di trazione", ICA, &["Chassis > InCarAdjustments > TcSetting"], "", 0),
    i("gas", "Forma del gas", ICA, &["Chassis > InCarAdjustments > ThrottleShapeSetting"], "", 0),
    i("frh", "Altezza anteriore", FW, &["Chassis > LeftFront > RideHeight", "Chassis > RightFront > RideHeight"], " mm", 1),
    i("fbump", "Spazio dai tamponi, davanti", FW, &["Chassis > LeftFront > BumpRubberGap", "Chassis > RightFront > BumpRubberGap"], " mm", 0),
    i("fspr", "Molle anteriori", FW, &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], " N/mm", 0),
    i("fcam", "Campanatura anteriore", FW, &["Chassis > LeftFront > Camber", "Chassis > RightFront > Camber"], "°", 1),
    i("rrh", "Altezza posteriore", RW, &["Chassis > LeftRear > RideHeight", "Chassis > RightRear > RideHeight"], " mm", 1),
    i("rbump", "Spazio dai tamponi, dietro", RW, &["Chassis > LeftRear > BumpRubberGap", "Chassis > RightRear > BumpRubberGap"], " mm", 0),
    i("rspr", "Molle posteriori", RW, &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], " N/mm", 0),
    i("rcam", "Campanatura posteriore", RW, &["Chassis > LeftRear > Camber", "Chassis > RightRear > Camber"], "°", 1),
    i("rtoe", "Convergenza posteriore", RW, &["Chassis > LeftRear > ToeIn", "Chassis > RightRear > ToeIn"], " mm", 1),
    i("fuel", "Benzina", REAR, &["Chassis > Rear > FuelLevel"], " L", 0),
    i("rarb", "Barra posteriore", REAR, &["Chassis > Rear > ArbBlades"], "°", 0),
    w("rarbsize", "Barra posteriore, misura", REAR, &["Chassis > Rear > ArbOptions"], &["Small", "Medium", "Large"]),
    i("rw", "Ala posteriore", REAR, &["Chassis > Rear > RearWingAngle"], "°", 0),
    w("gears", "Rapporti", GEARS, &["Chassis > GearsDifferential > GearStack"], &["IMSA Short", "FIA", "IMSA Daytona"]),
    i("faces", "Facce di attrito", GEARS, &["Chassis > GearsDifferential > FrictionFaces"], "", 0),
    i("diff", "Precarico del differenziale", GEARS, &["Chassis > GearsDifferential > DiffPreload"], " Nm", 0),
    i("flc", "Anteriori, compressione lenta", DAMP, &["Dampers > FrontDampers > LowSpeedCompressionDamping"], " clic", 0),
    i("fcomp", "Anteriori, compressione veloce", DAMP, &["Dampers > FrontDampers > HighSpeedCompressionDamping"], " clic", 0),
    i("freb", "Anteriori, estensione lenta", DAMP, &["Dampers > FrontDampers > LowSpeedReboundDamping"], " clic", 0),
    i("fhr", "Anteriori, estensione veloce", DAMP, &["Dampers > FrontDampers > HighSpeedReboundDamping"], " clic", 0),
    i("rlc", "Posteriori, compressione lenta", DAMP, &["Dampers > RearDampers > LowSpeedCompressionDamping"], " clic", 0),
    i("rcomp", "Posteriori, compressione veloce", DAMP, &["Dampers > RearDampers > HighSpeedCompressionDamping"], " clic", 0),
    i("rreb", "Posteriori, estensione lenta", DAMP, &["Dampers > RearDampers > LowSpeedReboundDamping"], " clic", 0),
    i("rhr", "Posteriori, estensione veloce", DAMP, &["Dampers > RearDampers > HighSpeedReboundDamping"], " clic", 0),
];

const FBL: &str = "Chassis, Front/Brakes/Lights";
const ICA: &str = "Chassis, In-Car Adjustments";
/// nomi dal garage di dicembre 2026. L'altezza dello splitter viene da sola dalle altezze; dei rapporti si è visto solo «FIA»
const PORSCHE_ITEMS: [Item; 33] = [
    i("cold", "Pressione iniziale, tutte", AERO, &["TiresAero > LeftFront > StartingPressure", "TiresAero > RightFront > StartingPressure", "TiresAero > LeftRear > StartingPressure", "TiresAero > RightRear > StartingPressure"], " kPa", 0),
    i("farb", "Barra anteriore", FBL, &["Chassis > FrontBrakesLights > ArbSetting"], "", 0),
    i("fcyl", "Pompa freno anteriore", FBL, &["Chassis > FrontBrakesLights > FrontMasterCyl"], " mm", 1),
    i("rcyl", "Pompa freno posteriore", FBL, &["Chassis > FrontBrakesLights > RearMasterCyl"], " mm", 1),
    w("pads", "Pastiglie dei freni", FBL, &["Chassis > FrontBrakesLights > BrakePads"], &["Low friction", "Medium friction", "High friction"]),
    i("fuel", "Benzina", FBL, &["Chassis > FrontBrakesLights > FuelLevel"], " L", 0),
    i("bias", "Ripartizione dei freni", ICA, &["Chassis > InCarAdjustments > BrakePressureBias"], "%", 1),
    i("abs", "ABS", ICA, &["Chassis > InCarAdjustments > AbsSetting"], "", 0),
    i("tc", "Controllo di trazione", ICA, &["Chassis > InCarAdjustments > TcSetting"], "", 0),
    i("gas", "Forma del gas", ICA, &["Chassis > InCarAdjustments > ThrottleShapeSetting"], "", 0),
    i("fbump", "Spazio dai tamponi, davanti", FW, &["Chassis > LeftFront > BumpRubberGap", "Chassis > RightFront > BumpRubberGap"], " mm", 0),
    i("frh", "Altezza anteriore", FW, &["Chassis > LeftFront > RideHeight", "Chassis > RightFront > RideHeight"], " mm", 1),
    i("fspr", "Molle anteriori", FW, &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], " N/mm", 0),
    i("fcam", "Campanatura anteriore", FW, &["Chassis > LeftFront > Camber", "Chassis > RightFront > Camber"], "°", 1),
    i("ftoe", "Convergenza anteriore, per ruota", FW, &["Chassis > LeftFront > ToeIn", "Chassis > RightFront > ToeIn"], " mm", 1),
    i("rbump", "Spazio dai tamponi, dietro", RW, &["Chassis > LeftRear > BumpRubberGap", "Chassis > RightRear > BumpRubberGap"], " mm", 0),
    i("rrh", "Altezza posteriore", RW, &["Chassis > LeftRear > RideHeight", "Chassis > RightRear > RideHeight"], " mm", 1),
    i("rspr", "Molle posteriori", RW, &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], " N/mm", 0),
    i("rcam", "Campanatura posteriore", RW, &["Chassis > LeftRear > Camber", "Chassis > RightRear > Camber"], "°", 1),
    i("rtoe", "Convergenza posteriore, per ruota", RW, &["Chassis > LeftRear > ToeIn", "Chassis > RightRear > ToeIn"], " mm", 1),
    i("rarb", "Barra posteriore", REAR, &["Chassis > Rear > RarbSetting"], "", 0),
    i("rw", "Ala posteriore", REAR, &["Chassis > Rear > WingSetting"], "°", 1),
    w("gears", "Rapporti", GEARS, &["Chassis > GearsDifferential > GearStack"], &["IMSA Short", "FIA", "IMSA Daytona", "Short", "Daytona"]),
    i("faces", "Facce di attrito", GEARS, &["Chassis > GearsDifferential > FrictionFaces"], "", 0),
    i("diff", "Precarico del differenziale", GEARS, &["Chassis > GearsDifferential > DiffPreload"], " Nm", 0),
    i("flc", "Anteriori, compressione lenta", DAMP, &["Dampers > FrontDampers > LowSpeedCompressionDamping"], " clic", 0),
    i("fcomp", "Anteriori, compressione veloce", DAMP, &["Dampers > FrontDampers > HighSpeedCompressionDamping"], " clic", 0),
    i("freb", "Anteriori, estensione lenta", DAMP, &["Dampers > FrontDampers > LowSpeedReboundDamping"], " clic", 0),
    i("fhr", "Anteriori, estensione veloce", DAMP, &["Dampers > FrontDampers > HighSpeedReboundDamping"], " clic", 0),
    i("rlc", "Posteriori, compressione lenta", DAMP, &["Dampers > RearDampers > LowSpeedCompressionDamping"], " clic", 0),
    i("rcomp", "Posteriori, compressione veloce", DAMP, &["Dampers > RearDampers > HighSpeedCompressionDamping"], " clic", 0),
    i("rreb", "Posteriori, estensione lenta", DAMP, &["Dampers > RearDampers > LowSpeedReboundDamping"], " clic", 0),
    i("rhr", "Posteriori, estensione veloce", DAMP, &["Dampers > RearDampers > HighSpeedReboundDamping"], " clic", 0),
];

/// nomi da due setup veri di dicembre 2026. Il servosterzo è un gusto di chi guida e non c'è
const TEMERARIO_ITEMS: [Item; 33] = [
    i("cold", "Pressione iniziale, tutte", AERO, &["TiresAero > LeftFront > StartingPressure", "TiresAero > RightFront > StartingPressure", "TiresAero > LeftRear > StartingPressure", "TiresAero > RightRear > StartingPressure"], " kPa", 0),
    i("farb", "Barra anteriore", FBL, &["Chassis > FrontBrakesLights > ArbBlades"], "", 0),
    i("fcyl", "Pompa freno anteriore", FBL, &["Chassis > FrontBrakesLights > FrontMasterCyl"], " mm", 1),
    i("rcyl", "Pompa freno posteriore", FBL, &["Chassis > FrontBrakesLights > RearMasterCyl"], " mm", 1),
    w("pads", "Pastiglie dei freni", FBL, &["Chassis > FrontBrakesLights > BrakePads"], &["Low friction", "Medium friction", "High friction"]),
    i("bias", "Ripartizione dei freni", ICA, &["Chassis > InCarAdjustments > BrakePressureBias"], "%", 1),
    i("abs", "ABS", ICA, &["Chassis > InCarAdjustments > AbsSetting"], "", 0),
    i("tc", "Controllo di trazione", ICA, &["Chassis > InCarAdjustments > TcSetting"], "", 0),
    i("gas", "Forma del gas", ICA, &["Chassis > InCarAdjustments > ThrottleShapeSetting"], "", 0),
    i("fbump", "Spazio dai tamponi, davanti", FW, &["Chassis > LeftFront > BumpRubberGap", "Chassis > RightFront > BumpRubberGap"], " mm", 0),
    i("frh", "Altezza anteriore", FW, &["Chassis > LeftFront > RideHeight", "Chassis > RightFront > RideHeight"], " mm", 1),
    i("fspr", "Molle anteriori", FW, &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], " N/mm", 0),
    i("fcam", "Campanatura anteriore", FW, &["Chassis > LeftFront > Camber", "Chassis > RightFront > Camber"], "°", 1),
    i("ftoe", "Convergenza anteriore, per ruota", FW, &["Chassis > LeftFront > ToeIn", "Chassis > RightFront > ToeIn"], " mm", 1),
    i("rbump", "Spazio dai tamponi, dietro", RW, &["Chassis > LeftRear > BumpRubberGap", "Chassis > RightRear > BumpRubberGap"], " mm", 0),
    i("rrh", "Altezza posteriore", RW, &["Chassis > LeftRear > RideHeight", "Chassis > RightRear > RideHeight"], " mm", 1),
    i("rspr", "Molle posteriori", RW, &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], " N/mm", 0),
    i("rcam", "Campanatura posteriore", RW, &["Chassis > LeftRear > Camber", "Chassis > RightRear > Camber"], "°", 1),
    i("rtoe", "Convergenza posteriore, per ruota", RW, &["Chassis > LeftRear > ToeIn", "Chassis > RightRear > ToeIn"], " mm", 1),
    i("fuel", "Benzina", REAR, &["Chassis > Rear > FuelLevel"], " L", 0),
    i("rarb", "Barra posteriore", REAR, &["Chassis > Rear > ArbBlades"], "", 0),
    i("rw", "Ala posteriore", REAR, &["Chassis > Rear > RearWingAngle"], "°", 0),
    w("gears", "Rapporti", GEARS, &["Chassis > GearsDifferential > GearStack"], &["IMSA Short", "FIA", "IMSA Daytona", "Short", "Daytona"]),
    i("faces", "Facce di attrito", GEARS, &["Chassis > GearsDifferential > FrictionFaces"], "", 0),
    i("diff", "Precarico del differenziale", GEARS, &["Chassis > GearsDifferential > DiffPreload"], " Nm", 0),
    i("flc", "Anteriori, compressione lenta", DAMP, &["Dampers > FrontDampers > LowSpeedCompressionDamping"], " clic", 0),
    i("fcomp", "Anteriori, compressione veloce", DAMP, &["Dampers > FrontDampers > HighSpeedCompressionDamping"], " clic", 0),
    i("freb", "Anteriori, estensione lenta", DAMP, &["Dampers > FrontDampers > LowSpeedReboundDamping"], " clic", 0),
    i("fhr", "Anteriori, estensione veloce", DAMP, &["Dampers > FrontDampers > HighSpeedReboundDamping"], " clic", 0),
    i("rlc", "Posteriori, compressione lenta", DAMP, &["Dampers > RearDampers > LowSpeedCompressionDamping"], " clic", 0),
    i("rcomp", "Posteriori, compressione veloce", DAMP, &["Dampers > RearDampers > HighSpeedCompressionDamping"], " clic", 0),
    i("rreb", "Posteriori, estensione lenta", DAMP, &["Dampers > RearDampers > LowSpeedReboundDamping"], " clic", 0),
    i("rhr", "Posteriori, estensione veloce", DAMP, &["Dampers > RearDampers > HighSpeedReboundDamping"], " clic", 0),
];

macro_rules! dampers {
    (axles $end:literal $long:literal $short:literal) => {
        &[concat!("Dampers > ", $end, "Dampers > ", $long, "Damping")]
    };
    (wheels $end:literal $long:literal $short:literal) => {
        &[concat!("Dampers > Left", $end, " > ", $short, "Damping"), concat!("Dampers > Right", $end, " > ", $short, "Damping")]
    };
}
/// Le GT3 con il garage di dicembre 2026: cambiano i nomi delle pagine e le voci tra parentesi quadre, il resto è uguale per tutte
macro_rules! gt3_items {
    ($page:expr, $front:literal, $farb:expr, [$($gas:expr)?], $rarb:expr, $rw:expr, [$($gears:expr)?], $dpage:expr, $diff:literal, $faces:literal, $damp:ident) => {
        &[
            i("cold", "Pressione iniziale, tutte", AERO, &["TiresAero > LeftFront > StartingPressure", "TiresAero > RightFront > StartingPressure", "TiresAero > LeftRear > StartingPressure", "TiresAero > RightRear > StartingPressure"], " kPa", 0),
            $farb,
            i("ftoe", "Convergenza anteriore, totale", $page, &[concat!("Chassis > ", $front, " > TotalToeIn")], " mm", 1),
            i("fcyl", "Pompa freno anteriore", $page, &[concat!("Chassis > ", $front, " > FrontMasterCyl")], " mm", 1),
            i("rcyl", "Pompa freno posteriore", $page, &[concat!("Chassis > ", $front, " > RearMasterCyl")], " mm", 1),
            w("pads", "Pastiglie dei freni", $page, &[concat!("Chassis > ", $front, " > BrakePads")], &["Low friction", "Medium friction", "High friction"]),
            i("bias", "Ripartizione dei freni", ICA, &["Chassis > InCarAdjustments > BrakePressureBias"], "%", 1),
            i("abs", "ABS", ICA, &["Chassis > InCarAdjustments > AbsSetting"], "", 0),
            i("tc", "Controllo di trazione", ICA, &["Chassis > InCarAdjustments > TcSetting"], "", 0),
            $($gas,)?
            i("frh", "Altezza anteriore", FW, &["Chassis > LeftFront > RideHeight", "Chassis > RightFront > RideHeight"], " mm", 1),
            i("fbump", "Spazio dai tamponi, davanti", FW, &["Chassis > LeftFront > BumpRubberGap", "Chassis > RightFront > BumpRubberGap"], " mm", 0),
            i("fspr", "Molle anteriori", FW, &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], " N/mm", 0),
            i("fcam", "Campanatura anteriore", FW, &["Chassis > LeftFront > Camber", "Chassis > RightFront > Camber"], "°", 1),
            i("rrh", "Altezza posteriore", RW, &["Chassis > LeftRear > RideHeight", "Chassis > RightRear > RideHeight"], " mm", 1),
            i("rbump", "Spazio dai tamponi, dietro", RW, &["Chassis > LeftRear > BumpRubberGap", "Chassis > RightRear > BumpRubberGap"], " mm", 0),
            i("rspr", "Molle posteriori", RW, &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], " N/mm", 0),
            i("rcam", "Campanatura posteriore", RW, &["Chassis > LeftRear > Camber", "Chassis > RightRear > Camber"], "°", 1),
            i("rtoe", "Convergenza posteriore", RW, &["Chassis > LeftRear > ToeIn", "Chassis > RightRear > ToeIn"], " mm", 1),
            i("fuel", "Benzina", REAR, &["Chassis > Rear > FuelLevel"], " L", 0),
            $rarb,
            $rw,
            $($gears,)?
            i("faces", "Facce di attrito", $dpage, &[concat!("Chassis > ", $diff, " > ", $faces)], "", 0),
            i("diff", "Precarico del differenziale", $dpage, &[concat!("Chassis > ", $diff, " > DiffPreload")], " Nm", 0),
            i("flc", "Anteriori, compressione lenta", DAMP, dampers!($damp "Front" "LowSpeedCompression" "LsComp"), " clic", 0),
            i("fcomp", "Anteriori, compressione veloce", DAMP, dampers!($damp "Front" "HighSpeedCompression" "HsComp"), " clic", 0),
            i("freb", "Anteriori, estensione lenta", DAMP, dampers!($damp "Front" "LowSpeedRebound" "LsRbd"), " clic", 0),
            i("fhr", "Anteriori, estensione veloce", DAMP, dampers!($damp "Front" "HighSpeedRebound" "HsRbd"), " clic", 0),
            i("rlc", "Posteriori, compressione lenta", DAMP, dampers!($damp "Rear" "LowSpeedCompression" "LsComp"), " clic", 0),
            i("rcomp", "Posteriori, compressione veloce", DAMP, dampers!($damp "Rear" "HighSpeedCompression" "HsComp"), " clic", 0),
            i("rreb", "Posteriori, estensione lenta", DAMP, dampers!($damp "Rear" "LowSpeedRebound" "LsRbd"), " clic", 0),
            i("rhr", "Posteriori, estensione veloce", DAMP, dampers!($damp "Rear" "HighSpeedRebound" "HsRbd"), " clic", 0),
        ]
    };
}
const FB: &str = "Chassis, Front/Brakes";
const G_GEARS: Item = w("gears", "Rapporti", GEARS, &["Chassis > GearsDifferential > GearStack"], &["IMSA Short", "FIA", "IMSA Daytona", "Short", "Daytona"]);
const G_GAS: Item = i("gas", "Forma del gas", ICA, &["Chassis > InCarAdjustments > ThrottleShapeSetting"], "", 0);
const BMW_ITEMS: &[Item] = gt3_items!(FB, "FrontBrakes", i("farb", "Barra anteriore", FB, &["Chassis > FrontBrakes > ArbBlades"], "", 0), [], i("rarb", "Barra posteriore", REAR, &["Chassis > Rear > ArbBlades"], "", 0), i("rw", "Ala posteriore", REAR, &["Chassis > Rear > WingAngle"], "°", 0), [G_GEARS], GEARS, "GearsDifferential", "FrictionFaces", axles);
const MERCEDES_ITEMS: &[Item] = gt3_items!(
    FBL, "FrontBrakesLights", w("farb", "Barra anteriore", FBL, &["Chassis > FrontBrakesLights > ArbSetting"], &["D1", "D2", "D3", "D4", "D5", "D6"]), [], w("rarb", "Barra posteriore", REAR, &["Chassis > Rear > RarbRate"], &["D1", "D2", "D3", "D4", "D5", "D6", "D7"]), i("rw", "Ala posteriore", REAR, &["Chassis > Rear > WingAngle"], "°", 0), [], DIFF, "Differential", "DiffFrictionFaces", wheels
);
const MUSTANG_ITEMS: &[Item] = gt3_items!(FBL, "FrontBrakesLights", i("farb", "Barra anteriore", FBL, &["Chassis > FrontBrakesLights > ArbBlades"], "", 0), [G_GAS], i("rarb", "Barra posteriore", REAR, &["Chassis > Rear > RarbBlades"], "", 0), i("rw", "Ala posteriore", REAR, &["Chassis > Rear > RearWingAngle"], "°", 1), [G_GEARS], GEARS, "GearsDifferential", "FrictionFaces", axles);
const MCLAREN_ITEMS: &[Item] = gt3_items!(FBL, "FrontBrakesLights", i("farb", "Barra anteriore", FBL, &["Chassis > FrontBrakesLights > ArbBlades"], "", 0), [G_GAS], i("rarb", "Barra posteriore", REAR, &["Chassis > Rear > ArbBlades"], "", 0), i("rw", "Ala posteriore", REAR, &["Chassis > Rear > RearWingAngle"], "°", 1), [], DIFF, "Differential", "FrictionFaces", axles);
const ACURA_ITEMS: &[Item] = gt3_items!(FB, "FrontBrakes", i("farb", "Barra anteriore", FB, &["Chassis > FrontBrakes > ArbBlades"], "", 0), [], i("rarb", "Barra posteriore", REAR, &["Chassis > Rear > ArbBlades"], "", 0), i("rw", "Ala posteriore", REAR, &["Chassis > Rear > RearWingAngle"], "°", 0), [G_GEARS], GEARS, "GearsDifferential", "FrictionFaces", axles);
/// GTP: garage del 31/12/2026. Il calcolatore aerodinamico e la modalità dell'ibrido non sono assetto: restano fuori
const P963_ITEMS: &[Item] = &[
    i("cold", "Pressione iniziale, tutte", "Tires & Aero", &["TiresAero > LeftFront > StartingPressure", "TiresAero > RightFront > StartingPressure", "TiresAero > LeftRearTire > StartingPressure", "TiresAero > RightRearTire > StartingPressure"], " kPa", 0),
    i("rw", "Ala posteriore", "Tires & Aero", &["TiresAero > AeroSettings > RearWingAngle"], "°", 0),
    i("heave", "Molla centrale anteriore", "Chassis, Front", &["Chassis > Front > HeaveSpring"], " N/mm", 0),
    i("heavep", "Appoggio della molla centrale anteriore", "Chassis, Front", &["Chassis > Front > HeavePerchOffset"], " mm", 1),
    i("roll", "Molla di rollio anteriore", "Chassis, Front", &["Chassis > Front > RollSpring"], " N/mm", 0),
    i("rollp", "Appoggio della molla di rollio", "Chassis, Front", &["Chassis > Front > RollPerchOffset"], " mm", 1),
    w("farbset", "Barra anteriore", "Chassis, Front", &["Chassis > Front > ArbSetting"], &["Disconnected", "Connected"]),
    i("farb", "Barra anteriore, regolazione", "Chassis, Front", &["Chassis > Front > ArbAdj"], "", 0),
    i("ftoe", "Convergenza anteriore", "Chassis, Front", &["Chassis > Front > ToeIn"], " mm", 1),
    i("push", "Puntone anteriore", "Chassis, Front", &["Chassis > Front > PushrodLengthOffset"], " mm", 1),
    i("fcam", "Campanatura anteriore", "Chassis, Left Front e Right Front", &["Chassis > LeftFront > Camber", "Chassis > RightFront > Camber"], "°", 1),
    i("rspr", "Molle posteriori", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], " N/mm", 0),
    i("rperch", "Appoggio delle molle posteriori", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > SpringPerchOffset", "Chassis > RightRear > SpringPerchOffset"], " mm", 1),
    i("rcam", "Campanatura posteriore", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > Camber", "Chassis > RightRear > Camber"], "°", 1),
    i("rtoe", "Convergenza posteriore", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > ToeIn", "Chassis > RightRear > ToeIn"], " mm", 1),
    i("third", "Molla centrale posteriore", "Chassis, Rear", &["Chassis > Rear > ThirdSpring"], " N/mm", 0),
    i("thirdp", "Appoggio della molla centrale posteriore", "Chassis, Rear", &["Chassis > Rear > ThirdPerchOffset"], " mm", 1),
    w("rarbsize", "Barra posteriore, misura", "Chassis, Rear", &["Chassis > Rear > ArbSize"], crate::consiglio::SIZES),
    i("rarb", "Barra posteriore, regolazione", "Chassis, Rear", &["Chassis > Rear > ArbAdj"], "", 0),
    i("rpush", "Puntone posteriore", "Chassis, Rear", &["Chassis > Rear > PushrodLengthOffset"], " mm", 1),
    i("flc", "Ammortizzatore centrale davanti, compressione lenta", "Dampers, Front Heave", &["Dampers > FrontHeave > LsCompDamping"], " clic", 0),
    i("fcomp", "Ammortizzatore centrale davanti, compressione veloce", "Dampers, Front Heave", &["Dampers > FrontHeave > HsCompDamping"], " clic", 0),
    i("freb", "Ammortizzatore centrale davanti, estensione lenta", "Dampers, Front Heave", &["Dampers > FrontHeave > LsRbdDamping"], " clic", 0),
    i("fhr", "Ammortizzatore centrale davanti, estensione veloce", "Dampers, Front Heave", &["Dampers > FrontHeave > HsRbdDamping"], " clic", 0),
    i("rolls", "Ammortizzatore di rollio, lento", "Dampers, Front Roll", &["Dampers > FrontRoll > LsDamping"], " clic", 0),
    i("rollh", "Ammortizzatore di rollio, veloce", "Dampers, Front Roll", &["Dampers > FrontRoll > HsDamping"], " clic", 0),
    i("rollslope", "Ammortizzatore di rollio, pendenza", "Dampers, Front Roll", &["Dampers > FrontRoll > HsDampSlope"], " clic", 0),
    i("rlc", "Ammortizzatori posteriori, compressione lenta", "Dampers, Left Rear e Right Rear", &["Dampers > LeftRear > LsCompDamping", "Dampers > RightRear > LsCompDamping"], " clic", 0),
    i("rcomp", "Ammortizzatori posteriori, compressione veloce", "Dampers, Left Rear e Right Rear", &["Dampers > LeftRear > HsCompDamping", "Dampers > RightRear > HsCompDamping"], " clic", 0),
    i("rslope", "Ammortizzatori posteriori, pendenza della compressione veloce", "Dampers, Left Rear e Right Rear", &["Dampers > LeftRear > HsCompDampSlope", "Dampers > RightRear > HsCompDampSlope"], " clic", 0),
    i("rreb", "Ammortizzatori posteriori, estensione lenta", "Dampers, Left Rear e Right Rear", &["Dampers > LeftRear > LsRbdDamping", "Dampers > RightRear > LsRbdDamping"], " clic", 0),
    i("rhr", "Ammortizzatori posteriori, estensione veloce", "Dampers, Left Rear e Right Rear", &["Dampers > LeftRear > HsRbdDamping", "Dampers > RightRear > HsRbdDamping"], " clic", 0),
    i("tlc", "Ammortizzatore centrale dietro, compressione lenta", "Dampers, Rear 3rd", &["Dampers > Rear3Rd > LsCompDamping"], " clic", 0),
    i("tcomp", "Ammortizzatore centrale dietro, compressione veloce", "Dampers, Rear 3rd", &["Dampers > Rear3Rd > HsCompDamping"], " clic", 0),
    i("treb", "Ammortizzatore centrale dietro, estensione lenta", "Dampers, Rear 3rd", &["Dampers > Rear3Rd > LsRbdDamping"], " clic", 0),
    i("thr", "Ammortizzatore centrale dietro, estensione veloce", "Dampers, Rear 3rd", &["Dampers > Rear3Rd > HsRbdDamping"], " clic", 0),
    w("pads", "Pastiglie dei freni", "Brakes/Drive Unit, Brake Spec", &["BrakesDriveUnit > BrakeSpec > PadCompound"], &["Low", "Medium", "High"]),
    i("fcyl", "Pompa freno anteriore", "Brakes/Drive Unit, Brake Spec", &["BrakesDriveUnit > BrakeSpec > FrontMasterCyl"], " mm", 1),
    i("rcyl", "Pompa freno posteriore", "Brakes/Drive Unit, Brake Spec", &["BrakesDriveUnit > BrakeSpec > RearMasterCyl"], " mm", 1),
    i("bias", "Ripartizione dei freni", "Brakes/Drive Unit, Brake Spec", &["BrakesDriveUnit > BrakeSpec > BrakePressureBias"], "%", 2),
    i("btarget", "Correzione della ripartizione (Target)", "Brakes/Drive Unit, Brake Spec", &["BrakesDriveUnit > BrakeSpec > BrakeBiasTarget"], "", 0),
    i("bmig", "Migrazione della ripartizione", "Brakes/Drive Unit, Brake Spec", &["BrakesDriveUnit > BrakeSpec > BrakeBiasMigration"], "", 0),
    i("fuel", "Benzina", "Brakes/Drive Unit, Fuel", &["BrakesDriveUnit > Fuel > FuelLevel"], " L", 0),
    i("tcg", "Controllo di trazione, Gain", "Brakes/Drive Unit, Traction Control", &["BrakesDriveUnit > TractionControl > TractionControlGain"], "", 0),
    i("tcs", "Controllo di trazione, Slip", "Brakes/Drive Unit, Traction Control", &["BrakesDriveUnit > TractionControl > TractionControlSlip"], "", 0),
    w("gears", "Rapporti", "Brakes/Drive Unit, Gear Ratios", &["BrakesDriveUnit > GearRatios > GearStack"], &["Short", "Long"]),
    h("ramps", "Rampe del differenziale", "Brakes/Drive Unit, Rear Diff Spec", &["BrakesDriveUnit > RearDiffSpec > CoastDriveRampAngles"], How::Slash),
    i("faces", "Dischi di attrito", "Brakes/Drive Unit, Rear Diff Spec", &["BrakesDriveUnit > RearDiffSpec > ClutchFrictionPlates"], "", 0),
    i("diff", "Precarico del differenziale", "Brakes/Drive Unit, Rear Diff Spec", &["BrakesDriveUnit > RearDiffSpec > Preload"], " Nm", 0),
];
const HYBRID_ITEMS: &[Item] = &[
    i("cold", "Pressione iniziale, tutte", "Tires & Aero", &["TiresAero > LeftFront > StartingPressure", "TiresAero > RightFront > StartingPressure", "TiresAero > LeftRearTire > StartingPressure", "TiresAero > RightRearTire > StartingPressure"], " kPa", 0),
    i("rw", "Ala posteriore", "Tires & Aero", &["TiresAero > AeroSettings > RearWingAngle"], "°", 0),
    i("heave", "Molla centrale anteriore", "Chassis, Front", &["Chassis > Front > HeaveSpring"], " N/mm", 0),
    i("heavep", "Appoggio della molla centrale anteriore", "Chassis, Front", &["Chassis > Front > HeavePerchOffset"], " mm", 1),
    w("farbsize", "Barra anteriore, misura", "Chassis, Front", &["Chassis > Front > ArbSize"], crate::consiglio::SIZES),
    i("farb", "Barra anteriore, lame", "Chassis, Front", &["Chassis > Front > ArbBlades"], "", 0),
    i("ftoe", "Convergenza anteriore", "Chassis, Front", &["Chassis > Front > ToeIn"], " mm", 1),
    i("push", "Puntone anteriore", "Chassis, Front", &["Chassis > Front > PushrodLengthOffset"], " mm", 1),
    i("fturns", "Giri delle barre di torsione anteriori", "Chassis, Left Front e Right Front", &["Chassis > LeftFront > TorsionBarTurns", "Chassis > RightFront > TorsionBarTurns"], " giri", 3),
    i("fspr", "Barre di torsione anteriori", "Chassis, Left Front e Right Front", &["Chassis > LeftFront > TorsionBarOD", "Chassis > RightFront > TorsionBarOD"], " mm", 2),
    i("flc", "Ammortizzatori anteriori, compressione lenta", "Chassis, Left Front e Right Front", &["Chassis > LeftFront > LsCompDamping", "Chassis > RightFront > LsCompDamping"], " clic", 0),
    i("fcomp", "Ammortizzatori anteriori, compressione veloce", "Chassis, Left Front e Right Front", &["Chassis > LeftFront > HsCompDamping", "Chassis > RightFront > HsCompDamping"], " clic", 0),
    i("fslope", "Ammortizzatori anteriori, pendenza della compressione veloce", "Chassis, Left Front e Right Front", &["Chassis > LeftFront > HsCompDampSlope", "Chassis > RightFront > HsCompDampSlope"], " clic", 0),
    i("freb", "Ammortizzatori anteriori, estensione lenta", "Chassis, Left Front e Right Front", &["Chassis > LeftFront > LsRbdDamping", "Chassis > RightFront > LsRbdDamping"], " clic", 0),
    i("fhr", "Ammortizzatori anteriori, estensione veloce", "Chassis, Left Front e Right Front", &["Chassis > LeftFront > HsRbdDamping", "Chassis > RightFront > HsRbdDamping"], " clic", 0),
    i("fcam", "Campanatura anteriore", "Chassis, Left Front e Right Front", &["Chassis > LeftFront > Camber", "Chassis > RightFront > Camber"], "°", 1),
    i("rspr", "Molle posteriori", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], " N/mm", 0),
    i("rperch", "Appoggio delle molle posteriori", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > SpringPerchOffset", "Chassis > RightRear > SpringPerchOffset"], " mm", 1),
    i("rlc", "Ammortizzatori posteriori, compressione lenta", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > LsCompDamping", "Chassis > RightRear > LsCompDamping"], " clic", 0),
    i("rcomp", "Ammortizzatori posteriori, compressione veloce", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > HsCompDamping", "Chassis > RightRear > HsCompDamping"], " clic", 0),
    i("rslope", "Ammortizzatori posteriori, pendenza della compressione veloce", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > HsCompDampSlope", "Chassis > RightRear > HsCompDampSlope"], " clic", 0),
    i("rreb", "Ammortizzatori posteriori, estensione lenta", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > LsRbdDamping", "Chassis > RightRear > LsRbdDamping"], " clic", 0),
    i("rhr", "Ammortizzatori posteriori, estensione veloce", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > HsRbdDamping", "Chassis > RightRear > HsRbdDamping"], " clic", 0),
    i("rcam", "Campanatura posteriore", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > Camber", "Chassis > RightRear > Camber"], "°", 1),
    i("rtoe", "Convergenza posteriore", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > ToeIn", "Chassis > RightRear > ToeIn"], " mm", 1),
    i("third", "Molla centrale posteriore", "Chassis, Rear", &["Chassis > Rear > ThirdSpring"], " N/mm", 0),
    i("thirdp", "Appoggio della molla centrale posteriore", "Chassis, Rear", &["Chassis > Rear > ThirdPerchOffset"], " mm", 1),
    w("rarbsize", "Barra posteriore, misura", "Chassis, Rear", &["Chassis > Rear > ArbSize"], crate::consiglio::SIZES),
    i("rarb", "Barra posteriore, lame", "Chassis, Rear", &["Chassis > Rear > ArbBlades"], "", 0),
    i("rpush", "Puntone posteriore", "Chassis, Rear", &["Chassis > Rear > PushrodLengthOffset"], " mm", 1),
    w("pads", "Pastiglie dei freni", "Brakes/Drive Unit, Brake Spec", &["BrakesDriveUnit > BrakeSpec > PadCompound"], &["Low", "Medium", "High"]),
    i("fcyl", "Pompa freno anteriore", "Brakes/Drive Unit, Brake Spec", &["BrakesDriveUnit > BrakeSpec > FrontMasterCyl"], " mm", 1),
    i("rcyl", "Pompa freno posteriore", "Brakes/Drive Unit, Brake Spec", &["BrakesDriveUnit > BrakeSpec > RearMasterCyl"], " mm", 1),
    i("bias", "Ripartizione dei freni", "Brakes/Drive Unit, Brake Spec", &["BrakesDriveUnit > BrakeSpec > BrakePressureBias"], "%", 2),
    i("btarget", "Correzione della ripartizione (Target)", "Brakes/Drive Unit, Brake Spec", &["BrakesDriveUnit > BrakeSpec > BrakeBiasTarget"], "", 0),
    i("bmig", "Migrazione della ripartizione", "Brakes/Drive Unit, Brake Spec", &["BrakesDriveUnit > BrakeSpec > BrakeBiasMigration"], "", 0),
    i("fuel", "Benzina", "Brakes/Drive Unit, Fuel", &["BrakesDriveUnit > Fuel > FuelLevel"], " L", 0),
    i("tcg", "Controllo di trazione, Gain", "Brakes/Drive Unit, Traction Control", &["BrakesDriveUnit > TractionControl > TractionControlGain"], "", 0),
    i("tcs", "Controllo di trazione, Slip", "Brakes/Drive Unit, Traction Control", &["BrakesDriveUnit > TractionControl > TractionControlSlip"], "", 0),
    w("gears", "Rapporti", "Brakes/Drive Unit, Gear Ratios", &["BrakesDriveUnit > GearRatios > GearStack"], &["Short", "Long"]),
    h("ramps", "Rampe del differenziale", "Brakes/Drive Unit, Rear Diff Spec", &["BrakesDriveUnit > RearDiffSpec > CoastDriveRampAngles"], How::Slash),
    i("faces", "Dischi di attrito", "Brakes/Drive Unit, Rear Diff Spec", &["BrakesDriveUnit > RearDiffSpec > ClutchFrictionPlates"], "", 0),
    i("diff", "Precarico del differenziale", "Brakes/Drive Unit, Rear Diff Spec", &["BrakesDriveUnit > RearDiffSpec > Preload"], " Nm", 0),
];
const F499_ITEMS: &[Item] = &[
    i("cold", "Pressione iniziale, tutte", "Tires & Aero", &["TiresAero > LeftFront > StartingPressure", "TiresAero > RightFront > StartingPressure", "TiresAero > LeftRearTire > StartingPressure", "TiresAero > RightRearTire > StartingPressure"], " kPa", 0),
    i("rw", "Ala posteriore", "Tires & Aero", &["TiresAero > AeroSettings > RearWingAngle"], "°", 0),
    i("heave", "Molla centrale anteriore", "Chassis, Front", &["Chassis > Front > HeaveSpring"], "", 0),
    i("heavep", "Appoggio della molla centrale anteriore", "Chassis, Front", &["Chassis > Front > HeavePerchOffset"], " mm", 1),
    w("farbsize", "Barra anteriore, misura", "Chassis, Front", &["Chassis > Front > ArbSize"], crate::consiglio::LETTERS),
    i("farb", "Barra anteriore, lame", "Chassis, Front", &["Chassis > Front > ArbBlades"], "", 0),
    i("push", "Puntone anteriore", "Chassis, Front", &["Chassis > Front > PushrodLengthDelta"], " mm", 1),
    i("ftoe", "Convergenza anteriore", "Chassis, Front", &["Chassis > Front > ToeIn"], " mm", 1),
    i("fturns", "Giri delle barre di torsione anteriori", "Chassis, Left Front e Right Front", &["Chassis > LeftFront > TorsionBarTurns", "Chassis > RightFront > TorsionBarTurns"], " giri", 3),
    i("fspr", "Barre di torsione anteriori", "Chassis, Left Front e Right Front", &["Chassis > LeftFront > TorsionBarOD", "Chassis > RightFront > TorsionBarOD"], "", 0),
    i("fcam", "Campanatura anteriore", "Chassis, Left Front e Right Front", &["Chassis > LeftFront > Camber", "Chassis > RightFront > Camber"], "°", 1),
    i("rturns", "Giri delle barre di torsione posteriori", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > TorsionBarTurns", "Chassis > RightRear > TorsionBarTurns"], " giri", 3),
    i("rspr", "Barre di torsione posteriori", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > TorsionBarOD", "Chassis > RightRear > TorsionBarOD"], "", 0),
    i("rcam", "Campanatura posteriore", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > Camber", "Chassis > RightRear > Camber"], "°", 1),
    i("rtoe", "Convergenza posteriore", "Chassis, Left Rear e Right Rear", &["Chassis > LeftRear > ToeIn", "Chassis > RightRear > ToeIn"], " mm", 1),
    i("third", "Molla centrale posteriore", "Chassis, Rear", &["Chassis > Rear > HeaveSpring"], "", 0),
    i("thirdp", "Appoggio della molla centrale posteriore", "Chassis, Rear", &["Chassis > Rear > HeavePerchOffset"], " mm", 1),
    w("rarbsize", "Barra posteriore, misura", "Chassis, Rear", &["Chassis > Rear > ArbSize"], crate::consiglio::LETTERS),
    i("rarb", "Barra posteriore, lame", "Chassis, Rear", &["Chassis > Rear > ArbBlades"], "", 0),
    i("rpush", "Puntone posteriore", "Chassis, Rear", &["Chassis > Rear > PushrodLengthDelta"], " mm", 1),
    i("flc", "Anteriori, compressione lenta", "Dampers", &["Dampers > LeftFrontDamper > LsCompDamping", "Dampers > RightFrontDamper > LsCompDamping"], " clic", 0),
    i("fcomp", "Anteriori, compressione veloce", "Dampers", &["Dampers > LeftFrontDamper > HsCompDamping", "Dampers > RightFrontDamper > HsCompDamping"], " clic", 0),
    i("fslope", "Anteriori, pendenza della compressione veloce", "Dampers", &["Dampers > LeftFrontDamper > HsCompDampSlope", "Dampers > RightFrontDamper > HsCompDampSlope"], " clic", 0),
    i("freb", "Anteriori, estensione lenta", "Dampers", &["Dampers > LeftFrontDamper > LsRbdDamping", "Dampers > RightFrontDamper > LsRbdDamping"], " clic", 0),
    i("fhr", "Anteriori, estensione veloce", "Dampers", &["Dampers > LeftFrontDamper > HsRbdDamping", "Dampers > RightFrontDamper > HsRbdDamping"], " clic", 0),
    i("rlc", "Posteriori, compressione lenta", "Dampers", &["Dampers > LeftRearDamper > LsCompDamping", "Dampers > RightRearDamper > LsCompDamping"], " clic", 0),
    i("rcomp", "Posteriori, compressione veloce", "Dampers", &["Dampers > LeftRearDamper > HsCompDamping", "Dampers > RightRearDamper > HsCompDamping"], " clic", 0),
    i("rslope", "Posteriori, pendenza della compressione veloce", "Dampers", &["Dampers > LeftRearDamper > HsCompDampSlope", "Dampers > RightRearDamper > HsCompDampSlope"], " clic", 0),
    i("rreb", "Posteriori, estensione lenta", "Dampers", &["Dampers > LeftRearDamper > LsRbdDamping", "Dampers > RightRearDamper > LsRbdDamping"], " clic", 0),
    i("rhr", "Posteriori, estensione veloce", "Dampers", &["Dampers > LeftRearDamper > HsRbdDamping", "Dampers > RightRearDamper > HsRbdDamping"], " clic", 0),
    w("pads", "Pastiglie dei freni", "Systems, Brake Spec", &["Systems > BrakeSpec > PadCompound"], &["Low", "Medium", "High"]),
    i("fcyl", "Pompa freno anteriore", "Systems, Brake Spec", &["Systems > BrakeSpec > FrontMasterCyl"], " mm", 1),
    i("rcyl", "Pompa freno posteriore", "Systems, Brake Spec", &["Systems > BrakeSpec > RearMasterCyl"], " mm", 1),
    i("bias", "Ripartizione dei freni", "Systems, Brake Spec", &["Systems > BrakeSpec > BrakePressureBias"], "%", 2),
    i("bmig", "Migrazione della ripartizione", "Systems, Brake Spec", &["Systems > BrakeSpec > BiasMigration"], "", 0),
    i("bmigg", "Forza della migrazione", "Systems, Brake Spec", &["Systems > BrakeSpec > BiasMigrationGain"], "", 2),
    i("fuel", "Benzina", "Systems, Fuel", &["Systems > Fuel > FuelLevel"], " L", 0),
    i("tcg", "Controllo di trazione, Gain", "Systems, Traction Control", &["Systems > TractionControl > TractionControlGain"], "", 0),
    i("tcs", "Controllo di trazione, Slip", "Systems, Traction Control", &["Systems > TractionControl > TractionControlSlip"], "", 0),
    w("gears", "Rapporti", "Systems, Gear Ratios", &["Systems > GearRatios > GearStack"], &["Short", "Long"]),
    i("fdiff", "Precarico del differenziale anteriore", "Systems, Front Diff Spec", &["Systems > FrontDiffSpec > Preload"], " Nm", 0),
    w("ramps", "Rampe del differenziale", "Systems, Rear Diff Spec", &["Systems > RearDiffSpec > CoastDriveRampOptions"], &["Less Locking", "More Locking"]),
    i("faces", "Dischi di attrito", "Systems, Rear Diff Spec", &["Systems > RearDiffSpec > ClutchFrictionPlates"], "", 0),
    i("diff", "Precarico del differenziale", "Systems, Rear Diff Spec", &["Systems > RearDiffSpec > Preload"], " Nm", 0),
];
/// le GT3 dove l'ala si muove di un grado: «sicura» ne aggiunge uno, la base più scarica calcolata ne toglie due
fn by_wing(car: i64) -> bool {
    matches!(car, FERRARI | TEMERARIO | BMW | MERCEDES | MUSTANG | MCLAREN | ACURA)
}

fn items(car: i64) -> &'static [Item] {
    match car {
        F4 => &ITEMS,
        LIGIER => &LIGIER_ITEMS,
        SFL => &SFL_ITEMS,
        FERRARI => &FERRARI_ITEMS,
        PORSCHE => &PORSCHE_ITEMS,
        TEMERARIO => &TEMERARIO_ITEMS,
        BMW => BMW_ITEMS,
        MERCEDES => MERCEDES_ITEMS,
        MUSTANG => MUSTANG_ITEMS,
        MCLAREN => MCLAREN_ITEMS,
        ACURA => ACURA_ITEMS,
        P963 => P963_ITEMS,
        HYBRID => HYBRID_ITEMS,
        F499 => F499_ITEMS,
        _ => &[],
    }
}
/// Per quest'auto la scheda c'è?
pub fn knows(car: i64) -> bool {
    !items(car).is_empty()
}
/// archivi salvati prima della Ligier
fn f4() -> i64 {
    F4
}

/// dopo tanto tempo iRacing può averlo aggiornato
const OLD: u64 = 120 * 86_400;
/// i setup liberi di oggi non sono ancora «quelli della pista»: la scheda non deve inseguire quello che si sta provando
const FRESH: u64 = 12 * 3600;
/// giri puliti per ogni base
const NEED: usize = crate::confronto::NEED;

impl Item {
    fn read(&self, v: &Values) -> Option<f64> {
        let x = v.get(self.keys[0])?;
        match self.how {
            How::Num => {}
            How::Words(w) => return word_at(w, x).map(|k| k as f64),
            How::Blades => return pair(x),
            How::Position => return position(x),
            How::Ramps | How::Slash => {
                let (a, b) = x.split_once('/')?;
                return Some(num(a)? * 1000.0 + num(b)?);
            }
        }
        let unit = self.unit.trim();
        // i numeri valgono solo nelle unità della scheda (con quelle inglesi sarebbero altri); clic e gradi cambiano parola con la lingua
        let one = |k: &&str| v.get(*k).filter(|x| !matches!(unit, "kPa" | "mm" | "N/mm" | "L" | "Nm") || x.trim().ends_with(unit)).and_then(|x| num(x));
        let mut it = self.keys.iter().map(one);
        let first = it.next()??;
        // a destra e a sinistra diversi: la scheda non sa scriverlo
        it.all(|x| x == Some(first)).then_some(first)
    }
    fn show(&self, x: f64) -> String {
        let k = x.round().max(0.0) as usize;
        match self.how {
            How::Num => {}
            How::Words(w) => return w.get(k).unwrap_or(&"").to_string(),
            How::Blades => return format!("{}-{}", blades(x).0, blades(x).1),
            How::Position => return format!("Position {k}"),
            How::Slash => return format!("{}/{}", k / 1000, k % 1000),
            How::Ramps => return format!("{} coast/{} drive", k / 1000, k % 1000),
        }
        let x = if x.abs() < 1e-6 { 0.0 } else { x };
        format!("{x:.*}{}", self.dec, self.unit).replace('.', ",").replace('-', "−")
    }
    fn same(&self, a: f64, b: f64) -> bool {
        // le altezze si muovono di un decimo o due da sole (benzina, molle)
        if matches!(self.id, "frh" | "rrh") {
            return (a - b).abs() < 0.25;
        }
        (a - b).abs() < if self.dec == 0 { 0.5 } else { 0.6 * 0.1f64.powi(self.dec as i32) }
    }
}

/// None = non è un setup di quest'auto che la scheda sa scrivere
pub fn sheet_of(car: i64, v: &Values) -> Option<Sheet> {
    items(car).iter().map(|i| Some((i.id.to_string(), i.read(v)?))).collect::<Option<Sheet>>().filter(|s| !s.is_empty())
}
/// Di quale auto è questo setup, anche se un valore non si legge (per esempio destra e sinistra diverse)
pub fn car_of(v: &Values) -> Option<i64> {
    CARS.into_iter().find(|c| items(*c).iter().all(|i| v.contains_key(i.keys[0])))
}
/// Quante voci ha la scheda
pub fn count(car: i64) -> usize {
    items(car).len()
}
#[cfg(test)]
pub fn sheet(v: &Values) -> Option<Sheet> {
    sheet_of(F4, v)
}

/// Quante voci sono diverse. Benzina, freni, ABS e controllo di trazione si cambiano a ogni uscita: non contano
pub fn apart_of(car: i64, a: &Sheet, b: &Sheet) -> usize {
    items(car).iter().filter(|i| !matches!(i.id, "fuel" | "bias" | "tc" | "abs" | "tcg" | "tcs" | "btarget" | "bmig" | "bmigg")).filter(|i| !matches!((a.get(i.id), b.get(i.id)), (Some(x), Some(y)) if i.same(*x, *y))).count()
}
pub fn same_of(car: i64, a: &Sheet, b: &Sheet) -> bool {
    apart_of(car, a, b) == 0
}
/// Stesso valore, per questa voce
pub fn near(car: i64, id: &str, a: f64, b: f64) -> bool {
    item(car, id).is_some_and(|i| i.same(a, b))
}
/// Ci sono tutte le voci (la benzina non si condivide)
pub fn whole(car: i64, s: &Sheet) -> bool {
    knows(car) && items(car).iter().all(|i| i.id == "fuel" || s.get(i.id).is_some_and(|x| x.is_finite()))
}
/// «Ala posteriore da 10° a 8°»
pub fn change(car: i64, id: &str, from: f64, to: f64) -> Option<String> {
    item(car, id).map(|i| format!("{} da {} a {}", i.name, i.show(from), i.show(to)))
}
/// L'aerodinamica in breve, per scegliere una pista dall'elenco
fn wings(car: i64, v: &Sheet) -> String {
    let ids: &[&str] = match car {
        LIGIER => &["dive", "rw"],
        PORSCHE | P963 | HYBRID | F499 => &["rw"],
        c if by_wing(c) => &["rw"],
        _ => &["fw", "rw"],
    };
    ids.iter().map(|id| item(car, id).map(|i| i.show(v[*id])).unwrap_or_default()).collect::<Vec<_>>().join(", ")
}

/// Un setup usato su una pista
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Base {
    #[serde(default = "f4")]
    pub car: i64,
    pub track: i64,
    pub name: String,
    pub fixed: bool,
    /// preso dai riassunti delle uscite: non dicono se il setup era fisso o libero
    pub unsure: bool,
    /// uscite in cui si è visto, e l'ultima
    pub n: u32,
    pub at: u64,
    /// scelto dopo la prova delle due basi
    pub won: bool,
    pub v: Sheet,
    /// giri puliti contati dal vivo
    pub laps: u32,
}

impl Base {
    fn title(&self) -> String {
        format!("Il {} di {}", if self.fixed { "setup fisso" } else { "tuo setup" }, self.name)
    }
    fn kind(&self) -> &'static str {
        match (self.unsure, self.fixed) {
            (true, _) => "setup usato",
            (_, true) => "setup fisso",
            _ => "setup libero",
        }
    }
}

/// Le due basi di una pista nuova
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Two {
    v: [Sheet; 2],
    from: [String; 2],
    pick: usize,
}
const NAMES: [&str; 2] = ["Più carico", "Più scarico"];
/// da dove viene una base, quando non è una pista
const HERE: &str = "\u{1}adesso";
const MADE: &str = "\u{1}calcolata";
fn like(from: &str) -> String {
    match from {
        HERE => "quello montato adesso".into(),
        MADE => "calcolata e mai provata".into(),
        t => format!("come a {t}"),
    }
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Plan {
    #[serde(default = "f4")]
    car: i64,
    track: i64,
    at: u64,
    v: Sheet,
    title: String,
    why: String,
    /// l'ha scelto il pilota: non si rifà da solo il giorno dopo
    chosen: bool,
    /// "race" | "qual" | "safe"
    variant: String,
    laps: u32,
    /// modifiche tenute, con il perché
    over: Sheet,
    two: Option<Two>,
    /// S6: setup condiviso da un compagno (il suo id)
    mate: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Shelf {
    bases: Vec<Base>,
    /// file di telemetria letti fin qui (data dell'ultimo)
    pub seen: u64,
    /// lo stesso per la Ligier, arrivata dopo: i file già letti per la F4 si riguardano solo per lei
    pub seen_ligier: u64,
    pub seen_sfl: u64,
    /// le auto arrivate dopo
    pub seen_more: BTreeMap<i64, u64>,
    plan: Option<Plan>,
}

/// Cosa c'è adesso
pub struct Now<'a> {
    pub car: i64,
    pub track: i64,
    pub name: &'a str,
    pub values: &'a Values,
    pub at: u64,
    /// litri a giro su questa pista
    pub per_lap: Option<f32>,
    /// modifica del consiglio montata adesso
    pub trying: Option<&'a str>,
}

impl Shelf {
    /// Fin dove sono stati letti i file di telemetria per quest'auto
    /// Il garage di un'auto è cambiato: le schede salvate con le voci di prima non si leggono più
    pub fn tidy(&mut self) {
        self.bases.retain(|b| whole(b.car, &b.v));
        if self.plan.as_ref().is_some_and(|p| !whole(p.car, &p.v)) {
            self.plan = None;
        }
    }
    pub fn seen(&self, car: i64) -> u64 {
        match car {
            F4 => self.seen,
            LIGIER => self.seen_ligier,
            SFL => self.seen_sfl,
            // col segno meno: la 0.82–0.84 scorreva i file delle GT3 senza leggere il garage nuovo, si riguardano una volta
            _ => self.seen_more.get(&-car).copied().unwrap_or(0),
        }
    }
    pub fn saw(&mut self, car: i64, at: u64) {
        let x = match car {
            F4 => &mut self.seen,
            LIGIER => &mut self.seen_ligier,
            SFL => &mut self.seen_sfl,
            _ => self.seen_more.entry(-car).or_default(),
        };
        *x = at.max(*x);
    }
    pub fn learn(&mut self, car: i64, track: i64, name: &str, fixed: bool, at: u64, values: &Values) -> bool {
        let Some(v) = sheet_of(car, values).filter(|_| track > 0) else { return false };
        if fixed {
            // adesso si sa che era fisso: la copia presa dai riassunti non serve più
            self.bases.retain(|b| !(b.unsure && b.car == car && b.track == track && same_of(car, &b.v, &v)));
        }
        if let Some(b) = self.bases.iter_mut().find(|b| b.car == car && b.track == track && b.fixed == fixed && same_of(car, &b.v, &v)) {
            b.unsure = false;
            // la stessa uscita si vede dal vivo e poi nel file: conta una volta
            if at.abs_diff(b.at) > 3 * 3600 {
                b.n += 1;
            }
            if at > b.at {
                (b.at, b.v) = (at, v);
            }
            return true;
        }
        self.bases.push(Base { car, track, name: name.into(), fixed, unsure: false, n: 1, at, won: false, v, laps: 0 });
        self.trim(car, track);
        true
    }
    /// di ogni pista restano le ultime sei
    fn trim(&mut self, car: i64, track: i64) {
        let mut ats: Vec<(bool, u64)> = self.bases.iter().filter(|b| b.car == car && b.track == track).map(|b| (b.won, b.at)).collect();
        ats.sort();
        for cut in ats.iter().take(ats.len().saturating_sub(6)) {
            self.bases.retain(|b| b.car != car || b.track != track || (b.won, b.at) != *cut);
        }
    }

    /// Tutte tranne la F4: i setup nei riassunti delle uscite, che restano anche quando i file di telemetria non ci sono più.
    /// Quelli già in archivio non si toccano. true = ne ha aggiunti
    pub fn learn_runs(&mut self, runs: &[Diag]) -> bool {
        let mut new: Vec<Base> = vec![];
        for d in runs.iter().filter(|d| d.car_id != F4 && d.track_id > 0) {
            let Some(v) = sheet_of(d.car_id, &d.values) else { continue };
            let hit = |b: &Base| b.car == d.car_id && b.track == d.track_id && same_of(d.car_id, &b.v, &v);
            if self.bases.iter().any(hit) {
                continue;
            }
            let at = d.at.max(0) as u64;
            match new.iter_mut().find(|b| hit(b)) {
                Some(b) => {
                    b.n += 1;
                    if at > b.at {
                        (b.at, b.v) = (at, v);
                    }
                }
                // nei file del 2025 iRacing perdeva le lettere accentate di Interlagos
                None => new.push(Base { car: d.car_id, track: d.track_id, name: d.track.trim().replace("Aut dromo Jos  Carlos", "Autódromo José Carlos"), unsure: true, n: 1, at, v, ..Default::default() }),
            }
        }
        // solo se c'è posto: se no a ogni avvio si aggiungerebbero e toglierebbero sempre gli stessi
        new.sort_by_key(|b| std::cmp::Reverse(b.at));
        let was = self.bases.len();
        for b in new {
            if self.bases.iter().filter(|x| x.car == b.car && x.track == b.track).count() < 6 {
                self.bases.push(b);
            }
        }
        self.bases.len() > was
    }

    /// Un giro pulito con questo setup
    pub fn lap(&mut self, car: i64, track: i64, values: &Values) {
        let Some(v) = sheet_of(car, values) else { return };
        if let Some(b) = self.bases.iter_mut().find(|b| b.car == car && b.track == track && !b.fixed && same_of(car, &b.v, &v)) {
            b.laps += 1;
        }
    }
    pub fn laps(&self, car: i64, track: i64, v: &Sheet) -> u32 {
        self.bases.iter().find(|b| b.car == car && b.track == track && !b.fixed && same_of(car, &b.v, v)).map_or(0, |b| b.laps)
    }
    /// È un setup fisso di iRacing: ce l'hanno già tutti
    pub fn stock(&self, car: i64, v: &Sheet) -> bool {
        self.bases.iter().any(|b| b.car == car && b.fixed && same_of(car, &b.v, v))
    }

    /// S6 · Parte dal setup di un compagno. La benzina non arriva: resta quella che c'è
    pub fn from_mate(&mut self, m: &crate::condivisi::Mate, n: &Now) {
        let mut v = m.sheet.clone();
        let fuel = sheet_of(n.car, n.values).and_then(|s| s.get("fuel").copied()).or_else(|| self.bases.iter().filter(|b| b.car == n.car).max_by_key(|b| b.at).and_then(|b| b.v.get("fuel").copied()));
        v.insert("fuel".into(), fuel.unwrap_or(15.0));
        let why = "L'ha condiviso con il team. Provalo: ogni pilota guida in modo diverso.".into();
        self.plan = Some(Plan { car: n.car, track: n.track, at: n.at, chosen: true, v, title: format!("Il setup di {}", m.name), why, variant: "race".into(), laps: 3, mate: m.id.clone(), ..Default::default() });
    }
    /// Il mio (scheda, o quello montato) e quello del compagno: solo le righe diverse. None = è già lui, o è uguale
    pub fn versus(&self, m: &crate::condivisi::Mate, n: &Now) -> Option<Value> {
        let plan = self.plan.as_ref().filter(|p| p.car == n.car && p.track == n.track);
        if plan.is_some_and(|p| p.mate == m.id) {
            return None;
        }
        let Some(mine) = plan.map(|p| p.source(p.two.as_ref().map(|t| t.pick)).clone().into_iter().chain(p.over.clone()).collect::<Sheet>()).or_else(|| sheet_of(n.car, n.values)) else {
            return Some(json!({ "rows": [], "same": 0 }));
        };
        let rows: Vec<[String; 3]> = items(n.car).iter().filter(|i| i.id != "fuel" && !i.same(mine[i.id], m.sheet[i.id])).map(|i| [i.name.to_string(), i.show(mine[i.id]), i.show(m.sheet[i.id])]).collect();
        (!rows.is_empty()).then(|| json!({ "same": count(n.car) - 1 - rows.len(), "rows": rows }))
    }

    /// La base di una pista già fatta: prima quella vinta, poi il setup libero più usato, poi quello fisso più recente
    fn base(&self, car: i64, track: i64, at: u64) -> Option<&Base> {
        let mine = |b: &&Base| b.car == car && b.track == track && (b.fixed || b.won || at.saturating_sub(b.at) > FRESH);
        self.bases.iter().filter(mine).max_by_key(|b| (b.won, !b.fixed, if b.fixed { 0 } else { b.n }, b.at))
    }

    /// Pista nuova: due basi, ognuna con il nome di dove viene
    fn pair(&self, n: &Now) -> Option<[(Sheet, String); 2]> {
        // un setup per pista, così una pista con tante uscite non pesa di più
        let mut one: Vec<&Base> = vec![];
        for b in self.bases.iter().filter(|b| b.car == n.car) {
            match one.iter_mut().find(|x| x.track == b.track) {
                Some(x) if (b.won, b.at) > (x.won, x.at) => *x = b,
                Some(_) => {}
                None => one.push(b),
            }
        }
        // tipico = ha più valori in comune con gli altri del gruppo: un setup insolito non fa da base
        let typical = |g: Vec<&Base>| -> Option<(Sheet, String)> {
            let votes = |b: &Base| g.iter().map(|x| items(n.car).iter().filter(|i| i.id != "fuel" && i.same(x.v[i.id], b.v[i.id])).count()).sum::<usize>();
            g.iter().max_by_key(|b| (votes(b), b.at)).map(|b| (b.v.clone(), b.name.clone()))
        };
        if n.car == LIGIER {
            return pair_ligier(&one, typical, n.values);
        }
        if n.car == SFL {
            // prima il pacchetto, poi i gradi dietro: nei 7 setup veri l'ordine è lo stesso del carico calcolato da iRacing.
            // Il più tipico della metà più carica e quello della metà più scarica: gli estremi sono di piste particolari
            let load = |v: &Sheet| v["pack"] * 100.0 + v["rw"] + v["beam"];
            one.sort_by(|a, b| load(&b.v).total_cmp(&load(&a.v)));
            let mut lo = one.split_off(one.len().div_ceil(2));
            // con almeno tre piste per parte la più carica e la più scarica di tutte restano fuori
            if one.len() > 2 {
                one.remove(0);
            }
            if lo.len() > 2 {
                lo.pop();
            }
            let (hi, lo) = (typical(one)?, typical(lo)?);
            return (load(&hi.0) >= load(&lo.0) + 2.0).then_some([hi, lo]);
        }
        // il più tipico tra i più carichi, e il più tipico tra quelli con circa metà ala
        let rw = |b: &Base| b.v.get("rw").copied().unwrap_or(0.0);
        let top = one.iter().map(|b| rw(b)).fold(0.0, f64::max);
        let hi = typical(one.iter().copied().filter(|b| rw(b) >= top - 0.5).collect());
        let lo = one.iter().filter(|b| rw(b) <= top - 2.0).map(|b| (rw(b) - top / 2.0).abs()).min_by(f64::total_cmp).and_then(|gap| typical(one.iter().copied().filter(|b| rw(b) <= top - 2.0 && (rw(b) - top / 2.0).abs() <= gap + 1.0).collect()));
        if by_wing(n.car) {
            // finché si conosce un solo setup, «più scarico» è lo stesso con due gradi di ala in meno
            let hi = hi.or_else(|| Some((sheet_of(n.car, n.values)?, HERE.into())))?;
            let lo = lo.unwrap_or_else(|| {
                let mut v = hi.0.clone();
                v.entry("rw".into()).and_modify(|x| *x -= 2.0);
                (v, MADE.into())
            });
            return Some([hi, lo]);
        }
        Some([hi?, lo?])
    }

    /// Prepara la scheda della pista. true = è cambiata
    pub fn ensure(&mut self, car: i64, track: i64, at: u64, tries: &[Try]) -> bool {
        let old = self.plan.as_ref().filter(|p| p.car == car && p.track == track);
        if old.is_some_and(|p| p.chosen || at.saturating_sub(p.at) < FRESH) || track == 0 {
            return false;
        }
        let (variant, laps) = old.map(|p| (p.variant.clone(), p.laps)).unwrap_or_default();
        let Some(b) = self.base(car, track, at).cloned() else {
            return self.plan.take().is_some();
        };
        let mut p = of_base(&b, track, at);
        if !variant.is_empty() {
            (p.variant, p.laps) = (variant, laps);
        }
        // le prove finite dopo l'ultima volta che si è visto quel setup
        for t in tries.iter().filter(|t| t.car == car && t.track == track && t.at > b.at) {
            let Some(i) = item(car, &t.adj) else { continue };
            let x = p.over.get(i.id).or(p.v.get(i.id)).copied().unwrap_or(f64::NAN);
            if t.result == "yes" && i.same(x, t.from) {
                p.over.insert(i.id.into(), t.to);
            }
        }
        self.plan = Some(p);
        true
    }

    /// Una modifica del consiglio tenuta: entra nella scheda
    pub fn keep(&mut self, car: i64, track: i64, adj: &str, to: f64) {
        if let (Some(p), Some(i)) = (self.plan.as_mut().filter(|p| p.car == car && p.track == track), item(car, adj)) {
            p.over.insert(i.id.into(), to);
        }
    }

    fn mine(&mut self, n: &Now) -> Option<&mut Plan> {
        self.plan.as_mut().filter(|p| p.car == n.car && p.track == n.track)
    }

    /// I tasti della scheda
    pub fn set(&mut self, key: &str, value: &str, n: &Now) {
        let k: usize = value.parse().unwrap_or(0);
        match key {
            "variant" if ["race", "qual", "safe"].contains(&value) => {
                if let Some(p) = self.mine(n) {
                    p.variant = value.into();
                }
            }
            "laps" => {
                if let Some(p) = self.mine(n) {
                    p.laps = k.clamp(1, 10) as u32;
                }
            }
            "two" if k < 2 => {
                let Some([a, b]) = self.pair(n) else { return };
                let two = Two { v: [a.0, b.0], from: [a.1, b.1], pick: k };
                self.plan = Some(Plan { car: n.car, track: n.track, at: n.at, chosen: true, variant: "race".into(), laps: 3, two: Some(two), ..Default::default() });
            }
            "swap" => {
                if let Some(t) = self.mine(n).and_then(|p| p.two.as_mut()) {
                    t.pick = 1 - t.pick;
                }
            }
            "win" if k < 2 => {
                let Some(p) = self.mine(n) else { return };
                let Some(t) = p.two.take() else { return };
                p.v = t.v[k].clone();
                p.title = if t.from[k].starts_with('\u{1}') { NAMES[k].into() } else { format!("{}, {}", NAMES[k], like(&t.from[k])) };
                p.why = "L'hai scelto dopo la prova delle due basi.".into();
                let (v, over) = (p.v.clone(), p.over.clone());
                let v: Sheet = v.into_iter().chain(over).collect();
                self.bases.iter_mut().filter(|b| b.car == n.car && b.track == n.track).for_each(|b| b.won = false);
                match self.bases.iter_mut().find(|b| b.car == n.car && b.track == n.track && !b.fixed && same_of(n.car, &b.v, &v)) {
                    Some(b) => b.won = true,
                    None => self.bases.push(Base { car: n.car, track: n.track, name: n.name.into(), fixed: false, unsure: false, n: 1, at: n.at, won: true, v, laps: 0 }),
                }
            }
            "now" => {
                let Some(v) = sheet_of(n.car, n.values) else { return };
                self.plan = Some(Plan { car: n.car, track: n.track, at: n.at, chosen: true, v, title: "Il setup che avevi montato".into(), why: "Se è quello di iRacing per questa pista, è un buon punto di partenza.".into(), variant: "race".into(), laps: 3, ..Default::default() });
            }
            "base" => {
                let Some(b) = self.bases.get(k).filter(|b| b.car == n.car).cloned() else { return };
                let mut p = of_base(&b, n.track, n.at);
                p.chosen = true;
                if b.track != n.track {
                    p.why = "È di un'altra pista: da provare.".into();
                }
                self.plan = Some(p);
            }
            "reset" => self.plan = None,
            _ => {}
        }
    }

    pub fn json(&self, n: &Now) -> Value {
        // setup di partenza tra cui scegliere, per nome
        // di ogni pista solo l'ultima versione di quello fisso
        let last = |b: &Base| !self.bases.iter().any(|x| x.car == b.car && x.fixed == b.fixed && x.name == b.name && (b.fixed || same_of(b.car, &x.v, &b.v)) && x.at > b.at);
        let mut others: Vec<(usize, String)> = self.bases.iter().enumerate().filter(|(_, b)| b.car == n.car && last(b)).map(|(k, b)| (k, format!("{}, {} ({})", b.name, b.kind(), wings(b.car, &b.v)))).collect();
        others.sort_by(|a, b| a.1.cmp(&b.1));
        let now = sheet_of(n.car, n.values);
        let (car, hint, safe) = match n.car {
            LIGIER => ("Ligier JS P320", "alette, ala dietro", "un gradino in meno di alette davanti"),
            SFL => ("Super Formula Lights", "flap davanti, flap dietro", "un grado in meno di flap davanti"),
            PORSCHE => ("Porsche 911 GT3 R (992)", "ala dietro", "uno scatto in meno di barra dietro"),
            P963 => ("Porsche 963", "ala dietro", "uno scatto in meno di barra dietro"),
            HYBRID => ("BMW M Hybrid V8", "ala dietro", "una lama in meno di barra dietro"),
            F499 => ("Ferrari 499P", "ala dietro", ""),
            c if by_wing(c) => {
                let name = match c {
                    FERRARI => "Ferrari 296 GT3",
                    BMW => "BMW M4 GT3 EVO",
                    MERCEDES => "Mercedes-AMG GT3 2020",
                    MUSTANG => "Ford Mustang GT3",
                    MCLAREN => "McLaren 720S GT3 EVO",
                    ACURA => "Acura NSX GT3 EVO 22",
                    _ => "Lamborghini Temerario GT3",
                };
                (name, "ala dietro", "un grado in più di ala dietro")
            }
            _ => ("FIA F4", "ala davanti, ala dietro", "meno ala davanti"),
        };
        let Some(p) = self.plan.as_ref().filter(|p| p.car == n.car && p.track == n.track) else {
            let two = self.pair(n).map(|[a, b]| diff(n.car, &a, &b));
            return json!({ "state": "pick", "two": two, "others": others, "read": now.is_some(), "hint": hint, "car": car });
        };
        let v = p.values(p.two.as_ref().map(|t| t.pick), n.per_lap);
        let mut pages: Vec<Value> = vec![];
        let (mut ok, mut tot) = (0, 0);
        for i in items(n.car) {
            let (x, base) = (v[i.id], p.source(p.two.as_ref().map(|t| t.pick))[i.id]);
            let got = now.as_ref().map(|s| s[i.id]);
            // in gara i litri dipendono dalla durata: si consigliano e basta
            let free = i.id == "fuel" && p.variant != "qual";
            let state = match got {
                None => "",
                _ if free => "free",
                Some(_) if n.trying == Some(i.id) => "try",
                Some(g) if i.same(g, x) => "ok",
                _ => "no",
            };
            if !free {
                tot += 1;
                ok += matches!(state, "ok" | "try") as usize;
            }
            let note = if state == "try" {
                format!("Modifica in prova: adesso {}.", i.show(got.unwrap_or(x)))
            } else if p.over.contains_key(i.id) {
                format!("Era {}. Modifica che hai tenuto.", i.show(base))
            } else if free {
                "Regolala sulla durata della gara.".into()
            } else if i.id == "fuel" {
                match n.per_lap {
                    Some(l) => format!("L'uscita e {} gir{} lanciat{}, a {} litri a giro.", p.laps, if p.laps == 1 { "o" } else { "i" }, if p.laps == 1 { "o" } else { "i" }, format!("{l:.1}").replace('.', ",")),
                    None => "Il consumo qui non lo conosco ancora: serve un'uscita con la telemetria accesa.".into(),
                }
            } else if i.id == "gears" && p.chosen {
                "Dipende dal rettilineo più lungo: scegli i più corti che nell'ultima marcia non arrivano al limitatore.".into()
            } else if !i.same(x, base) {
                format!("Nella versione da gara è {}.", i.show(base))
            } else {
                String::new()
            };
            let row = json!({ "name": i.name, "value": i.show(x), "state": state, "now": got.map(|g| i.show(g)), "note": note });
            match pages.last_mut().filter(|q| q["name"] == i.page) {
                Some(q) => q["rows"].as_array_mut().unwrap().push(row),
                None => pages.push(json!({ "name": i.page, "rows": [row] })),
            }
        }
        json!({
            "state": "sheet", "hint": hint, "safe": safe, "variant": p.variant, "laps": p.laps, "others": others, "read": now.is_some(), "pages": pages, "ok": ok, "tot": tot, "chosen": p.chosen,
            "title": match &p.two { Some(t) => format!("{}, {}", NAMES[t.pick], like(&t.from[t.pick])), None => p.title.clone() },
            "why": if p.two.is_some() { "Pista nuova: provi tutte e due le basi, poi il programma confronta i giri." } else { p.why.as_str() },
            "duel": p.two.as_ref().map(|t| {
                let runs = self.runs(n);
                json!({ "pick": t.pick, "names": NAMES, "laps": runs.as_ref().map(|r| [laps(&r[0]), laps(&r[1])]), "need": NEED, "cmp": runs.filter(|r| laps(&r[0]) >= NEED && laps(&r[1]) >= NEED).and_then(|r| crate::confronto::bases(&r[0], &r[1], NAMES)) })
            }),
        })
    }

    /// Per le prove: la pista che comincia così, e il suo setup come lo scriverebbe iRacing
    #[cfg(test)]
    pub fn track_of(&self, name: &str) -> i64 {
        self.bases.iter().find(|b| b.name.starts_with(name)).unwrap().track
    }
    #[cfg(test)]
    pub fn values_of(&self, name: &str) -> Values {
        let b = self.bases.iter().find(|b| b.name.starts_with(name)).unwrap();
        ITEMS.iter().flat_map(|i| i.keys.iter().map(|k| (k.to_string(), format!("{}{}", b.v[i.id], i.unit)))).collect()
    }

    /// Le uscite fatte con l'una e con l'altra base
    fn runs(&self, n: &Now) -> Option<[Vec<Diag>; 2]> {
        let p = self.plan.as_ref().filter(|p| p.car == n.car && p.track == n.track)?;
        p.two.as_ref()?;
        let all = crate::diagnosi::since(n.track, n.car, p.at as i64 - FRESH as i64);
        Some([0, 1].map(|k| {
            let v = p.values(Some(k), None);
            all.iter().filter(|d| sheet_of(n.car, &d.values).is_some_and(|s| same_of(n.car, &s, &v))).cloned().collect()
        }))
    }
}

fn laps(r: &[Diag]) -> usize {
    r.iter().map(|d| d.laps).sum()
}

fn item(car: i64, id: &str) -> Option<&'static Item> {
    items(car).iter().find(|i| i.id == id)
}

/// Ligier: i setup letti si somigliano tutti e nessuna voce da sola dice il carico. Uno è più scarico se nessuna delle quattro voci
/// è più alta e almeno una è più bassa. Se un setup così non c'è ancora, si calcola: alette un gradino sotto e gurney tolto
fn pair_ligier(one: &[&Base], typical: impl Fn(Vec<&Base>) -> Option<(Sheet, String)>, now: &Values) -> Option<[(Sheet, String); 2]> {
    let less = |a: &Sheet, b: &Sheet| LOAD.iter().all(|k| a[*k] < b[*k] + 0.05) && LOAD.iter().any(|k| a[*k] < b[*k] - 0.05);
    let top = one.iter().copied().filter(|b| !one.iter().any(|x| less(&b.v, &x.v))).collect();
    let hi = typical(top).or_else(|| Some((sheet_of(LIGIER, now)?, HERE.into())))?;
    let lo = typical(one.iter().copied().filter(|b| less(&b.v, &hi.0)).collect()).or_else(|| {
        let mut v = hi.0.clone();
        v.insert("dive".into(), (v["dive"] - 1.0).max(0.0));
        v.insert("gurney".into(), 0.0);
        less(&v, &hi.0).then(|| (v, MADE.into()))
    })?;
    Some([hi, lo])
}

fn of_base(b: &Base, track: i64, at: u64) -> Plan {
    let why = if b.won {
        "L'hai scelto dopo la prova delle due basi.".into()
    } else if b.unsure {
        format!("Quello con cui hai girato qui ({} uscit{}). Non so se era fisso o libero.", b.n, if b.n == 1 { "a" } else { "e" })
    } else if !b.fixed {
        format!("Il setup libero con cui hai girato di più qui ({} uscit{}).", b.n, if b.n == 1 { "a" } else { "e" })
    } else if at.saturating_sub(b.at) > OLD {
        "L'hai usato mesi fa nelle uscite a setup fisso: iRacing può averlo cambiato. Se puoi, confrontalo con quello nel garage.".into()
    } else {
        "È quello delle ultime uscite a setup fisso su questa pista.".to_string()
    };
    Plan { car: b.car, track, at, v: b.v.clone(), title: b.title(), why, variant: "race".into(), laps: 3, ..Default::default() }
}

impl Plan {
    fn source(&self, k: Option<usize>) -> &Sheet {
        match (&self.two, k) {
            (Some(t), Some(k)) => &t.v[k],
            _ => &self.v,
        }
    }
    /// I valori da mettere: base, versione scelta, modifiche tenute
    fn values(&self, k: Option<usize>, per_lap: Option<f32>) -> Sheet {
        let mut v = self.source(k).clone();
        match self.variant.as_str() {
            // dai box: un giro per uscire, quelli lanciati e mezzo di margine
            "qual" => {
                if let Some(l) = per_lap {
                    v.insert("fuel".into(), (l as f64 * (self.laps as f64 + 1.5)).ceil());
                }
            }
            // posteriore più fermo: le stesse regole del consiglio (consiglio.rs)
            "safe" => {
                v.entry("fw".into()).and_modify(|x| *x = (*x - 1.0).max(0.0));
                v.entry("dive".into()).and_modify(|x| *x = (*x - 1.0).max(0.0));
                v.entry("bias".into()).and_modify(|x| *x += 0.5);
                if by_wing(self.car) {
                    v.entry("rw".into()).and_modify(|x| *x += 1.0);
                }
                // quali angoli di ala esistono non si sa ancora: più presa dietro con la barra
                // barra staccata: le lame non fanno niente. Ferrari 499P: il verso non si sa, basta il freno
                if matches!(self.car, PORSCHE | P963 | HYBRID) && v.get("rarbsize") != Some(&0.0) {
                    v.entry("rarb".into()).and_modify(|x| *x = (*x - 1.0).max(1.0));
                }
            }
            _ => {}
        }
        v.extend(self.over.clone());
        v
    }
}

/// Solo i valori diversi tra due basi
fn diff(car: i64, (a, from): &(Sheet, String), (b, other): &(Sheet, String)) -> Value {
    let rows: Vec<[String; 3]> = items(car).iter().filter(|i| i.id != "fuel" && !i.same(a[i.id], b[i.id])).map(|i| [i.name.to_string(), i.show(a[i.id]), i.show(b[i.id])]).collect();
    json!({ "names": NAMES, "from": [like(from), like(other)], "made": other == MADE, "same": items(car).len() - 1 - rows.len(), "rows": rows })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// un setup di F4 come lo scrive iRacing; `it` = in italiano
    pub fn raw(fw: i32, rw: i32, it: bool) -> Values {
        let (clic, deg) = if it { ("clic", "Â°") } else { ("clicks", " deg") };
        let mut v = Values::new();
        for i in &ITEMS {
            for k in i.keys {
                let x = match i.id {
                    "cold" => "117 kPa".into(),
                    "fw" => format!("{fw}{deg}"),
                    "rw" => format!("{rw}{deg}"),
                    "push" => "7.0 mm".into(),
                    "rpush" => "-17.0 mm".into(),
                    "farb" => "5".into(),
                    "rarb" => "3".into(),
                    "bias" => "57.5%".into(),
                    "fspr" | "rspr" => "106 N/mm".into(),
                    "caster" => format!("+11.0{deg}"),
                    "fcam" => format!("-4.0{deg}"),
                    "rcam" => format!("-3.9{deg}"),
                    "ftoe" => "-1.6 mm".into(),
                    "rtoe" => "+0.0 mm".into(),
                    "fuel" => "15.0 L".into(),
                    _ => format!("+7 {clic}"),
                };
                v.insert(k.to_string(), x);
            }
        }
        v
    }
    fn now(track: i64, values: &Values, at: u64) -> Now<'_> {
        Now { car: F4, track, name: "Pista", values, at, per_lap: None, trying: None }
    }
    fn row(j: &Value, name: &str) -> Value {
        j["pages"].as_array().unwrap().iter().flat_map(|p| p["rows"].as_array().unwrap()).find(|r| r["name"] == name).unwrap().clone()
    }
    const T: u64 = 1_800_000_000;

    #[test]
    fn legge_in_ogni_lingua() {
        let (a, b) = (sheet(&raw(2, 10, false)).unwrap(), sheet(&raw(2, 10, true)).unwrap());
        assert_eq!(a, b);
        assert_eq!((a["fcam"], a["rpush"], a["rtoe"]), (-4.0, -17.0, 0.0));
        // unità inglesi o lati diversi: niente scheda
        let mut v = raw(2, 10, false);
        v.insert("Chassis > LeftFront > SpringRate".into(), "605 lbs/in".into());
        assert!(sheet(&v).is_none());
        let mut v = raw(2, 10, false);
        v.insert("Chassis > LeftFront > Camber".into(), "-3.5 deg".into());
        assert!(sheet(&v).is_none());
        assert_eq!(item(F4, "rtoe").unwrap().show(-0.0), "0,0 mm");
    }

    #[test]
    fn pista_conosciuta() {
        let mut s = Shelf::default();
        let fix = raw(2, 10, false);
        assert!(s.learn(F4, 5, "Suzuka", true, T, &fix) && s.learn(F4, 5, "Suzuka", true, T + 60, &fix));
        assert_eq!((s.bases.len(), s.bases[0].n), (1, 1)); // la stessa uscita, vista due volte
        let day = T + 86_400;
        // quello che sto provando oggi non diventa la base
        s.learn(F4, 5, "Suzuka", false, day - 60, &raw(1, 8, false));
        assert!(s.ensure(F4, 5, day, &[]));
        let mut mine = fix.clone();
        mine.insert("TiresAero > Aero > RearWingAngle".into(), "5 deg".into());
        let j = s.json(&now(5, &mine, day));
        assert_eq!((&j["title"], &j["ok"], &j["tot"]), (&json!("Il setup fisso di Suzuka"), &json!(18), &json!(19)));
        let r = row(&j, "Ala posteriore");
        assert_eq!((&r["value"], &r["state"], &r["now"]), (&json!("10°"), &json!("no"), &json!("5°")));
        assert_eq!(row(&j, "Benzina")["state"], "free");
        assert_eq!(j["pages"].as_array().unwrap().iter().map(|p| p["rows"].as_array().unwrap().len()).collect::<Vec<_>>(), [3, 5, 4, 3, 5]);
        // versioni
        s.set("variant", "safe", &now(5, &fix, day));
        let j = s.json(&now(5, &fix, day));
        assert_eq!((row(&j, "Ala anteriore")["value"].clone(), row(&j, "Ripartizione dei freni")["value"].clone()), (json!("1°"), json!("58,0%")));
        s.set("variant", "qual", &now(5, &fix, day));
        let n = Now { per_lap: Some(2.0), ..now(5, &fix, day) };
        assert_eq!(row(&s.json(&n), "Benzina")["value"], "9 L"); // 4 giri e mezzo da 2 litri
        assert_eq!((row(&s.json(&n), "Benzina")["state"].clone(), row(&s.json(&now(5, &fix, day)), "Benzina")["value"].clone()), (json!("no"), json!("15 L")));
        // il giorno dopo vale il setup libero, con la versione scelta; le modifiche tenute dopo entrano da sole
        let t = |adj: &str, from, to, result: &str, at| Try { at, car: F4, track: 5, adj: adj.into(), from, to, result: result.into(), ..Default::default() };
        let tries = [t("rarb", 3.0, 2.0, "yes", day), t("farb", 5.0, 4.0, "no", day), t("rarb", 3.0, 2.0, "yes", T)];
        assert!(s.ensure(F4, 5, day + FRESH + 60, &tries));
        let j = s.json(&now(5, &fix, day));
        assert_eq!((&j["title"], &j["variant"]), (&json!("Il tuo setup di Suzuka"), &json!("qual")));
        assert_eq!((row(&j, "Barra posteriore")["value"].clone(), row(&j, "Barra anteriore")["value"].clone()), (json!("2"), json!("5")));
        // modifica in prova: non è un errore
        let n = Now { trying: Some("rcomp"), ..now(5, &fix, day) };
        assert_eq!(row(&s.json(&n), "Compressione posteriore")["state"], "try");
        // unità non lette: scheda senza controllo
        assert_eq!(s.json(&now(5, &Values::new(), day))["read"], false);
    }

    #[test]
    fn pista_nuova_due_basi() {
        let mut s = Shelf::default();
        let v = raw(2, 10, false);
        assert!(!s.ensure(F4, 9, T, &[]));
        assert!(s.json(&now(9, &v, T))["two"].is_null()); // niente in archivio
        for (t, n, f, r) in [(1, "Monza", 0, 0), (2, "Suzuka", 2, 10), (3, "Imola", 2, 10), (4, "Phillip Island", 1, 5), (6, "Hockenheim", 1, 9)] {
            s.learn(F4, t, n, true, T - 86_400 * t as u64, &raw(f, r, false));
        }
        let j = s.json(&now(9, &v, T));
        assert_eq!((&j["state"], &j["two"]["from"]), (&json!("pick"), &json!(["come a Suzuka", "come a Phillip Island"])));
        assert_eq!((&j["two"]["rows"], &j["two"]["same"]), (&json!([["Ala anteriore", "2°", "1°"], ["Ala posteriore", "10°", "5°"]]), &json!(17)));
        s.set("two", "1", &now(9, &v, T));
        // scelta del pilota: non si rifà da sola nemmeno dopo giorni
        assert!(!s.ensure(F4, 9, T + 10 * 86_400, &[]));
        let j = s.json(&now(9, &v, T));
        assert_eq!((&j["title"], row(&j, "Ala posteriore")["value"].clone(), &j["duel"]["laps"]), (&json!("Più scarico, come a Phillip Island"), json!("5°"), &json!([0, 0])));
        s.set("swap", "", &now(9, &v, T));
        assert_eq!(row(&s.json(&now(9, &v, T)), "Ala posteriore")["value"], "10°");
        s.keep(F4, 9, "rarb", 2.0);
        s.set("win", "1", &now(9, &v, T));
        let j = s.json(&now(9, &v, T));
        assert!(j["duel"].is_null() && row(&j, "Ala posteriore")["value"] == "5°" && row(&j, "Barra posteriore")["value"] == "2");
        // e resta la base di questa pista, con la modifica tenuta
        s.set("reset", "", &now(9, &v, T));
        assert!(s.ensure(F4, 9, T + 60, &[]));
        let j = s.json(&now(9, &v, T));
        assert!(row(&j, "Barra posteriore")["value"] == "2" && j["title"] == "Il tuo setup di Pista");
        // «quello montato adesso» e la base di un'altra pista
        s.set("now", "", &now(9, &v, T));
        assert_eq!(s.json(&now(9, &v, T))["ok"], 19);
        s.set("base", "0", &now(9, &v, T));
        assert_eq!(row(&s.json(&now(9, &v, T)), "Ala posteriore")["value"], "0°");
        // si salva e si rilegge
        let t = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Shelf>(&t).unwrap().json(&now(9, &v, T)), s.json(&now(9, &v, T)));
    }

    /// il setup della Ligier come lo scrive iRacing (valori veri di un setup letto, con destra e sinistra diverse)
    pub fn ligier(dive: &str, gurney: &str, rw: &str) -> Values {
        let mut v = Values::new();
        for i in &LIGIER_ITEMS {
            for k in i.keys {
                let x = match i.id {
                    "cold" => "186 kPa",
                    "dive" => dive,
                    "gurney" => gurney,
                    "rw" => rw,
                    "flap" => "2.0 deg",
                    "farb" | "rarb" => "Medium",
                    "tc" => "2 (TC)",
                    "gas" => "4",
                    "bias" => "59.0%",
                    "fuel" => "100.0 L",
                    "diff" => "80 Nm",
                    "fcam" => "-3.4°",
                    "rcam" => "-2.8°",
                    "ftoe" => "-1.5 mm",
                    "rtoe" => "+0.5 mm",
                    "lfp" => "73.0 mm",
                    "rfp" => "72.0 mm",
                    "lrlc" => "22 clicks",
                    "rrlc" => "20 clicks",
                    _ if i.unit == " N/mm" => "166 N/mm",
                    _ if i.unit == " mm" => "16.5 mm",
                    _ => "29 clicks",
                };
                v.insert(k.to_string(), x.into());
            }
        }
        v
    }

    #[test]
    fn ligier_pista_conosciuta() {
        let v = ligier("HDF", "On", "11.5°");
        let a = sheet_of(LIGIER, &v).unwrap();
        assert_eq!((a["dive"], a["farb"], a["tc"], a["lfp"], a["rfp"], a["fcam"]), (2.0, 1.0, 2.0, 73.0, 72.0, -3.4));
        // un'auto non si legge con la scheda dell'altra; parola nuova o unità inglesi: niente scheda
        assert!(sheet(&v).is_none() && sheet_of(LIGIER, &raw(2, 10, false)).is_none() && sheet_of(178, &v).is_none());
        assert!(sheet_of(LIGIER, &ligier("XDF", "On", "11.5°")).is_none());
        // controllo di trazione e freni si cambiano guidando: è lo stesso setup
        let mut w = v.clone();
        w.insert("Chassis > BrakesInCarMisc > TractionControl".into(), "6 (TC)".into());
        w.insert("Chassis > BrakesInCarMisc > BrakePressureBias".into(), "56.5%".into());
        assert!(same_of(LIGIER, &a, &sheet_of(LIGIER, &w).unwrap()));

        let mut s = Shelf::default();
        assert!(s.learn(LIGIER, 5, "Imola", false, T, &v) && s.learn(F4, 5, "Imola", true, T, &raw(2, 10, false)));
        assert!(!s.learn(178, 5, "Imola", false, T, &v));
        let day = T + FRESH + 60;
        let n = |v| Now { car: LIGIER, ..now(5, v, day) };
        assert!(s.ensure(LIGIER, 5, day, &[]));
        let j = s.json(&n(&v));
        assert_eq!((&j["title"], &j["ok"], &j["tot"], &j["others"]), (&json!("Il tuo setup di Imola"), &json!(40), &json!(40), &json!([[0, "Imola, setup libero (HDF, 11,5°)"]])));
        // la scheda della Ligier non vale per la F4 sulla stessa pista
        assert_eq!(s.json(&now(5, &raw(2, 10, false), day))["state"], "pick");
        assert_eq!((row(&j, "Alette anteriori")["value"].clone(), row(&j, "Barra anteriore, regolazione")["value"].clone()), (json!("HDF"), json!("Medium")));
        let mut b = v.clone();
        b.insert("TiresAero > AeroSettings > DeckGurneySetting".into(), "Off".into());
        assert_eq!((row(&s.json(&n(&b)), "Gurney posteriore")["state"].clone(), row(&s.json(&n(&b)), "Gurney posteriore")["now"].clone()), (json!("no"), json!("Off")));
        // versione sicura e modifica tenuta, con le parole
        s.set("variant", "safe", &n(&v));
        s.keep(LIGIER, 5, "rarb", 0.0);
        s.keep(F4, 5, "rarb", 7.0);
        let j = s.json(&n(&v));
        assert_eq!([row(&j, "Alette anteriori"), row(&j, "Ripartizione dei freni"), row(&j, "Barra posteriore, regolazione")].map(|r| r["value"].clone()), [json!("MDF"), json!("59,5%"), json!("Soft")]);
        assert_eq!(row(&j, "Alette anteriori")["note"], "Nella versione da gara è HDF.");
        // tutte le modifiche del consiglio sono nella scheda, con lo stesso valore
        for (id, x) in crate::consiglio::readable(LIGIER, &v) {
            assert!(item(LIGIER, id).unwrap().same(a[id], x), "{id}");
        }
        assert_eq!(crate::consiglio::readable(LIGIER, &v).len(), 18);
    }

    #[test]
    fn ligier_pista_nuova() {
        let v = ligier("HDF", "On", "11.5°");
        let e = Values::new();
        let n = |v| Now { car: LIGIER, ..now(9, v, T) };
        let mut s = Shelf::default();
        s.learn(F4, 1, "Monza", true, T, &raw(0, 0, false));
        // archivio vuoto: si parte da quello montato; se non si legge, niente basi
        assert!(s.json(&n(&e))["two"].is_null());
        assert_eq!(s.json(&n(&v))["two"]["from"], json!(["quello montato adesso", "calcolata e mai provata"]));
        for (t, name) in [(2, "Spa"), (3, "Mugello")] {
            s.learn(LIGIER, t, name, false, T - 86_400 * t as u64, &v);
        }
        let j = s.json(&n(&e));
        assert_eq!((&j["two"]["from"], &j["two"]["made"], &j["two"]["same"]), (&json!(["come a Spa", "calcolata e mai provata"]), &json!(true), &json!(38)));
        assert_eq!(j["two"]["rows"], json!([["Alette anteriori", "HDF", "MDF"], ["Gurney posteriore", "On", "Off"]]));
        s.set("two", "1", &n(&v));
        let j = s.json(&n(&v));
        assert_eq!((&j["title"], &j["ok"], &j["duel"]["laps"]), (&json!("Più scarico, calcolata e mai provata"), &json!(38), &json!([0, 0])));
        s.set("win", "1", &n(&v));
        assert_eq!(s.json(&n(&v))["title"], "Più scarico");
        // adesso un setup più scarico vero c'è: sulla prossima pista si usa quello
        let k = Now { track: 10, ..n(&e) };
        assert_eq!((&s.json(&k)["two"]["from"], &s.json(&k)["two"]["made"]), (&json!(["come a Spa", "come a Pista"]), &json!(false)));
        // già tutto scarico: non si inventa niente
        let mut s = Shelf::default();
        s.learn(LIGIER, 2, "Spa", false, T, &ligier("LDF", "Off", "11.5°"));
        assert!(s.json(&n(&e))["two"].is_null());
    }

    #[test]
    fn archivio_di_prima() {
        // senza «car» è della F4
        let mut s = Shelf::default();
        s.learn(F4, 5, "Suzuka", true, T, &raw(2, 10, false));
        s.ensure(F4, 5, T + 60, &[]);
        let mut j = serde_json::to_value(&s).unwrap();
        j["bases"][0].as_object_mut().unwrap().remove("car");
        j["plan"].as_object_mut().unwrap().remove("car");
        let v = raw(2, 10, false);
        assert_eq!(serde_json::from_value::<Shelf>(j).unwrap().json(&now(5, &v, T)), s.json(&now(5, &v, T)));
    }

    /// Super Formula Lights come la scrive iRacing (valori di un setup vero); `it` = gioco in italiano
    pub fn sfl(pack: i32, fw: i32, rw: i32, beam: i32, it: bool) -> Values {
        let t = |en: &'static str, ita: &'static str| if it { ita } else { en };
        let mut v = Values::new();
        for i in &SFL_ITEMS {
            for k in i.keys {
                let x: String = match i.id {
                    "cold" => "124 kPa".into(),
                    "pack" => if pack == 2 { t("High DF", "DF alto") } else { t("Medium DF", "DF medio") }.into(),
                    "fconf" => t("High DF", "DF alto").into(),
                    "fgur" => t("None", "Nessuno").into(),
                    "fw" => format!("{fw}{}", t(" deg", "°")),
                    "rw" => format!("{rw}{}", t(" deg", "°")),
                    "beam" => format!("{beam}{}", t(" deg", "°")),
                    "farbsize" => t("Medium", "Media").into(),
                    "farm" => t("Medium", "Medio").into(),
                    "rarbsize" => t("Soft", "Morbida").into(),
                    "farb" => "2-3".into(),
                    "rarb" => t("Position 2", "Posizione 2").into(),
                    "gears" => t("Extra Short", "Extra corto").into(),
                    "ramps" => t("45 coast/80 drive", "45 rilascio/80 accelerazione").into(),
                    "faces" => "8".into(),
                    "diff" => "25 Nm".into(),
                    "bias" => "58.0%".into(),
                    "fuel" => "28.0 L".into(),
                    "fspr" => "14.16 mm".into(),
                    "fpre" => t("-0.025 Turns", "-0.025 giri").into(),
                    "lfcam" => "-3.8 deg".into(),
                    "rfcam" => "-3.7 deg".into(),
                    "rcam" => "-2.4 deg".into(),
                    "heave" | "third" => "0 N/mm".into(),
                    "rspr" => "158 N/mm".into(),
                    _ if i.unit == " mm" => "-11.0 mm".into(),
                    _ => t("5 clicks", "5 clic").into(),
                };
                v.insert(k.to_string(), x);
            }
        }
        v
    }

    /// un setup inventato della Ferrari, scritto come fa il garage di dicembre 2026; `it` = come lo scriverebbe iRacing in italiano
    pub fn ferrari(rw: i32, it: bool) -> Values {
        let t = |a: &str, b: &str| if it { b.to_string() } else { a.to_string() };
        let mut v = Values::new();
        for i in &FERRARI_ITEMS {
            let x = match i.id {
                "cold" => "165 kPa".into(),
                "farb" => t("15 degrees", "15 gradi"),
                "rarb" => t("75 degrees", "75 gradi"),
                "rw" => format!("{rw} {}", t("degrees", "gradi")),
                "ftoe" => "-3.0 mm".into(),
                "rtoe" => "+1.5 mm".into(),
                "fcyl" => "17.8 mm".into(),
                "rcyl" => "19.1 mm".into(),
                "pads" => t("Medium friction", "Medio attrito"),
                "bias" => "49.1%".into(),
                "abs" => "4 (ABS)".into(),
                "tc" => "4 (TC)".into(),
                "gas" => "1 (PED)".into(),
                "farbsize" => t("Large", "Grande"),
                "rarbsize" => t("Small", "Piccola"),
                "fbump" => "14 mm".into(),
                "rbump" => "28 mm".into(),
                "frh" => "52.4 mm".into(),
                "rrh" => "66.1 mm".into(),
                "fspr" => "280 N/mm".into(),
                "rspr" => "190 N/mm".into(),
                "fcam" => t("-4.0 deg", "-4.0 g"),
                "rcam" => t("-2.5 deg", "-2.5 g"),
                "fuel" => "52.0 L".into(),
                "gears" => "FIA".into(),
                "faces" => "10".into(),
                "diff" => "100 Nm".into(),
                "flc" | "freb" => t("6 clicks", "6 clic"),
                "rlc" => t("5 clicks", "5 clic"),
                _ => t("7 clicks", "7 clic"),
            };
            i.keys.iter().for_each(|k| {
                v.insert(k.to_string(), x.clone());
            });
        }
        v
    }

    #[test]
    fn ferrari_scheda() {
        let v = ferrari(10, false);
        let a = sheet_of(FERRARI, &v).unwrap();
        assert_eq!((Some(&a), a.len()), (sheet_of(FERRARI, &ferrari(10, true)).as_ref(), 35));
        assert_eq!(car_of(&v), Some(FERRARI));
        assert!(CARS.iter().all(|c| *c == FERRARI || sheet_of(*c, &v).is_none()));
        let show = |id: &str| item(FERRARI, id).unwrap().show(a[id]);
        assert_eq!(["farb", "pads", "abs", "tc", "frh", "farbsize", "fcam", "rw", "gears"].map(show), ["15°", "Medium friction", "4", "4", "52,4 mm", "Large", "−4,0°", "10°", "FIA"]);
        // le regolazioni del consiglio leggono gli stessi numeri
        let l = crate::consiglio::readable(FERRARI, &v);
        assert_eq!(l.len(), 16);
        assert!(l.iter().all(|(id, x)| item(FERRARI, id).unwrap().same(a[*id], *x)));

        let mut s = Shelf::default();
        // un solo setup: la seconda base è calcolata, due gradi di ala in meno
        let n = |track, v| Now { car: FERRARI, ..now(track, v, T + FRESH + 60) };
        let e = Values::new();
        assert!(s.json(&n(9, &e))["two"].is_null());
        assert_eq!(s.json(&n(9, &v))["two"]["from"], json!(["quello montato adesso", "calcolata e mai provata"]));
        s.learn(FERRARI, 5, "Misano", false, T, &v);
        // ABS, controllo di trazione e freni si cambiano guidando: è lo stesso setup
        let mut w = v.clone();
        w.insert("Chassis > InCarAdjustments > AbsSetting".into(), "6 (ABS)".into());
        w.insert("Chassis > InCarAdjustments > BrakePressureBias".into(), "50.7%".into());
        assert!(same_of(FERRARI, &a, &sheet_of(FERRARI, &w).unwrap()));
        let j = s.json(&n(9, &e));
        assert_eq!((&j["two"]["rows"], &j["two"]["made"], &j["others"]), (&json!([["Ala posteriore", "10°", "8°"]]), &json!(true), &json!([[0, "Misano, setup libero (10°)"]])));
        s.set("two", "1", &n(9, &v));
        let less = ferrari(8, false);
        assert_eq!((s.json(&n(9, &v))["ok"].clone(), s.json(&n(9, &less))["ok"].clone()), (json!(33), json!(34)));
        // pista conosciuta: versione sicura con più ala
        assert!(s.ensure(FERRARI, 5, T + FRESH + 60, &[]));
        s.set("variant", "safe", &n(5, &v));
        let j = s.json(&n(5, &v));
        assert_eq!((row(&j, "Ala posteriore")["value"].clone(), row(&j, "Ripartizione dei freni")["value"].clone(), &j["tot"]), (json!("11°"), json!("49,6%"), &json!(34)));
        // un setup più scarico vero prende il posto di quello calcolato
        s.learn(FERRARI, 6, "Monza", false, T, &ferrari(4, false));
        assert_eq!(s.json(&n(9, &v))["two"]["from"], json!(["come a Misano", "come a Monza"]));
        // i file già letti si ricordano auto per auto
        s.saw(FERRARI, 7);
        s.saw(FERRARI, 3);
        assert_eq!((s.seen(FERRARI), s.seen(F4)), (7, 0));

        // archivio della 0.84: via le schede con le voci vecchie, e i file già scorsi si riguardano
        let mut old = Shelf::default();
        old.learn(FERRARI, 5, "Misano", false, T, &v);
        old.learn(FERRARI, 6, "Monza", false, T, &v);
        assert!(old.ensure(FERRARI, 5, T + FRESH + 60, &[]));
        old.seen_more.insert(FERRARI, 9);
        old.bases[0].v.remove("frh");
        old.plan.as_mut().unwrap().v.remove("frh");
        old.tidy();
        assert_eq!((old.bases.len(), old.plan.is_none(), old.seen(FERRARI)), (1, true, 0));
    }

    /// un setup inventato della Porsche, scritto come fa il garage di dicembre 2026; `it` = in italiano
    pub fn porsche(rw: &str, it: bool) -> Values {
        let t = |a: &str, b: &str| if it { b.to_string() } else { a.to_string() };
        let mut v = Values::new();
        for i in &PORSCHE_ITEMS {
            let x = match i.id {
                "cold" => "158 kPa".into(),
                "farb" => "4".into(),
                "rarb" => "5".into(),
                "rw" => format!("{rw} {}", t("degrees", "gradi")),
                "ftoe" => "-1.0 mm".into(),
                "rtoe" => "+1.0 mm".into(),
                "fcyl" => "20.6 mm".into(),
                "rcyl" => "19.1 mm".into(),
                "pads" => t("Medium friction", "Medio attrito"),
                "bias" => "50.0%".into(),
                "abs" => "4 (ABS)".into(),
                "tc" => "4 (TC)".into(),
                "gas" => "2".into(),
                "fbump" => "15 mm".into(),
                "rbump" => "30 mm".into(),
                "frh" => "50.6 mm".into(),
                "rrh" => "72.0 mm".into(),
                "fspr" => "240 N/mm".into(),
                "rspr" => "300 N/mm".into(),
                "fcam" => t("-3.8 deg", "-3.8 g"),
                "rcam" => t("-2.8 deg", "-2.8 g"),
                "fuel" => "60.0 L".into(),
                "gears" => "FIA".into(),
                "faces" => "10".into(),
                "diff" => "90 Nm".into(),
                "flc" | "rlc" => t("5 clicks", "5 clic"),
                "fcomp" | "rreb" => t("10 clicks", "10 clic"),
                "freb" => t("6 clicks", "6 clic"),
                "fhr" => t("8 clicks", "8 clic"),
                "rcomp" => t("4 clicks", "4 clic"),
                _ => t("7 clicks", "7 clic"),
            };
            i.keys.iter().for_each(|k| {
                v.insert(k.to_string(), x.clone());
            });
        }
        v
    }

    #[test]
    fn porsche_scheda() {
        let v = porsche("11.7", true);
        let a = sheet_of(PORSCHE, &v).unwrap();
        assert_eq!((Some(&a), a.len()), (sheet_of(PORSCHE, &porsche("11.7", false)).as_ref(), PORSCHE_ITEMS.len()));
        assert_eq!(car_of(&v), Some(PORSCHE));
        assert!(CARS.iter().all(|c| *c == PORSCHE || sheet_of(*c, &v).is_none()));
        let show = |id: &str| item(PORSCHE, id).unwrap().show(a[id]);
        assert_eq!(["farb", "pads", "tc", "frh", "ftoe", "rw", "gears"].map(show), ["4", "Medium friction", "4", "50,6 mm", "−1,0 mm", "11,7°", "FIA"]);
        let l = crate::consiglio::readable(PORSCHE, &v);
        assert_eq!(l.len(), 16);
        assert!(l.iter().all(|(id, x)| item(PORSCHE, id).unwrap().same(a[*id], *x)));

        let mut s = Shelf::default();
        let n = |track, v| Now { car: PORSCHE, ..now(track, v, T + FRESH + 60) };
        // un solo setup: le due basi non si inventano, si parte da quello che c'è
        s.learn(PORSCHE, 5, "Suzuka", false, T, &v);
        let j = s.json(&n(9, &v));
        assert_eq!((&j["two"], &j["others"]), (&Value::Null, &json!([[0, "Suzuka, setup libero (11,7°)"]])));
        // un decimo di altezza non è un altro setup
        let mut w = v.clone();
        for k in ["Left", "Right"] {
            w.insert(format!("Chassis > {k}Front > RideHeight"), "50.5 mm".into());
        }
        assert!(same_of(PORSCHE, &a, &sheet_of(PORSCHE, &w).unwrap()));
        assert!(s.ensure(PORSCHE, 5, T + FRESH + 60, &[]));
        s.set("variant", "safe", &n(5, &v));
        let j = s.json(&n(5, &v));
        assert_eq!((row(&j, "Barra posteriore")["value"].clone(), row(&j, "Ripartizione dei freni")["value"].clone(), row(&j, "Ala posteriore")["value"].clone()), (json!("4"), json!("50,5%"), json!("11,7°")));
        // con un setup più scarico vero le basi sono due
        s.learn(PORSCHE, 6, "Monza", false, T, &porsche("7.7", true));
        assert_eq!(s.json(&n(9, &v))["two"]["from"], json!(["come a Suzuka", "come a Monza"]));
    }

    /// un setup inventato della Temerario, scritto come fa il garage di dicembre 2026; `it` = in italiano
    pub fn temerario(rw: i32, it: bool) -> Values {
        let t = |a: &str, b: &str| if it { b.to_string() } else { a.to_string() };
        let mut v = Values::new();
        for i in &TEMERARIO_ITEMS {
            let x = match i.id {
                "cold" => "158 kPa".into(),
                "farb" => "3".into(),
                "rarb" => "4".into(),
                "rw" => format!("{rw} {}", t("degrees", "gradi")),
                "ftoe" => "-1.0 mm".into(),
                "rtoe" => "+1.0 mm".into(),
                "fcyl" => "20.6 mm".into(),
                "rcyl" => "19.1 mm".into(),
                "pads" => t("Medium friction", "Medio attrito"),
                "bias" => "50.0%".into(),
                "abs" => "5 (ABS)".into(),
                "tc" => "5 (TC)".into(),
                "gas" => "1 (APS)".into(),
                "fbump" => "15 mm".into(),
                "rbump" => "30 mm".into(),
                "frh" => "50.6 mm".into(),
                "rrh" => "80.5 mm".into(),
                "fspr" => "150 N/mm".into(),
                "rspr" => "200 N/mm".into(),
                "fcam" => t("-3.8 deg", "-3.8 g"),
                "rcam" => t("-2.8 deg", "-2.8 g"),
                "fuel" => "60.0 L".into(),
                "gears" => "FIA".into(),
                "faces" => "10".into(),
                "diff" => "90 Nm".into(),
                "flc" | "rlc" => t("5 clicks", "5 clic"),
                "fcomp" | "rreb" => t("10 clicks", "10 clic"),
                "freb" => t("6 clicks", "6 clic"),
                "fhr" => t("8 clicks", "8 clic"),
                "rcomp" => t("4 clicks", "4 clic"),
                _ => t("7 clicks", "7 clic"),
            };
            i.keys.iter().for_each(|k| {
                v.insert(k.to_string(), x.clone());
            });
        }
        v
    }

    #[test]
    fn temerario_scheda() {
        let v = temerario(11, false);
        let a = sheet_of(TEMERARIO, &v).unwrap();
        assert_eq!((Some(&a), a.len()), (sheet_of(TEMERARIO, &temerario(11, true)).as_ref(), TEMERARIO_ITEMS.len()));
        assert_eq!(car_of(&v), Some(TEMERARIO));
        assert!(CARS.iter().all(|c| *c == TEMERARIO || sheet_of(*c, &v).is_none()));
        let show = |id: &str| item(TEMERARIO, id).unwrap().show(a[id]);
        assert_eq!(["farb", "rarb", "gas", "rrh", "rw", "gears"].map(show), ["3", "4", "1", "80,5 mm", "11°", "FIA"]);
        let l = crate::consiglio::readable(TEMERARIO, &v);
        assert_eq!(l.len(), 9);
        assert!(l.iter().all(|(id, x)| item(TEMERARIO, id).unwrap().same(a[*id], *x)));

        let mut s = Shelf::default();
        let n = |track, v| Now { car: TEMERARIO, ..now(track, v, T + FRESH + 60) };
        s.learn(TEMERARIO, 5, "Monza", false, T, &v);
        // un solo setup: la seconda base è calcolata
        let j = s.json(&n(9, &v));
        assert_eq!((&j["two"]["rows"], &j["two"]["made"]), (&json!([["Ala posteriore", "11°", "9°"]]), &json!(true)));
        assert!(s.ensure(TEMERARIO, 5, T + FRESH + 60, &[]));
        s.set("variant", "safe", &n(5, &v));
        let j = s.json(&n(5, &v));
        assert_eq!((row(&j, "Ala posteriore")["value"].clone(), row(&j, "Ripartizione dei freni")["value"].clone()), (json!("12°"), json!("50,5%")));
        // con un setup più scarico vero si usa quello
        s.learn(TEMERARIO, 6, "Daytona", false, T, &temerario(5, true));
        assert_eq!(s.json(&n(9, &v))["two"]["from"], json!(["come a Monza", "come a Daytona"]));
    }

    /// setup inventati delle altre GT3, scritti come fa il garage di dicembre 2026; `it` = in italiano
    pub fn gt3(car: i64, rw: &str, it: bool) -> Values {
        let t = |a: &str, b: &str| if it { b.to_string() } else { a.to_string() };
        let mut v = Values::new();
        for i in items(car) {
            let x = match (i.id, i.unit) {
                ("farb", _) if car == MERCEDES => "D4".into(),
                ("rarb", _) if car == MERCEDES => "D3".into(),
                ("rw", _) => format!("{rw} {}", t("degrees", "gradi")),
                ("pads", _) => t("Medium friction", "Medio attrito"),
                ("gears", _) => "FIA".into(),
                ("frh", _) => "55.3 mm".into(),
                ("rrh", _) => "71.4 mm".into(),
                ("ftoe", _) => "-2.0 mm".into(),
                ("rtoe", _) => "+1.2 mm".into(),
                ("fspr", _) => "210 N/mm".into(),
                ("rspr", _) => "230 N/mm".into(),
                ("bias", _) => "52.00%".into(),
                ("abs", _) => "4 (ABS)".into(),
                ("tc", _) => "4 (TC)".into(),
                ("gas", _) => "2 (MAP)".into(),
                (_, "") => "3".into(),
                (_, "°") => format!("-3.5 {}", t("deg", "g")),
                (_, " clic") => t("8 clicks", "8 clic"),
                (_, u) => format!("18{}{u}", if i.dec > 0 { ".0" } else { "" }),
            };
            i.keys.iter().for_each(|k| {
                v.insert(k.to_string(), x.clone());
            });
        }
        v
    }

    /// GTP inventata, come la scrive iRacing in inglese o in italiano
    pub fn gtp(car: i64, rw: &str, it: bool) -> Values {
        let t = |a: &str, b: &str| if it { b.to_string() } else { a.to_string() };
        let mut v = Values::new();
        for i in items(car) {
            let x = match (i.id, i.unit) {
                ("rw", _) => format!("{rw} {}", t("degrees", "gradi")),
                ("pads", _) => t("Medium", "Media"),
                ("gears", _) => t("Short", "Corto"),
                ("farbset", _) => "Connected".into(),
                ("farbsize" | "rarbsize", _) if car == F499 => "B".into(),
                ("farbsize" | "rarbsize", _) => t("Medium", "Media"),
                ("ramps", _) if car == F499 => "Less Locking".into(),
                ("ramps", _) => "45/70".into(),
                ("bias", _) => "48.25%".into(),
                ("tcs" | "tcg", _) => "4 (TCLA)".into(),
                ("bmig", _) => "-2".into(),
                ("bmigg", _) => "-0.50".into(),
                ("fspr", " mm") => "14.10 mm".into(),
                ("heave", " N/mm") => "210 N/mm".into(),
                ("push", _) => "-12.5 mm".into(),
                ("fdiff", _) => "-40 Nm".into(),
                (_, "") => "3".into(),
                (_, "°") => format!("-2.5 {}", t("deg", "g")),
                (_, " clic") => t("8 clicks", "8 clic"),
                (_, " giri") => t("0.084 Turns", "0.084 giri"),
                (_, u) => format!("18{}{u}", if i.dec > 0 { ".0" } else { "" }),
            };
            i.keys.iter().for_each(|k| {
                v.insert(k.to_string(), x.clone());
            });
        }
        v
    }
    #[test]
    fn gtp_scheda() {
        for (car, tot, tips) in [(P963, 49, 17), (HYBRID, 43, 19), (F499, 44, 10)] {
            let v = gtp(car, "15", false);
            let a = sheet_of(car, &v).unwrap();
            assert_eq!((Some(&a), a.len()), (sheet_of(car, &gtp(car, "15", true)).as_ref(), tot), "{car}");
            assert_eq!(car_of(&v), Some(car));
            assert!(CARS.iter().all(|c| *c == car || sheet_of(*c, &v).is_none()), "{car}");
            let l = crate::consiglio::readable(car, &v);
            assert_eq!(l.len(), tips, "{car}");
            assert!(l.iter().all(|(id, x)| item(car, id).unwrap().same(a[*id], *x)), "{car}");

            let mut s = Shelf::default();
            let n = |track, v| Now { car, ..now(track, v, T + FRESH + 60) };
            s.learn(car, 5, "Monza", false, T, &v);
            // un solo setup: la seconda base non si inventa, più carico e meno carico sono setup iRacing diversi
            assert!(s.json(&n(9, &v))["two"].is_null(), "{car}");
            assert!(s.ensure(car, 5, T + FRESH + 60, &[]));
            s.set("variant", "safe", &n(5, &v));
            let j = s.json(&n(5, &v));
            assert_eq!(row(&j, "Ripartizione dei freni")["value"], json!("48,75%"), "{car}");
            let bar = if car == P963 { "Barra posteriore, regolazione" } else { "Barra posteriore, lame" };
            assert_eq!(row(&j, bar)["value"], json!(if car == F499 { "3" } else { "2" }), "{car}");
            s.learn(car, 6, "Le Mans", false, T, &gtp(car, "12", true));
            assert_eq!(s.json(&n(9, &v))["two"]["from"], json!(["come a Monza", "come a Le Mans"]), "{car}");
        }
        assert_eq!((item(P963, "ramps").unwrap().show(45070.0), item(F499, "bmigg").unwrap().show(-0.5)), ("45/70".into(), "−0,50".into()));
    }
    #[test]
    fn altre_gt3_scheda() {
        for (car, tot, tips) in [(BMW, 32, 9), (MERCEDES, 31, 15), (MUSTANG, 33, 16), (MCLAREN, 32, 16), (ACURA, 32, 16)] {
            let v = gt3(car, "8", false);
            let a = sheet_of(car, &v).unwrap();
            assert_eq!((Some(&a), a.len()), (sheet_of(car, &gt3(car, "8", true)).as_ref(), tot), "{car}");
            assert_eq!(car_of(&v), Some(car));
            assert!(CARS.iter().all(|c| *c == car || sheet_of(*c, &v).is_none()), "{car}");
            let l = crate::consiglio::readable(car, &v);
            assert_eq!(l.len(), tips, "{car}");
            assert!(l.iter().all(|(id, x)| item(car, id).unwrap().same(a[*id], *x)), "{car}");

            let mut s = Shelf::default();
            let n = |track, v| Now { car, ..now(track, v, T + FRESH + 60) };
            s.learn(car, 5, "Monza", false, T, &v);
            // un solo setup: la seconda base è calcolata, e «sicura» ha un grado in più
            let j = s.json(&n(9, &v));
            let deg = |x: i32| item(car, "rw").unwrap().show(x as f64);
            assert_eq!((&j["two"]["rows"], &j["two"]["made"]), (&json!([["Ala posteriore", deg(8), deg(6)]]), &json!(true)), "{car}");
            assert!(s.ensure(car, 5, T + FRESH + 60, &[]));
            s.set("variant", "safe", &n(5, &v));
            let j = s.json(&n(5, &v));
            assert_eq!((row(&j, "Ala posteriore")["value"].clone(), row(&j, "Ripartizione dei freni")["value"].clone()), (json!(deg(9)), json!("52,5%")), "{car}");
            s.learn(car, 6, "Daytona", false, T, &gt3(car, "3", true));
            assert_eq!(s.json(&n(9, &v))["two"]["from"], json!(["come a Monza", "come a Daytona"]), "{car}");
        }
        assert_eq!(item(MERCEDES, "farb").unwrap().show(3.0), "D4");
    }

    #[test]
    fn sfl_scheda() {
        let v = sfl(2, 20, 23, 11, false);
        let a = sheet_of(SFL, &v).unwrap();
        // in inglese e in italiano è lo stesso setup
        assert_eq!(Some(&a), sheet_of(SFL, &sfl(2, 20, 23, 11, true)).as_ref());
        let show = |id: &str| item(SFL, id).unwrap().show(a[id]);
        assert_eq!(["pack", "farb", "rarb", "ramps", "gears", "fspr", "fpre", "fgur"].map(show), ["High DF", "2-3", "Position 2", "45 coast/80 drive", "Extra Short", "14,16 mm", "−0,025 giri", "None"]);
        // barre di torsione vicine non sono la stessa
        assert!(!item(SFL, "fspr").unwrap().same(14.16, 14.12) && !item(F4, "push").unwrap().same(7.0, 7.1));
        for (it, n) in [(false, 14), (true, 14)] {
            let l = crate::consiglio::readable(SFL, &sfl(2, 20, 23, 11, it));
            assert_eq!(l.len(), n);
            assert!(l.iter().all(|(id, x)| item(SFL, id).unwrap().same(a[*id], *x)));
        }
        // la Ligier in italiano
        let mut w = ligier("HDF", "Acceso", "11.5°");
        w.insert("Chassis > Front > ArbSetting".into(), "Media".into());
        assert_eq!(sheet_of(LIGIER, &w), sheet_of(LIGIER, &ligier("HDF", "On", "11.5°")));

        let mut s = Shelf::default();
        s.learn(SFL, 5, "Suzuka", false, T, &v);
        let n = |v| Now { car: SFL, ..now(5, v, T + FRESH + 60) };
        assert!(s.ensure(SFL, 5, T + FRESH + 60, &[]));
        s.set("variant", "safe", &n(&v));
        let j = s.json(&n(&v));
        assert_eq!((row(&j, "Flap anteriore")["value"].clone(), row(&j, "Ripartizione dei freni")["value"].clone(), &j["tot"]), (json!("19°"), json!("58,5%"), &json!(SFL_ITEMS.len() - 1)));
    }

    #[test]
    fn sfl_dai_riassunti() {
        let d = |track: i64, name: &str, at: u64, v: Values| Diag { car_id: SFL, track_id: track, track: name.into(), at: at as i64, laps: 5, values: v, ..Default::default() };
        let day = 86_400;
        let runs = [
            d(1, "Okayama", T, sfl(2, 24, 25, 14, false)),
            d(2, "Interlagos", T + day, sfl(2, 20, 23, 11, false)),
            d(2, "Interlagos", T + 2 * day, sfl(2, 20, 23, 11, true)),
            d(3, "Atlanta", T + 3 * day, sfl(2, 18, 21, 7, false)),
            d(4, "Messico", T + 4 * day, sfl(1, 11, 19, 10, false)),
            Diag { car_id: F4, ..d(6, "Monza", T, raw(0, 0, false)) },
        ];
        let mut s = Shelf::default();
        assert!(s.learn_runs(&runs) && !s.learn_runs(&runs));
        assert_eq!((s.bases.len(), s.bases.iter().find(|b| b.track == 2).unwrap().n), (4, 2));
        let v = sfl(2, 20, 23, 11, false);
        let n = |t| Now { car: SFL, ..now(t, &v, T + 9 * day) };
        let j = s.json(&n(9));
        assert_eq!((&j["two"]["made"], &j["two"]["names"]), (&json!(false), &json!(NAMES)));
        assert_eq!(j["two"]["from"], json!(["come a Interlagos", "come a Messico"]));
        assert!(j["others"].as_array().unwrap().iter().any(|o| o[1] == "Okayama, setup usato (24°, 25°)"));
        s.ensure(SFL, 2, T + 9 * day, &[]);
        assert_eq!(s.json(&n(2))["why"], "Quello con cui hai girato qui (2 uscite). Non so se era fisso o libero.");
        // con sette piste gli estremi non fanno da base
        let mut z = Shelf::default();
        z.learn_runs(&[(1, 39), (2, 34), (3, 33), (4, 32), (5, 31), (6, 28), (7, 27)].map(|(k, g)| d(k, &format!("P{k}"), T + k as u64, sfl(2, 20, g - 10, 10, false))));
        let two = z.json(&n(9))["two"]["from"].clone();
        assert!(two[0] != "come a P1" && two[1] != "come a P7", "{two}");
        // appena si vede dal vivo si sa: fisso o libero
        s.learn(SFL, 2, "Interlagos", true, T + 10 * day, &v);
        s.learn(SFL, 1, "Okayama", false, T + 10 * day, &sfl(2, 24, 25, 14, false));
        assert!(s.bases.iter().filter(|b| b.track <= 2).all(|b| !b.unsure) && s.bases.len() == 4);
        // un solo setup, o tutti con lo stesso carico: niente basi
        let mut s = Shelf::default();
        s.learn_runs(&runs[..1]);
        assert!(s.json(&n(9))["two"].is_null());
        s.learn_runs(&[d(7, "Fuji", T, sfl(2, 20, 25, 14, false))]);
        assert!(s.json(&n(9))["two"].is_null());
    }

    /// Garage letti da iRacing (GARAGE = cartella con <carId>.yaml): la scheda e il consiglio li leggono per intero? DUMP per il sito
    #[test]
    #[ignore]
    fn garage_veri() {
        let mut out: Vec<Value> = vec![];
        for p in std::fs::read_dir(std::env::var("GARAGE").unwrap()).unwrap().flatten().map(|e| e.path()) {
            let car: i64 = p.file_stem().unwrap().to_str().unwrap().parse().unwrap();
            let v = crate::laprec::setup_values(&crate::irsdk::legacy_form(&format!("\n{}", std::fs::read_to_string(&p).unwrap())));
            let bad: Vec<&str> = items(car).iter().filter(|i| i.read(&v).is_none()).map(|i| i.id).collect();
            println!("{car}: {} valori, voci che non si leggono {bad:?}, auto riconosciuta {:?}, consiglio {}", v.len(), car_of(&v), crate::consiglio::readable(car, &v).len());
            let Some(mut s) = sheet_of(car, &v) else { continue };
            s.remove("fuel");
            let shown: serde_json::Map<String, Value> = items(car).iter().filter(|i| i.id != "fuel").map(|i| (i.id.to_string(), json!([i.name, i.page, i.show(s[i.id])]))).collect();
            println!("{}", shown.values().map(|x| format!("{} {}", x[0], x[2])).collect::<Vec<_>>().join(" · "));
            out.push(json!({ "car": car, "sheet": s, "shown": shown }));
        }
        std::fs::write(std::env::var("DUMP").unwrap(), serde_json::to_string(&out).unwrap()).unwrap();
    }

    /// Setup veri (COPIA dell'archivio delle uscite) come andrebbero al sito e come li scrive il programma, da confrontare con il sito
    #[test]
    #[ignore]
    fn schede_per_il_sito() {
        let j: Value = serde_json::from_str(&std::fs::read_to_string(std::env::var("COPIA").unwrap()).unwrap()).unwrap();
        let runs: Vec<Diag> = serde_json::from_value(j["runs"].clone()).unwrap();
        let mut out: Vec<Value> = vec![];
        let mut seen: Vec<(i64, i64, Sheet)> = vec![];
        for d in &runs {
            let Some(mut s) = sheet_of(d.car_id, &d.values) else { continue };
            assert_eq!(car_of(&d.values), Some(d.car_id));
            for (_, _, x) in seen.iter().filter(|x| (x.0, x.1) == (d.car_id, d.track_id)) {
                let n = apart_of(d.car_id, x, &s);
                if n > 0 {
                    println!("auto {} pista {}: {n} voci diverse", d.car_id, d.track_id);
                }
            }
            seen.push((d.car_id, d.track_id, s.clone()));
            s.remove("fuel");
            assert!(whole(d.car_id, &s));
            let shown: serde_json::Map<String, Value> = items(d.car_id).iter().filter(|i| i.id != "fuel").map(|i| (i.id.to_string(), json!([i.name, i.page, i.show(s[i.id])]))).collect();
            out.push(json!({ "car": d.car_id, "sheet": s, "shown": shown }));
        }
        println!("{} setup", out.len());
        std::fs::write(std::env::var("DUMP").unwrap(), serde_json::to_string(&out).unwrap()).unwrap();
    }
}
