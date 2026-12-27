/// Notes are MIDI numbers, lowest string first (E2 = 40, A4 = 69).
pub struct Tuning {
    pub name: &'static str,
    pub notes: &'static [u8],
}

pub struct Instrument {
    pub name: &'static str,
    pub tunings: &'static [Tuning],
}

const fn t(name: &'static str, notes: &'static [u8]) -> Tuning {
    Tuning { name, notes }
}

pub const INSTRUMENTS: &[Instrument] = &[
    Instrument {
        name: "Guitar",
        tunings: &[
            t("Standard", &[40, 45, 50, 55, 59, 64]),
            t("Drop D", &[38, 45, 50, 55, 59, 64]),
            t("Half step down (Eb standard)", &[39, 44, 49, 54, 58, 63]),
            t("Full step down (D standard)", &[38, 43, 48, 53, 57, 62]),
            t("C# standard", &[37, 42, 47, 52, 56, 61]),
            t("C standard", &[36, 41, 46, 51, 55, 60]),
            t("B standard", &[35, 40, 45, 50, 54, 59]),
            t("Bb standard", &[34, 39, 44, 49, 53, 58]),
            t("A standard", &[33, 38, 43, 48, 52, 57]),
            t("Half step up (F standard)", &[41, 46, 51, 56, 60, 65]),
            t("Full step up (F# standard)", &[42, 47, 52, 57, 61, 66]),
            t("Drop C#", &[37, 44, 49, 54, 58, 63]),
            t("Drop C", &[36, 43, 48, 53, 57, 62]),
            t("Drop B", &[35, 42, 47, 52, 56, 61]),
            t("Drop A#", &[34, 41, 46, 51, 55, 60]),
            t("Drop A", &[33, 40, 45, 50, 54, 59]),
            t("Drop G#", &[32, 39, 44, 49, 53, 58]),
            t("Drop G", &[31, 38, 43, 48, 52, 57]),
            t("Double drop D", &[38, 45, 50, 55, 59, 62]),
            t("Double drop C#", &[37, 44, 49, 54, 58, 61]),
            t("Double drop C", &[36, 43, 48, 53, 57, 60]),
            t("Double drop B", &[35, 42, 47, 52, 56, 59]),
            t("DADGAD", &[38, 45, 50, 55, 57, 62]),
            t("DADGAD half step down", &[37, 44, 49, 54, 56, 61]),
            t("DADGAD full step down", &[36, 43, 48, 53, 55, 60]),
            t("Open A", &[40, 45, 52, 57, 61, 64]),
            t("Open A (slide)", &[40, 45, 49, 52, 57, 64]),
            t("Open B", &[35, 42, 47, 54, 59, 63]),
            t("Open C", &[36, 43, 48, 55, 60, 64]),
            t("Open C (D shape)", &[36, 43, 48, 52, 55, 60]),
            t("Open C#", &[37, 44, 49, 53, 56, 61]),
            t("Open D", &[38, 45, 50, 54, 57, 62]),
            t("Open Eb", &[39, 46, 51, 55, 58, 63]),
            t("Open E", &[40, 47, 52, 56, 59, 64]),
            t("Open F", &[41, 45, 48, 53, 60, 65]),
            t("Open F (G shape)", &[36, 41, 48, 53, 57, 60]),
            t("Open F#", &[37, 42, 49, 54, 58, 61]),
            t("Open G", &[38, 43, 50, 55, 59, 62]),
            t("Open G (dobro)", &[43, 47, 50, 55, 59, 62]),
            t("Open A minor", &[40, 45, 52, 57, 60, 64]),
            t("Open B minor", &[35, 42, 47, 54, 59, 62]),
            t("Open C minor", &[36, 43, 48, 55, 60, 63]),
            t("Open D minor", &[38, 45, 50, 53, 57, 62]),
            t("Open E minor", &[40, 47, 52, 55, 59, 64]),
            t("Open F minor", &[41, 48, 53, 56, 60, 65]),
            t("Open G minor", &[38, 43, 50, 55, 58, 62]),
            t("Open A7", &[40, 45, 49, 52, 55, 64]),
            t("Open D7", &[38, 45, 50, 54, 57, 60]),
            t("Open E7", &[40, 47, 50, 56, 59, 64]),
            t("Open G7", &[41, 43, 50, 55, 59, 62]),
            t("Open Dmaj7", &[38, 45, 50, 54, 57, 61]),
            t("Open C6", &[36, 45, 48, 55, 60, 64]),
            t("Open C6 (slack key)", &[36, 43, 48, 55, 57, 64]),
            t("Open D6", &[38, 45, 50, 54, 59, 62]),
            t("Open G6", &[38, 43, 50, 55, 59, 64]),
            t("Open Asus2", &[40, 45, 47, 52, 57, 64]),
            t("Open Asus4", &[40, 45, 50, 52, 57, 64]),
            t("Open Dsus2", &[38, 45, 50, 52, 57, 62]),
            t("Open Esus4", &[40, 45, 52, 57, 59, 64]),
            t("Open Gsus2", &[38, 43, 50, 55, 57, 62]),
            t("Open Gsus4 (G modal)", &[38, 43, 50, 55, 60, 62]),
            t("Taro patch wahine (G wahine)", &[38, 43, 50, 54, 59, 62]),
            t("C wahine", &[36, 43, 50, 55, 59, 62]),
            t("Mauna Loa C", &[36, 43, 52, 55, 57, 64]),
            t("Mauna Loa G", &[38, 43, 50, 50, 55, 59]),
            t("Double slack F", &[36, 41, 48, 52, 57, 60]),
            t("Orkney", &[36, 43, 50, 55, 60, 62]),
            t("Low C", &[36, 43, 50, 55, 57, 62]),
            t("Drop C with standard top", &[36, 43, 50, 55, 59, 64]),
            t("Admiral", &[36, 43, 50, 55, 59, 60]),
            t("Buzzard", &[36, 41, 48, 55, 58, 65]),
            t("Spirit", &[37, 45, 49, 56, 57, 64]),
            t("Papa-Papa", &[38, 45, 50, 50, 57, 62]),
            t("Bruce Palmer modal", &[40, 40, 52, 52, 59, 64]),
            t("FACGCE", &[41, 45, 48, 55, 60, 64]),
            t("DAEAC#E", &[38, 45, 52, 57, 61, 64]),
            t("Lute", &[40, 45, 50, 54, 59, 64]),
            t("All fourths", &[40, 45, 50, 55, 60, 65]),
            t("All fifths", &[36, 43, 50, 57, 64, 71]),
            t("New standard", &[36, 43, 50, 57, 64, 67]),
            t("Major thirds", &[40, 44, 48, 52, 56, 60]),
            t("Minor thirds", &[48, 51, 54, 57, 60, 63]),
            t("Augmented fourths", &[36, 42, 48, 54, 60, 66]),
            t("Nashville (high strung)", &[52, 57, 62, 67, 59, 64]),
        ],
    },
    Instrument {
        name: "7-string guitar",
        tunings: &[
            t("Standard", &[35, 40, 45, 50, 55, 59, 64]),
            t("Half step down (Bb standard)", &[34, 39, 44, 49, 54, 58, 63]),
            t("Full step down (A standard)", &[33, 38, 43, 48, 53, 57, 62]),
            t("G# standard", &[32, 37, 42, 47, 52, 56, 61]),
            t("G standard", &[31, 36, 41, 46, 51, 55, 60]),
            t("Half step up (C standard)", &[36, 41, 46, 51, 56, 60, 65]),
            t("Drop A", &[33, 40, 45, 50, 55, 59, 64]),
            t("Drop G#", &[32, 39, 44, 49, 54, 58, 63]),
            t("Drop G", &[31, 38, 43, 48, 53, 57, 62]),
            t("Drop F#", &[30, 37, 42, 47, 52, 56, 61]),
            t("Drop F", &[29, 36, 41, 46, 51, 55, 60]),
            t("Drop E", &[28, 35, 40, 45, 50, 54, 59]),
            t("Low C (choro)", &[36, 40, 45, 50, 55, 59, 64]),
            t("Low D", &[38, 40, 45, 50, 55, 59, 64]),
            t("High A", &[40, 45, 50, 55, 59, 64, 69]),
            t("Russian (open G)", &[38, 43, 47, 50, 55, 59, 62]),
            t("All fourths", &[35, 40, 45, 50, 55, 60, 65]),
        ],
    },
    Instrument {
        name: "8-string guitar",
        tunings: &[
            t("Standard", &[30, 35, 40, 45, 50, 55, 59, 64]),
            t("Half step down (F standard)", &[29, 34, 39, 44, 49, 54, 58, 63]),
            t("Full step down (E standard)", &[28, 33, 38, 43, 48, 53, 57, 62]),
            t("D# standard", &[27, 32, 37, 42, 47, 52, 56, 61]),
            t("D standard", &[26, 31, 36, 41, 46, 51, 55, 60]),
            t("Drop E", &[28, 35, 40, 45, 50, 55, 59, 64]),
            t("Drop D#", &[27, 34, 39, 44, 49, 54, 58, 63]),
            t("Drop D", &[26, 33, 38, 43, 48, 53, 57, 62]),
            t("Drop C#", &[25, 32, 37, 42, 47, 52, 56, 61]),
            t("Drop C", &[24, 31, 36, 41, 46, 51, 55, 60]),
            t("High A", &[35, 40, 45, 50, 55, 59, 64, 69]),
            t("All fourths", &[30, 35, 40, 45, 50, 55, 60, 65]),
        ],
    },
    Instrument {
        name: "9-string guitar",
        tunings: &[
            t("Standard", &[25, 30, 35, 40, 45, 50, 55, 59, 64]),
            t("Half step down (C standard)", &[24, 29, 34, 39, 44, 49, 54, 58, 63]),
            t("Drop B", &[23, 30, 35, 40, 45, 50, 55, 59, 64]),
            t("Drop A#", &[22, 29, 34, 39, 44, 49, 54, 58, 63]),
        ],
    },
    Instrument {
        name: "12-string guitar",
        tunings: &[
            t("Standard", &[40, 52, 45, 57, 50, 62, 55, 67, 59, 59, 64, 64]),
            t("Half step down (Eb standard)", &[39, 51, 44, 56, 49, 61, 54, 66, 58, 58, 63, 63]),
            t("Full step down (D standard)", &[38, 50, 43, 55, 48, 60, 53, 65, 57, 57, 62, 62]),
            t("C# standard", &[37, 49, 42, 54, 47, 59, 52, 64, 56, 56, 61, 61]),
            t("C standard", &[36, 48, 41, 53, 46, 58, 51, 63, 55, 55, 60, 60]),
            t("Drop D", &[38, 50, 45, 57, 50, 62, 55, 67, 59, 59, 64, 64]),
            t("Drop C", &[36, 48, 43, 55, 48, 60, 53, 65, 57, 57, 62, 62]),
            t("Double drop D", &[38, 50, 45, 57, 50, 62, 55, 67, 59, 59, 62, 62]),
            t("DADGAD", &[38, 50, 45, 57, 50, 62, 55, 67, 57, 57, 62, 62]),
            t("Open C", &[36, 48, 43, 55, 48, 60, 55, 67, 60, 60, 64, 64]),
            t("Open D", &[38, 50, 45, 57, 50, 62, 54, 66, 57, 57, 62, 62]),
            t("Open E", &[40, 52, 47, 59, 52, 64, 56, 68, 59, 59, 64, 64]),
            t("Open G", &[38, 50, 43, 55, 50, 62, 55, 67, 59, 59, 62, 62]),
        ],
    },
    Instrument {
        name: "Baritone guitar",
        tunings: &[
            t("B standard", &[35, 40, 45, 50, 54, 59]),
            t("Bb standard", &[34, 39, 44, 49, 53, 58]),
            t("A standard", &[33, 38, 43, 48, 52, 57]),
            t("C standard", &[36, 41, 46, 51, 55, 60]),
            t("Drop A", &[33, 40, 45, 50, 54, 59]),
            t("Drop G", &[31, 38, 43, 48, 52, 57]),
            t("Drop B", &[35, 42, 47, 52, 56, 61]),
            t("Open B", &[35, 42, 47, 51, 54, 59]),
            t("Open A", &[33, 40, 45, 49, 52, 57]),
        ],
    },
    Instrument {
        name: "Tenor guitar",
        tunings: &[
            t("Standard", &[48, 55, 62, 69]),
            t("Chicago", &[50, 55, 59, 64]),
            t("Irish (octave)", &[43, 50, 57, 64]),
            t("Plectrum", &[48, 55, 59, 62]),
            t("Open G", &[50, 55, 59, 62]),
            t("Open D", &[50, 57, 62, 66]),
        ],
    },
    Instrument {
        name: "Guitalele / requinto",
        tunings: &[
            t("Standard", &[45, 50, 55, 60, 64, 69]),
            t("Drop G", &[43, 50, 55, 60, 64, 69]),
            t("Half step down", &[44, 49, 54, 59, 63, 68]),
        ],
    },
    Instrument {
        name: "Resonator (dobro)",
        tunings: &[
            t("Open G", &[43, 47, 50, 55, 59, 62]),
            t("Open G (low)", &[38, 43, 50, 55, 59, 62]),
            t("Open D", &[38, 45, 50, 54, 57, 62]),
            t("Open E", &[40, 47, 52, 56, 59, 64]),
            t("Open A", &[45, 49, 52, 57, 61, 64]),
        ],
    },
    Instrument {
        name: "Lap steel",
        tunings: &[
            t("C6", &[48, 52, 55, 57, 60, 64]),
            t("A6", &[49, 52, 54, 57, 61, 64]),
            t("Open A", &[45, 49, 52, 57, 61, 64]),
            t("Open D", &[38, 45, 50, 54, 57, 62]),
            t("Open E", &[40, 47, 52, 56, 59, 64]),
            t("Open G", &[43, 47, 50, 55, 59, 62]),
            t("E7", &[47, 50, 52, 56, 59, 64]),
            t("C6 (8-string)", &[45, 48, 52, 55, 57, 60, 64, 67]),
        ],
    },
    Instrument {
        name: "Pedal steel",
        tunings: &[
            t("E9 Nashville", &[47, 50, 52, 54, 56, 59, 64, 68, 63, 66]),
            t("C6 Texas", &[36, 41, 45, 48, 52, 55, 57, 60, 64, 67]),
        ],
    },
    Instrument {
        name: "Bass",
        tunings: &[
            t("Standard", &[28, 33, 38, 43]),
            t("Half step down (Eb standard)", &[27, 32, 37, 42]),
            t("Full step down (D standard)", &[26, 31, 36, 41]),
            t("C# standard", &[25, 30, 35, 40]),
            t("C standard", &[24, 29, 34, 39]),
            t("B standard (BEAD)", &[23, 28, 33, 38]),
            t("Half step up (F standard)", &[29, 34, 39, 44]),
            t("Tenor (ADGC)", &[33, 38, 43, 48]),
            t("Piccolo (octave up)", &[40, 45, 50, 55]),
            t("Drop D", &[26, 33, 38, 43]),
            t("Drop C#", &[25, 32, 37, 42]),
            t("Drop C", &[24, 31, 36, 41]),
            t("Drop B", &[23, 30, 35, 40]),
            t("Drop A#", &[22, 29, 34, 39]),
            t("Drop A", &[21, 28, 33, 38]),
            t("All fifths", &[24, 31, 38, 45]),
            t("Open A", &[28, 33, 40, 45]),
            t("Open G", &[26, 31, 38, 43]),
        ],
    },
    Instrument {
        name: "5-string bass",
        tunings: &[
            t("Standard", &[23, 28, 33, 38, 43]),
            t("High C", &[28, 33, 38, 43, 48]),
            t("Half step down (Bb standard)", &[22, 27, 32, 37, 42]),
            t("Full step down (A standard)", &[21, 26, 31, 36, 41]),
            t("Half step up (C standard)", &[24, 29, 34, 39, 44]),
            t("Drop A", &[21, 28, 33, 38, 43]),
            t("Drop G#", &[20, 27, 32, 37, 42]),
            t("Drop G", &[19, 26, 31, 36, 41]),
        ],
    },
    Instrument {
        name: "6-string bass",
        tunings: &[
            t("Standard", &[23, 28, 33, 38, 43, 48]),
            t("Half step down", &[22, 27, 32, 37, 42, 47]),
            t("Full step down", &[21, 26, 31, 36, 41, 46]),
            t("Drop A", &[21, 28, 33, 38, 43, 48]),
        ],
    },
    Instrument {
        name: "Bass VI",
        tunings: &[
            t("Standard", &[28, 33, 38, 43, 47, 52]),
            t("Drop D", &[26, 33, 38, 43, 47, 52]),
            t("Half step down", &[27, 32, 37, 42, 46, 51]),
        ],
    },
    Instrument {
        name: "Double bass",
        tunings: &[
            t("Standard", &[28, 33, 38, 43]),
            t("Solo", &[30, 35, 40, 45]),
            t("C extension", &[24, 33, 38, 43]),
            t("All fifths", &[24, 31, 38, 45]),
            t("5-string (low B)", &[23, 28, 33, 38, 43]),
        ],
    },
    Instrument {
        name: "Ukulele",
        tunings: &[
            t("Standard (GCEA)", &[67, 60, 64, 69]),
            t("Low G", &[55, 60, 64, 69]),
            t("Half step down", &[66, 59, 63, 68]),
            t("Full step down", &[65, 58, 62, 67]),
            t("D tuning (ADF#B)", &[69, 62, 66, 71]),
            t("D tuning, low A", &[57, 62, 66, 71]),
            t("Slack key (open C)", &[67, 60, 64, 67]),
            t("Baritone", &[50, 55, 59, 64]),
        ],
    },
    Instrument {
        name: "Baritone ukulele",
        tunings: &[
            t("Standard (DGBE)", &[50, 55, 59, 64]),
            t("High D", &[62, 55, 59, 64]),
            t("Open G", &[50, 55, 59, 62]),
            t("Low G (GCEA)", &[55, 60, 64, 69]),
        ],
    },
    Instrument {
        name: "Bass ukulele",
        tunings: &[
            t("Standard", &[28, 33, 38, 43]),
            t("Drop D", &[26, 33, 38, 43]),
        ],
    },
    Instrument {
        name: "Violin",
        tunings: &[
            t("Standard", &[55, 62, 69, 76]),
            t("Half step down", &[54, 61, 68, 75]),
            t("Full step down", &[53, 60, 67, 74]),
            t("Cross A (AEAE)", &[57, 64, 69, 76]),
            t("Cross G (GDGD)", &[55, 62, 67, 74]),
            t("High bass (ADAE)", &[57, 62, 69, 76]),
            t("Calico (AEAC#)", &[57, 64, 69, 73]),
            t("GDAD", &[55, 62, 69, 74]),
            t("Dead man's (DDAD)", &[50, 62, 69, 74]),
            t("EDAE", &[52, 62, 69, 76]),
            t("5-string", &[48, 55, 62, 69, 76]),
        ],
    },
    Instrument {
        name: "Viola",
        tunings: &[
            t("Standard", &[48, 55, 62, 69]),
            t("Half step down", &[47, 54, 61, 68]),
        ],
    },
    Instrument {
        name: "Cello",
        tunings: &[
            t("Standard", &[36, 43, 50, 57]),
            t("CGDG (Bach suite 5)", &[36, 43, 50, 55]),
            t("BF#DA (Kodály)", &[35, 42, 50, 57]),
            t("Half step down", &[35, 42, 49, 56]),
        ],
    },
    Instrument {
        name: "Hardanger fiddle",
        tunings: &[
            t("Standard (ADAE)", &[57, 62, 69, 76]),
            t("Low bass (GDAE)", &[55, 62, 69, 76]),
            t("Troll (AEAC#)", &[57, 64, 69, 73]),
        ],
    },
    Instrument {
        name: "Bass viol",
        tunings: &[
            t("Standard", &[38, 43, 48, 52, 57, 62]),
            t("7-string", &[33, 38, 43, 48, 52, 57, 62]),
        ],
    },
    Instrument {
        name: "Tenor viol",
        tunings: &[
            t("Standard", &[43, 48, 53, 57, 62, 67]),
        ],
    },
    Instrument {
        name: "Treble viol",
        tunings: &[
            t("Standard", &[50, 55, 60, 64, 69, 74]),
        ],
    },
    Instrument {
        name: "Mandolin",
        tunings: &[
            t("Standard", &[55, 62, 69, 76]),
            t("Half step down", &[54, 61, 68, 75]),
            t("Cross A (AEAE)", &[57, 64, 69, 76]),
            t("Cross G (GDGD)", &[55, 62, 67, 74]),
            t("ADAE", &[57, 62, 69, 76]),
            t("GDAD", &[55, 62, 69, 74]),
            t("Open G (GDGB)", &[55, 62, 67, 71]),
        ],
    },
    Instrument {
        name: "Mandola",
        tunings: &[
            t("Standard", &[48, 55, 62, 69]),
        ],
    },
    Instrument {
        name: "Octave mandolin",
        tunings: &[
            t("Standard", &[43, 50, 57, 64]),
            t("GDAD", &[43, 50, 57, 62]),
            t("ADAD", &[45, 50, 57, 62]),
            t("GDGD", &[43, 50, 55, 62]),
        ],
    },
    Instrument {
        name: "Mandocello",
        tunings: &[
            t("Standard", &[36, 43, 50, 57]),
        ],
    },
    Instrument {
        name: "Irish bouzouki",
        tunings: &[
            t("GDAD", &[43, 50, 57, 62]),
            t("GDAE", &[43, 50, 57, 64]),
            t("ADAD", &[45, 50, 57, 62]),
            t("GDGD", &[43, 50, 55, 62]),
        ],
    },
    Instrument {
        name: "Greek bouzouki",
        tunings: &[
            t("Standard (CFAD)", &[48, 53, 57, 62]),
            t("Three-course (DAD)", &[50, 57, 62]),
        ],
    },
    Instrument {
        name: "Cittern",
        tunings: &[
            t("DGDAD", &[38, 43, 50, 57, 62]),
            t("CGDAE", &[36, 43, 50, 57, 64]),
        ],
    },
    Instrument {
        name: "Banjo",
        tunings: &[
            t("Open G", &[67, 50, 55, 59, 62]),
            t("Double C", &[67, 48, 55, 60, 62]),
            t("Drop C", &[67, 48, 55, 59, 62]),
            t("Open C", &[67, 48, 55, 60, 64]),
            t("Sawmill (G modal)", &[67, 50, 55, 60, 62]),
            t("Open G minor", &[67, 50, 55, 58, 62]),
            t("Open D", &[66, 50, 54, 57, 62]),
            t("Open D (high A)", &[69, 50, 54, 57, 62]),
            t("Open D minor", &[65, 50, 53, 57, 62]),
            t("Double D", &[69, 50, 57, 62, 64]),
            t("Open A", &[69, 52, 57, 61, 64]),
            t("A modal", &[69, 52, 57, 62, 64]),
            t("Willie Moore", &[67, 50, 55, 57, 62]),
            t("Cumberland Gap", &[67, 52, 57, 62, 64]),
            t("Long neck (open E)", &[64, 47, 52, 56, 59]),
        ],
    },
    Instrument {
        name: "Tenor banjo",
        tunings: &[
            t("Standard", &[48, 55, 62, 69]),
            t("Irish (GDAE)", &[43, 50, 57, 64]),
            t("Chicago", &[50, 55, 59, 64]),
        ],
    },
    Instrument {
        name: "Plectrum banjo",
        tunings: &[
            t("Standard", &[48, 55, 59, 62]),
            t("Open G", &[50, 55, 59, 62]),
            t("Chicago", &[50, 55, 59, 64]),
        ],
    },
    Instrument {
        name: "6-string banjo",
        tunings: &[
            t("Standard", &[40, 45, 50, 55, 59, 64]),
            t("Drop D", &[38, 45, 50, 55, 59, 64]),
            t("Open G", &[38, 43, 50, 55, 59, 62]),
        ],
    },
    Instrument {
        name: "Appalachian dulcimer",
        tunings: &[
            t("DAD", &[50, 57, 62]),
            t("DAA", &[50, 57, 57]),
            t("DAC", &[50, 57, 60]),
            t("CGC", &[48, 55, 60]),
            t("CGG", &[48, 55, 55]),
        ],
    },
    Instrument {
        name: "Strumstick",
        tunings: &[
            t("GDG", &[55, 62, 67]),
        ],
    },
    Instrument {
        name: "Cigar box guitar",
        tunings: &[
            t("Open G (GDG)", &[43, 50, 55]),
            t("Open G (GDGB)", &[43, 50, 55, 59]),
            t("Open A (AEA)", &[45, 52, 57]),
            t("Open D (DAD)", &[50, 57, 62]),
            t("Open E (EBE)", &[40, 47, 52]),
        ],
    },
    Instrument {
        name: "Balalaika (prima)",
        tunings: &[
            t("Standard (EEA)", &[64, 64, 69]),
        ],
    },
    Instrument {
        name: "Domra",
        tunings: &[
            t("Standard (EAD)", &[64, 69, 74]),
        ],
    },
    Instrument {
        name: "Charango",
        tunings: &[
            t("Standard", &[67, 72, 64, 76, 69, 76]),
        ],
    },
    Instrument {
        name: "Cavaquinho",
        tunings: &[
            t("Brazilian (DGBD)", &[62, 67, 71, 74]),
            t("Portuguese (GGBD)", &[67, 67, 71, 74]),
            t("DGBE", &[62, 67, 71, 76]),
        ],
    },
    Instrument {
        name: "Venezuelan cuatro",
        tunings: &[
            t("Standard (ADF#B)", &[57, 62, 66, 59]),
        ],
    },
    Instrument {
        name: "Puerto Rican cuatro",
        tunings: &[
            t("Standard (BEADG)", &[47, 52, 57, 62, 67]),
        ],
    },
    Instrument {
        name: "Tres",
        tunings: &[
            t("C (GCE)", &[55, 60, 64]),
            t("D (ADF#)", &[57, 62, 66]),
        ],
    },
    Instrument {
        name: "Bajo sexto",
        tunings: &[
            t("Standard", &[40, 45, 50, 55, 60, 65]),
        ],
    },
    Instrument {
        name: "Vihuela (mariachi)",
        tunings: &[
            t("Standard", &[57, 62, 67, 59, 64]),
        ],
    },
    Instrument {
        name: "Guitarrón",
        tunings: &[
            t("Standard", &[33, 38, 43, 48, 52, 45]),
        ],
    },
    Instrument {
        name: "Viola caipira",
        tunings: &[
            t("Cebolão in D", &[45, 50, 54, 57, 62]),
            t("Cebolão in E", &[47, 52, 56, 59, 64]),
            t("Rio abaixo (open G)", &[43, 50, 55, 59, 62]),
        ],
    },
    Instrument {
        name: "Portuguese guitar",
        tunings: &[
            t("Lisbon", &[50, 57, 59, 64, 69, 71]),
            t("Coimbra", &[48, 55, 57, 62, 67, 69]),
        ],
    },
    Instrument {
        name: "Lute",
        tunings: &[
            t("Renaissance in G", &[43, 48, 53, 57, 62, 67]),
            t("Renaissance in A", &[45, 50, 55, 59, 64, 69]),
            t("Baroque (D minor)", &[45, 50, 53, 57, 62, 65]),
        ],
    },
    Instrument {
        name: "Oud",
        tunings: &[
            t("Arabic", &[36, 41, 45, 50, 55, 60]),
            t("Turkish", &[37, 42, 47, 52, 57, 62]),
        ],
    },
    Instrument {
        name: "Shamisen",
        tunings: &[
            t("Honchoshi", &[48, 53, 60]),
            t("Niagari", &[48, 55, 60]),
            t("Sansagari", &[48, 53, 58]),
        ],
    },
    Instrument {
        name: "Pipa",
        tunings: &[
            t("Standard (ADEA)", &[45, 50, 52, 57]),
        ],
    },
    Instrument {
        name: "Erhu",
        tunings: &[
            t("Standard (DA)", &[62, 69]),
        ],
    },
    Instrument {
        name: "Zhongruan",
        tunings: &[
            t("Standard (GDGD)", &[43, 50, 55, 62]),
        ],
    },
    Instrument {
        name: "Liuqin",
        tunings: &[
            t("Standard (GDGD)", &[55, 62, 67, 74]),
        ],
    },
];

