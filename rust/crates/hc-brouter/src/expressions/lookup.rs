//! Table des tags (`lookups.dat`) d'un contexte : noms, valeurs et alias
//! (`BExpressionMetaData.java`, `BExpressionLookupValue.java`, partie méta de `BExpressionContext`).

use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct LookupValue {
    pub value: String,
    pub aliases: Vec<String>,
}

impl LookupValue {
    fn new(v: &str) -> Self {
        Self { value: v.to_string(), aliases: Vec::new() }
    }

    fn matches(&self, s: &str) -> bool {
        self.value == s || self.aliases.iter().any(|a| a == s)
    }
}

/// Noms de tags et valeurs connues d'un contexte (`way` ou `node`).
#[derive(Clone, Debug, Default)]
pub struct LookupTable {
    pub names: Vec<String>,
    pub values: Vec<Vec<LookupValue>>,
    numbers: HashMap<String, usize>,
    parsed_lines: usize,
    fix_tags_written: bool,
}

impl LookupTable {
    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    pub fn name_idx(&self, name: &str) -> Option<usize> {
        self.numbers.get(name).copied()
    }

    /// Index d'une valeur (égalité stricte, sans les alias), comme `getLookupValueIdx`.
    pub fn value_idx(&self, name_idx: usize, value: &str) -> Option<usize> {
        self.values[name_idx].iter().position(|v| v.value == value)
    }

    fn add_value(&mut self, name: &str, value: &str) -> Option<usize> {
        let num = match self.numbers.get(name) {
            Some(&n) => n,
            None => {
                let n = self.values.len();
                self.numbers.insert(name.to_string(), n);
                self.names.push(name.to_string());
                self.values.push(vec![LookupValue::new(""), LookupValue::new("unknown")]);
                n
            }
        };
        let values = &mut self.values[num];
        if values.iter().any(|v| v.matches(value)) {
            return None;
        }
        if values.len() == 500 {
            return None;
        }
        values.push(LookupValue::new(value));
        Some(num)
    }

    fn parse_meta_line(&mut self, context: &str, line: &str) {
        self.parsed_lines += 1;
        let mut tk = line.split(' ').filter(|t| !t.is_empty());
        let (Some(mut name), Some(value)) = (tk.next(), tk.next()) else { return };
        if let Some(i) = name.find(';') {
            name = &name[..i];
        }
        if !self.fix_tags_written {
            self.fix_tags_written = true;
            match context {
                "way" => _ = self.add_value("reversedirection", "yes"),
                "node" => _ = self.add_value("nodeaccessgranted", "yes"),
                _ => {}
            }
        }
        if name == "reversedirection" || name == "nodeaccessgranted" {
            return;
        }
        if let Some(num) = self.add_value(name, value) {
            let v = self.values[num].last_mut().expect("valeur ajoutée");
            v.aliases.extend(tk.map(str::to_string));
        }
    }
}

/// Contenu de `lookups.dat` : versions et tables des contextes `way` et `node`.
#[derive(Clone, Debug)]
pub struct LookupMeta {
    pub lookup_version: i16,
    pub lookup_minor_version: i16,
    pub min_app_version: i16,
    pub way: LookupTable,
    pub node: LookupTable,
}

impl LookupMeta {
    pub fn parse(text: &str) -> Result<Self, String> {
        const CONTEXT: &str = "---context:";
        let mut m = Self {
            lookup_version: -1,
            lookup_minor_version: -1,
            min_app_version: -1,
            way: LookupTable::default(),
            node: LookupTable::default(),
        };
        let mut ctx: Option<&'static str> = None;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(c) = line.strip_prefix(CONTEXT) {
                ctx = match c {
                    "way" => Some("way"),
                    "node" => Some("node"),
                    _ => None,
                };
                continue;
            }
            let short = |s: &str| s.trim().parse::<i16>().map_err(|e| format!("{line}: {e}"));
            if let Some(v) = line.strip_prefix("---lookupversion:") {
                m.lookup_version = short(v)?;
            } else if let Some(v) = line.strip_prefix("---minorversion:") {
                m.lookup_minor_version = short(v)?;
            } else if let Some(v) = line.strip_prefix("---minappversion:") {
                m.min_app_version = short(v)?;
            } else if line.starts_with("---readvarlength") {
            } else if let Some(c) = ctx {
                let t = if c == "way" { &mut m.way } else { &mut m.node };
                t.parse_meta_line(c, line);
            }
        }
        for (name, t) in [("way", &m.way), ("node", &m.node)] {
            if t.parsed_lines == 0 {
                return Err(format!("lookup table does not contain data for context {name} (old version?)"));
            }
        }
        Ok(m)
    }
}

/// `Float.toString` de Java pour les valeurs numériques des tags (`(val - 1000) / 100f`).
pub fn java_float_to_string(v: f32) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let a = v.abs();
    if a != 0.0 && !(1e-3..1e7).contains(&a) {
        // Notation scientifique Java : mantisse avec au moins une décimale, « E », exposant.
        let s = format!("{v:e}");
        let (mant, exp) = s.split_once('e').expect("format {:e}");
        let mant = if mant.contains('.') { mant.to_string() } else { format!("{mant}.0") };
        return format!("{mant}E{exp}");
    }
    let s = format!("{v}");
    if s.contains('.') { s } else { format!("{s}.0") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flottants_comme_java() {
        assert_eq!(java_float_to_string(50.0), "50.0");
        assert_eq!(java_float_to_string(3.5), "3.5");
        assert_eq!(java_float_to_string(0.3), "0.3");
        assert_eq!(java_float_to_string(1e7), "1.0E7");
    }

    #[test]
    fn lookups_dat_de_l_app() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/assets/routing/lookups.dat")).unwrap();
        let m = LookupMeta::parse(&text).unwrap();
        assert_eq!(m.lookup_version, 11);
        assert_eq!(m.way.names[0], "reversedirection");
        assert_eq!(m.way.names[1], "highway");
        assert_eq!(m.way.values[1][2].value, "residential");
        assert_eq!(m.node.names[0], "nodeaccessgranted");
        let road = m.way.value_idx(1, "road").unwrap();
        assert_eq!(m.way.values[1][road].aliases, ["yes"]);
    }
}
