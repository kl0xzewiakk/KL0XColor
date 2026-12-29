//! Colour values, their limits and the built-in presets.

pub struct Param {
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub min: i32,
    pub max: i32,
    pub default: i32,
}

const fn p(key: &'static str, label: &'static str, hint: &'static str, min: i32, max: i32, default: i32) -> Param {
    Param { key, label, hint, min, max, default }
}

pub const COUNT: usize = 6;
pub const PARAMS: [Param; COUNT] = [
    p("zywosc", "Żywość", "mocniejsze kolory, naturalna skóra", 0, 100, 50),
    p("nasycenie", "Nasycenie", "podkręca wszystko naraz", 0, 300, 100),
    p("gamma", "Gamma", "rozjaśnia cienie", 50, 250, 100),
    p("jasnosc", "Jasność", "cały obraz jaśniej lub ciemniej", -50, 50, 0),
    p("kontrast", "Kontrast", "różnica między czernią a bielą", 50, 200, 100),
    p("temperatura", "Temperatura", "zimne lub ciepłe barwy", -50, 50, 0),
];

/// Order: vibrance, saturation, gamma, brightness, contrast, warmth.
#[derive(Clone, Copy, PartialEq)]
pub struct Look(pub [i32; COUNT]);

pub const PRESETS: [(&str, Look); 8] = [
    ("Naturalny", Look([50, 100, 100, 0, 100, 0])),
    ("Żywy", Look([72, 105, 100, 0, 104, 0])),
    ("Neon", Look([90, 125, 105, 0, 108, -4])),
    ("Ultra", Look([100, 170, 105, 0, 110, 0])),
    ("Jasne cienie", Look([70, 110, 145, 4, 104, 0])),
    ("Mróz", Look([75, 110, 105, 0, 106, -18])),
    ("Zachód", Look([78, 112, 104, 0, 104, 18])),
    ("Noir", Look([50, 0, 100, 0, 118, 0])),
];

impl Look {
    pub fn set(&mut self, i: usize, v: i32) {
        self.0[i] = v.clamp(PARAMS[i].min, PARAMS[i].max);
    }

    pub fn parse(s: &str) -> Look {
        let mut look = PRESETS[0].1;
        for (i, part) in s.split(',').take(COUNT).enumerate() {
            if let Ok(v) = part.trim().parse() {
                look.set(i, v);
            }
        }
        look
    }

    pub fn serialize(&self) -> String {
        self.0.map(|v| v.to_string()).join(",")
    }

    pub fn saturation(&self) -> f64 {
        self.0[1] as f64 / 100.0
    }

    /// Saturation that stands in for vibrance when there is no NVIDIA driver.
    pub fn emulated_saturation(&self) -> f64 {
        let v = (self.0[0] - 50) as f64 / 50.0;
        self.saturation() * (1.0 + v * if v > 0.0 { 0.8 } else { 1.0 })
    }

    /// Gamma, contrast and brightness for one channel value, 0..1.
    pub fn curve(&self, x: f64) -> f64 {
        let y = x.powf(100.0 / self.0[2] as f64);
        ((y - 0.5) * self.0[4] as f64 / 100.0 + 0.5 + self.0[3] as f64 / 200.0).clamp(0.0, 1.0)
    }

    /// Red, green, blue multipliers for the colour temperature.
    pub fn tint(&self) -> [f64; 3] {
        let w = self.0[5] as f64 / 100.0;
        [1.0 + w.min(0.0) * 0.8, 1.0 - w.abs() * 0.2, 1.0 - w.max(0.0) * 0.8]
    }
}

/// Lower case without Polish diacritics, so "Żywy" and "zywy" match.
pub fn fold(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'ą' => 'a', 'ć' => 'c', 'ę' => 'e', 'ł' => 'l', 'ń' => 'n', 'ó' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_look_changes_nothing() {
        let l = PRESETS[0].1;
        for i in 0..=255 {
            let x = i as f64 / 255.0;
            assert!((l.curve(x) - x).abs() < 1e-9);
        }
        assert_eq!(l.tint(), [1.0; 3]);
        assert_eq!(l.emulated_saturation(), 1.0);
    }

    #[test]
    fn parse_clamps_and_round_trips() {
        assert_eq!(Look::parse("900,-5,x").0, [100, 0, 100, 0, 100, 0]);
        for (_, l) in PRESETS {
            assert!(Look::parse(&l.serialize()) == l);
        }
    }

    #[test]
    fn fold_strips_polish_letters() {
        assert_eq!(fold(" Żywość "), "zywosc");
        assert_eq!(fold("ZACHÓD"), "zachod");
    }
}