/// A tuning made by the user.
#[derive(Clone, Debug, PartialEq)]
pub struct Custom {
    pub name: String,
    pub notes: Vec<u8>,
}

/// Where the user's own tunings are, as if they were an instrument after all others.
pub const CUSTOM: usize = INSTRUMENTS.len();
pub const CUSTOM_NAME: &str = "Custom";

/// The instrument's name, the tuning's name and its notes.
pub fn at(own: &[Custom], (i, j): (usize, usize)) -> (&str, &str, &[u8]) {
    match INSTRUMENTS.get(i) {
        Some(ins) => (ins.name, ins.tunings[j].name, ins.tunings[j].notes),
        None => (CUSTOM_NAME, &own[j].name, &own[j].notes),
    }
}

/// How many tunings instrument `i` has.
pub fn count(own: &[Custom], i: usize) -> usize {
    INSTRUMENTS.get(i).map_or(own.len(), |ins| ins.tunings.len())
}

/// One tuning a line: its notes, a tab and its name.
pub fn customs_to_text(own: &[Custom]) -> String {
    own.iter().map(|c| format!("{}\t{}\n", c.notes.iter().map(u8::to_string).collect::<Vec<_>>().join(" "), c.name)).collect()
}

pub fn customs_from_text(text: &str) -> Vec<Custom> {
    let custom = |line: &str| {
        let (notes, name) = line.split_once('\t')?;
        let notes = notes.split(' ').map(|n| n.parse().ok().filter(|n| NOTES.contains(n))).collect::<Option<Vec<u8>>>()?;
        (!name.is_empty()).then(|| Custom { name: name.into(), notes })
    };
    text.lines().filter_map(custom).collect()
}

/// The notes a string can have in the user's own tunings: C0 to E7.
pub const NOTES: std::ops::RangeInclusive<u8> = 12..=100;

/// `name` made fit to save: on one line, and unlike the names of the others.
pub fn free_name(name: &str, others: &[Custom]) -> String {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = if name.is_empty() { "My tuning".into() } else { name };
    let taken = |name: &str| others.iter().any(|c| c.name == name);
    if !taken(&name) {
        return name;
    }
    (2..).map(|n| format!("{name} {n}")).find(|name| !taken(name)).unwrap()
}

/// The string to tune after `note`, if there is one: from first to last, and each note once.
pub fn after(notes: &[u8], note: u8) -> Option<u8> {
    let i = notes.iter().position(|&n| n == note)?;
    (i + 1..notes.len()).find(|&j| !notes[..j].contains(&notes[j])).map(|j| notes[j])
}

/// A tuning by name, as positions change from version to version.
pub fn saved(own: &[Custom], choice: (usize, usize)) -> String {
    let (instrument, name, _) = at(own, choice);
    format!("{instrument}\n{name}")
}

/// The tuning `saved` gave this text for, unless it no longer exists.
pub fn find(own: &[Custom], text: &str) -> Option<(usize, usize)> {
    let (instrument, tuning) = text.split_once('\n')?;
    let i = (0..CUSTOM).find(|&i| INSTRUMENTS[i].name == instrument).or((instrument == CUSTOM_NAME).then_some(CUSTOM))?;
    Some((i, (0..count(own, i)).find(|&j| at(own, (i, j)).1 == tuning)?))
}

pub fn midi_hz(m: f32) -> f32 {
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

pub fn note_name(m: u8) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", N[m as usize % 12], m as i32 / 12 - 1)
}

/// Lower-case words; a sharp counts as part of its note.
fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '#').filter(|w| !w.is_empty()).map(String::from).collect()
}

/// (instrument, tuning) indices where every query word starts a word of the instrument, the tuning's
/// name or its notes ("dadgad", with sharps or flats). Best matches on the tuning's name come first.
pub fn search(own: &[Custom], query: &str) -> Vec<(usize, usize)> {
    const FLATS: [&str; 12] = ["c", "db", "d", "eb", "e", "f", "gb", "g", "ab", "a", "bb", "b"];
    let q = words(query);
    let phrase = q.join(" ");
    let mut found = Vec::new();
    for i in 0..=CUSTOM {
        for j in 0..count(own, i) {
            let (instrument, name, notes) = at(own, (i, j));
            let sharps: String = notes.iter().map(|&m| note_name(m).replace(|c: char| c.is_ascii_digit(), "")).collect();
            let flats: String = notes.iter().map(|&m| FLATS[m as usize % 12]).collect();
            let hay = words(&format!("{} {} {sharps} {flats}", instrument, name));
            if q.iter().all(|w| hay.iter().any(|h| h.starts_with(w.as_str()))) {
                let name = words(name).join(" ");
                let rank = if name == phrase { 0 } else if name.starts_with(&phrase) { 1 } else if name.contains(&phrase) { 2 } else { 3 };
                let partial = q.iter().filter(|w| !hay.contains(w)).count(); // "drop c" is not quite "Drop C#"
                found.push((rank, partial, i, j));
            }
        }
    }
    found.sort_unstable();
    found.into_iter().map(|(_, _, i, j)| (i, j)).collect()
}

#[test]
fn searching() {
    let top = |q: &str| search(&[], q).first().map(|&(i, j)| (INSTRUMENTS[i].name, INSTRUMENTS[i].tunings[j].name));
    assert_eq!(top("drop d"), Some(("Guitar", "Drop D")));
    assert_eq!(top(" DADGAD "), Some(("Guitar", "DADGAD")));
    assert_eq!(top("bass drop c"), Some(("Bass", "Drop C")));
    assert_eq!(top("ebabdbgbbbeb"), Some(("Guitar", "Half step down (Eb standard)")));
    assert_eq!(top("mandolin"), Some(("Mandolin", "Standard")));
    assert_eq!(top("zzz"), None);
}

#[test]
fn names() {
    assert_eq!(note_name(40), "E2");
    assert_eq!(note_name(69), "A4");
    assert!((midi_hz(40.0) - 82.407).abs() < 0.01);
}

#[test]
fn every_tuning_is_found_again() {
    for (i, ins) in INSTRUMENTS.iter().enumerate() {
        for j in 0..ins.tunings.len() {
            assert_eq!(find(&[], &saved(&[], (i, j))), Some((i, j)));
        }
    }
    for text in ["", "Guitar", "Guitar\nNo such tuning", "No such instrument\nStandard"] {
        assert_eq!(find(&[], text), None);
    }
}

#[test]
fn own_tunings() {
    let own = vec![Custom { name: "Joe's: low".into(), notes: vec![33, 40, 45] }, Custom { name: "Two".into(), notes: vec![69, 69] }];
    assert_eq!(customs_from_text(&customs_to_text(&own)), own);
    assert_eq!(customs_from_text("\n40 x\tBad\n200\tHigh\n40\t\nno tab"), []);
    assert_eq!(find(&own, &saved(&own, (CUSTOM, 1))), Some((CUSTOM, 1)));
    assert_eq!(find(&[], &saved(&own, (CUSTOM, 1))), None);
    assert_eq!(search(&own, "joe"), [(CUSTOM, 0)]);
    assert!(INSTRUMENTS.iter().all(|i| i.name != CUSTOM_NAME));
    assert_eq!(free_name(" Two\n", &own), "Two 2");
    assert_eq!(free_name("\t", &own), "My tuning");
}

#[test]
fn strings_in_turn() {
    assert_eq!(after(&[40, 45, 50], 40), Some(45));
    assert_eq!(after(&[40, 45, 50], 50), None);
    assert_eq!(after(&[40, 40, 45, 40, 50], 40), Some(45));
    assert_eq!(after(&[40, 40, 45, 40, 50], 45), Some(50));
}
