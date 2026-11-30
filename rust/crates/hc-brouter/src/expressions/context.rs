//! Contextes d'expressions d'un profil `.brf` (`BExpressionContext.java`, `BExpression.java`,
//! `BExpressionContextWay/Node.java`).
//!
//! Les expressions vivent dans une arène (`Vec<Expr>`) : un même nœud peut être partagé, comme en
//! Java (valeurs injectées, repli des constantes). Toute l'arithmétique est en `f32`.

use super::lookup::{LookupMeta, LookupTable, java_float_to_string};
use crate::codec::TagValueValidator;
use crate::util::bit_coder::BitReader;
use std::collections::HashMap;
use std::sync::Arc;

type ExprId = usize;

/// Résultats par jeu de tags : sorties du sens direct puis du sens inverse.
type ResultCache = rustc_hash::FxHashMap<Arc<[u8]>, Arc<[f32]>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Or,
    And,
    Not,
    Add,
    Multiply,
    Divide,
    Max,
    Equal,
    Greater,
    Min,
    Sub,
    Lesser,
    Xor,
    Switch,
    Assign,
    Lookup,
    Number,
    Variable,
    ForeignVariable,
    VariableGet,
}

#[derive(Clone, Debug)]
struct Expr {
    op: Op,
    op1: Option<ExprId>,
    op2: Option<ExprId>,
    op3: Option<ExprId>,
    number: f32,
    variable_idx: usize,
    lookup_name_idx: Option<usize>,
    lookup_values: Vec<i32>,
    do_not_change: bool,
}

impl Expr {
    fn new(op: Op) -> Self {
        Self {
            op,
            op1: None,
            op2: None,
            op3: None,
            number: 0.0,
            variable_idx: 0,
            lookup_name_idx: None,
            lookup_values: Vec::new(),
            do_not_change: false,
        }
    }

    fn number(v: f32) -> Self {
        Self { number: v, ..Self::new(Op::Number) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextKind {
    Way,
    Node,
}

impl ContextKind {
    fn name(self) -> &'static str {
        match self {
            Self::Way => "way",
            Self::Node => "node",
        }
    }

    fn build_in_names(self) -> &'static [&'static str] {
        match self {
            Self::Way => &[
                "costfactor",
                "turncost",
                "uphillcostfactor",
                "downhillcostfactor",
                "initialcost",
                "nodeaccessgranted",
                "initialclassifier",
                "trafficsourcedensity",
                "istrafficbackbone",
                "priorityclassifier",
                "classifiermask",
                "maxspeed",
                "uphillcost",
                "downhillcost",
                "uphillcutoff",
                "downhillcutoff",
                "uphillmaxslope",
                "downhillmaxslope",
                "uphillmaxslopecost",
                "downhillmaxslopecost",
            ],
            Self::Node => &["initialcost"],
        }
    }
}

/// Index des sorties de la voie (`BExpressionContextWay.getXxx`).
pub mod way_var {
    pub const COSTFACTOR: usize = 0;
    pub const TURNCOST: usize = 1;
    pub const UPHILL_COSTFACTOR: usize = 2;
    pub const DOWNHILL_COSTFACTOR: usize = 3;
    pub const INITIALCOST: usize = 4;
    pub const NODEACCESSGRANTED: usize = 5;
    pub const INITIALCLASSIFIER: usize = 6;
    pub const TRAFFICSOURCEDENSITY: usize = 7;
    pub const ISTRAFFICBACKBONE: usize = 8;
    pub const PRIORITYCLASSIFIER: usize = 9;
    pub const CLASSIFIERMASK: usize = 10;
    pub const MAXSPEED: usize = 11;
    pub const UPHILLCOST: usize = 12;
    pub const DOWNHILLCOST: usize = 13;
    pub const UPHILLCUTOFF: usize = 14;
    pub const DOWNHILLCUTOFF: usize = 15;
    pub const UPHILLMAXSLOPE: usize = 16;
    pub const DOWNHILLMAXSLOPE: usize = 17;
    pub const UPHILLMAXSLOPECOST: usize = 18;
    pub const DOWNHILLMAXSLOPECOST: usize = 19;
}

/// Erreur d'analyse d'un profil, avec la ligne comme en Java.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(pub String);

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ParseError {}

/// `Character.isWhitespace` de Java (sans les espaces insécables).
fn java_whitespace(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{1C}'..='\u{1F}')
        || (c.is_whitespace() && !matches!(c, '\u{A0}' | '\u{2007}' | '\u{202F}') && c != '\u{85}')
}

/// `Float.parseFloat` pour les jetons d'un profil (suffixe f/d toléré comme en Java).
pub fn java_parse_float(s: &str) -> Option<f32> {
    let t = s.trim_matches(|c: char| c <= ' ');
    let t = t.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(t);
    match t {
        "NaN" | "+NaN" | "-NaN" => return Some(f32::NAN),
        "Infinity" | "+Infinity" => return Some(f32::INFINITY),
        "-Infinity" => return Some(f32::NEG_INFINITY),
        _ => {}
    }
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+' | b'e' | b'E')) {
        return None;
    }
    t.parse::<f32>().ok()
}

struct Tokenizer<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    done: bool,
    linenr: usize,
    in_our_context: bool,
    context: String,
    model_class: Option<String>,
}

/// Contexte d'expressions `way` ou `node` (le contexte `global` est analysé dans chacun d'eux).
#[derive(Clone)]
pub struct ExpressionContext {
    pub kind: ContextKind,
    /// Versions de `lookups.dat` (contrôlées à l'ouverture des RD5).
    pub lookup_version: i16,
    pub lookup_minor_version: i16,
    lookup: LookupTable,
    lookup_idx_used: Vec<bool>,
    lookup_data: Vec<i32>,
    exprs: Vec<Expr>,
    list: Vec<ExprId>,
    variable_numbers: HashMap<String, usize>,
    last_assigned: Vec<Option<ExprId>>,
    variable_data: Vec<f32>,
    min_write_idx: usize,
    build_in_idx: Vec<Option<usize>>,
    pub expression_node_count: usize,
    pub model_class: Option<String>,
    pub no_start_ways: Vec<(usize, i32)>,
    decode_forbidden: bool,
    /// Résultats par jeu de tags : [sens direct | sens inverse], chacun `build_in_idx.len()` valeurs.
    cache: Option<ResultCache>,
    current_vars: Arc<[f32]>,
    current_offset: usize,
    /// Sorties courantes du contexte voisin (pour `way:xxx` dans le contexte des nœuds).
    foreign_vars: Vec<f32>,
    /// Empreinte du profil analysé (texte + valeurs injectées lues par le profil) : clé du cache de cases décodées.
    signature: u64,
}

impl ExpressionContext {
    pub fn new(kind: ContextKind, meta: &LookupMeta, cached: bool) -> Self {
        let lookup = match kind {
            ContextKind::Way => meta.way.clone(),
            ContextKind::Node => meta.node.clone(),
        };
        let n = lookup.len();
        Self {
            kind,
            lookup_version: meta.lookup_version,
            lookup_minor_version: meta.lookup_minor_version,
            lookup,
            lookup_idx_used: vec![false; n],
            lookup_data: vec![0; n],
            exprs: Vec::new(),
            list: Vec::new(),
            variable_numbers: HashMap::new(),
            last_assigned: Vec::new(),
            variable_data: Vec::new(),
            min_write_idx: 0,
            build_in_idx: Vec::new(),
            expression_node_count: 0,
            model_class: None,
            no_start_ways: Vec::new(),
            decode_forbidden: true,
            signature: 0,
            cache: cached.then(ResultCache::default),
            current_vars: Arc::from(Vec::new()),
            current_offset: 0,
            foreign_vars: Vec::new(),
        }
    }

    pub fn lookup(&self) -> &LookupTable {
        &self.lookup
    }

    /// Analyse le profil : contexte `global` (lecture seule, valeurs injectées `key_values`), puis le
    /// contexte propre. `foreign` = contexte des voies quand on analyse celui des nœuds.
    pub fn parse_profile(
        &mut self,
        profile: &str,
        key_values: &[(String, String)],
        mut foreign: Option<&mut ExpressionContext>,
    ) -> Result<(), ParseError> {
        let name = self.kind.name();
        let mut tk = Tokenizer::new(profile, "global");
        let mut global = Vec::new();
        for (k, v) in key_values {
            global.push(self.assign_from_key_value(k, v)?);
        }
        let parsed = self
            .parse_all(&mut tk, foreign.as_deref_mut())
            .map_err(|e| ParseError(format!("ParseException at line {}: {e}", tk.linenr)))?;
        global.extend(parsed);
        self.list = global;
        self.variable_data = vec![0.0; self.variable_numbers.len()];
        let dummy = vec![0; self.lookup.len()];
        self.lookup_data = dummy;
        self.evaluate_list();

        self.min_write_idx = self.variable_data.len();
        let mut tk = Tokenizer::new(profile, name);
        self.list = self.parse_all(&mut tk, foreign).map_err(|e| ParseError(format!("ParseException at line {}: {e}", tk.linenr)))?;
        if tk.model_class.is_some() {
            self.model_class = tk.model_class.clone();
        }
        self.build_in_idx = self.kind.build_in_names().iter().map(|n| self.variable_numbers.get(*n).copied()).collect();
        let read_only = std::mem::take(&mut self.variable_data);
        self.variable_data = vec![0.0; self.variable_numbers.len()];
        self.variable_data[..self.min_write_idx].copy_from_slice(&read_only[..self.min_write_idx]);
        if self.list.is_empty() {
            return Err(ParseError(format!("profile does not contain expressions for context {name} (old version?)")));
        }
        // Empreinte : seules les valeurs injectées que le profil mentionne peuvent changer le résultat.
        {
            use std::hash::{Hash, Hasher};
            let mut h = rustc_hash::FxHasher::default();
            name.hash(&mut h);
            self.lookup_version.hash(&mut h);
            profile.hash(&mut h);
            let mut used: Vec<&(String, String)> = key_values.iter().filter(|(k, _)| profile.contains(k.as_str())).collect();
            used.sort();
            used.hash(&mut h);
            self.signature = h.finish();
        }
        Ok(())
    }

    fn parse_all(&mut self, tk: &mut Tokenizer, mut foreign: Option<&mut ExpressionContext>) -> Result<Vec<ExprId>, String> {
        let mut out = Vec::new();
        while let Some(e) = self.parse(tk, 0, None, &mut foreign)? {
            out.push(e);
        }
        Ok(out)
    }

    fn variable_idx(&mut self, name: &str, create: bool) -> Option<usize> {
        if let Some(&n) = self.variable_numbers.get(name) {
            return Some(n);
        }
        if !create {
            return None;
        }
        let n = self.variable_numbers.len();
        self.variable_numbers.insert(name.to_string(), n);
        self.last_assigned.push(None);
        Some(n)
    }

    fn push(&mut self, e: Expr) -> ExprId {
        self.exprs.push(e);
        self.exprs.len() - 1
    }

    fn assign_from_key_value(&mut self, key: &str, value: &str) -> Result<ExprId, ParseError> {
        let v = java_parse_float(value).ok_or_else(|| ParseError(format!("bad number for {key}: {value}")))?;
        let idx = self.variable_idx(key, true).expect("création");
        let mut num = Expr::number(v);
        num.do_not_change = true;
        let op1 = self.push(num);
        let mut e = Expr::new(Op::Assign);
        e.variable_idx = idx;
        e.op1 = Some(op1);
        self.last_assigned[idx] = Some(op1);
        Ok(self.push(e))
    }

    fn parse(
        &mut self,
        tk: &mut Tokenizer,
        level: usize,
        optional: Option<&str>,
        foreign: &mut Option<&mut ExpressionContext>,
    ) -> Result<Option<ExprId>, String> {
        let Some(mut id) = self.parse_raw(tk, level, optional, foreign)? else { return Ok(None) };
        let e = self.exprs[id].clone();
        if e.op == Op::Assign {
            let op1 = e.op1.expect("assign a un opérande");
            if let Some(before) = self.last_assigned[e.variable_idx]
                && self.exprs[before].do_not_change
            {
                self.exprs[id].op1 = Some(before);
                self.exprs[before].do_not_change = false;
            }
            let assigned = self.exprs[id].op1.unwrap_or(op1);
            self.last_assigned[e.variable_idx] = Some(assigned);
        } else if e.op == Op::Variable {
            if let Some(ae) = self.last_assigned[e.variable_idx]
                && self.exprs[ae].op == Op::Number
            {
                id = ae;
            }
        } else {
            id = self.try_collapse(id);
            id = self.try_evaluate_constant(id);
        }
        if level == 0 {
            self.expression_node_count += self.mark_lookup_idx_used(id);
        }
        Ok(Some(id))
    }

    fn mark_lookup_idx_used(&mut self, id: ExprId) -> usize {
        let e = self.exprs[id].clone();
        let mut count = 1;
        if let Some(n) = e.lookup_name_idx {
            self.lookup_idx_used[n] = true;
        }
        for op in [e.op1, e.op2, e.op3].into_iter().flatten() {
            count += self.mark_lookup_idx_used(op);
        }
        count
    }

    fn expect_token(tk: &mut Tokenizer, expected: &str) -> Result<(), String> {
        match tk.next_token() {
            Some(t) if t == expected => Ok(()),
            t => Err(format!("unexpected token: {}, expected: {expected}", t.as_deref().unwrap_or("null"))),
        }
    }

    fn parse_raw(
        &mut self,
        tk: &mut Tokenizer,
        level: usize,
        optional: Option<&str>,
        foreign: &mut Option<&mut ExpressionContext>,
    ) -> Result<Option<ExprId>, String> {
        let mut brackets = false;
        let mut operator = tk.next_token();
        if optional.is_some() && operator.as_deref() == optional {
            operator = tk.next_token();
        }
        if operator.as_deref() == Some("(") {
            brackets = true;
            operator = tk.next_token();
        }
        let Some(operator) = operator else {
            return if level == 0 { Ok(None) } else { Err("unexpected end of file".into()) };
        };
        if level == 0 && operator != "assign" {
            return Err(format!("operator {operator} is invalid on toplevel (only 'assign' allowed)"));
        }
        let mut if_then_else = false;
        let binary = |s: &str| {
            Some(match s {
                "or" => Op::Or,
                "and" => Op::And,
                "multiply" => Op::Multiply,
                "divide" => Op::Divide,
                "add" => Op::Add,
                "max" => Op::Max,
                "min" => Op::Min,
                "equal" => Op::Equal,
                "greater" => Op::Greater,
                "sub" => Op::Sub,
                "lesser" => Op::Lesser,
                "xor" => Op::Xor,
                _ => return None,
            })
        };
        let (mut exp, nops) = if operator == "switch" {
            (Expr::new(Op::Switch), 3)
        } else if operator == "if" {
            if_then_else = true;
            (Expr::new(Op::Switch), 3)
        } else if let Some(op) = binary(&operator) {
            (Expr::new(op), 2)
        } else if operator == "assign" {
            if level > 0 {
                return Err("assign operator within expression".into());
            }
            let variable = tk.next_token().ok_or("unexpected end of file")?;
            if variable.contains('=') {
                return Err(format!("variable name cannot contain '=': {variable}"));
            }
            if variable.contains(':') {
                return Err(format!("cannot assign context-prefixed variable: {variable}"));
            }
            let mut e = Expr::new(Op::Assign);
            e.variable_idx = self.variable_idx(&variable, true).expect("création");
            if e.variable_idx < self.min_write_idx {
                return Err(format!("cannot assign to readonly variable {variable}"));
            }
            (e, 1)
        } else if operator == "not" {
            (Expr::new(Op::Not), 1)
        } else {
            (self.parse_elementary(&operator, foreign)?, 0)
        };

        if nops > 0 {
            let opt = if exp.op == Op::Assign { Some("=") } else { None };
            exp.op1 = self.parse(tk, level + 1, opt, foreign)?;
            if exp.op1.is_none() {
                return Err("unexpected end of file".into());
            }
        }
        if nops > 1 {
            if if_then_else {
                Self::expect_token(tk, "then")?;
            }
            exp.op2 = self.parse(tk, level + 1, None, foreign)?;
        }
        if nops > 2 {
            if if_then_else {
                Self::expect_token(tk, "else")?;
            }
            exp.op3 = self.parse(tk, level + 1, None, foreign)?;
        }
        if brackets {
            Self::expect_token(tk, ")")?;
        }
        Ok(Some(self.push(exp)))
    }

    fn parse_elementary(&mut self, operator: &str, foreign: &mut Option<&mut ExpressionContext>) -> Result<Expr, String> {
        if let Some(idx) = operator.find('=') {
            let (name, values) = (&operator[..idx], &operator[idx + 1..]);
            let mut e = Expr::new(Op::Lookup);
            let n = self.lookup.name_idx(name).ok_or_else(|| format!("unknown lookup name: {name}"))?;
            e.lookup_name_idx = Some(n);
            let toks: Vec<&str> = values.split('|').filter(|t| !t.is_empty()).collect();
            let toks = if toks.is_empty() { vec![""] } else { toks };
            for v in toks {
                let vi = self.lookup.value_idx(n, v).ok_or_else(|| format!("unknown lookup value: {v}"))?;
                e.lookup_values.push(vi as i32);
            }
            return Ok(e);
        }
        if let Some(idx) = operator.find(':') {
            if let Some(name) = operator.strip_prefix("v:") {
                let mut e = Expr::new(Op::VariableGet);
                e.lookup_name_idx = self.lookup.name_idx(name);
                return Ok(e);
            }
            let (context, varname) = (&operator[..idx], &operator[idx + 1..]);
            let f =
                foreign.as_deref_mut().filter(|f| f.kind.name() == context).ok_or_else(|| format!("unknown foreign context: {context}"))?;
            let mut e = Expr::new(Op::ForeignVariable);
            e.variable_idx = f.output_variable_index(varname, true)?.expect("doit exister");
            return Ok(e);
        }
        if let Some(idx) = self.variable_idx(operator, false) {
            let mut e = Expr::new(Op::Variable);
            e.variable_idx = idx;
            return Ok(e);
        }
        match operator {
            "true" => Ok(Expr::number(1.0)),
            "false" => Ok(Expr::number(0.0)),
            _ => java_parse_float(operator).map(Expr::number).ok_or_else(|| format!("unknown expression: {operator}")),
        }
    }

    fn try_collapse(&self, id: ExprId) -> ExprId {
        let e = &self.exprs[id];
        let num = |o: Option<ExprId>| o.map(|i| &self.exprs[i]).filter(|x| x.op == Op::Number);
        let (n1, n2) = (num(e.op1), num(e.op2));
        let (o1, o2, o3) = (e.op1.unwrap_or(id), e.op2.unwrap_or(id), e.op3.unwrap_or(id));
        match e.op {
            Op::Or => match (n1, n2) {
                (Some(a), _) => {
                    if a.number != 0.0 {
                        o1
                    } else {
                        o2
                    }
                }
                (_, Some(b)) => {
                    if b.number != 0.0 {
                        o2
                    } else {
                        o1
                    }
                }
                _ => id,
            },
            Op::And => match (n1, n2) {
                (Some(a), _) => {
                    if a.number == 0.0 {
                        o1
                    } else {
                        o2
                    }
                }
                (_, Some(b)) => {
                    if b.number == 0.0 {
                        o2
                    } else {
                        o1
                    }
                }
                _ => id,
            },
            Op::Add => match (n1, n2) {
                (Some(a), _) => {
                    if a.number == 0.0 {
                        o2
                    } else {
                        id
                    }
                }
                (_, Some(b)) => {
                    if b.number == 0.0 {
                        o1
                    } else {
                        id
                    }
                }
                _ => id,
            },
            Op::Switch => match n1 {
                Some(a) => {
                    if a.number == 0.0 {
                        o3
                    } else {
                        o2
                    }
                }
                None => id,
            },
            _ => id,
        }
    }

    fn try_evaluate_constant(&mut self, id: ExprId) -> ExprId {
        let e = &self.exprs[id];
        let is_num = |o: Option<ExprId>| o.is_none_or(|i| self.exprs[i].op == Op::Number);
        if e.op1.is_some() && is_num(e.op1) && is_num(e.op2) && is_num(e.op3) {
            let v = self.eval(id);
            return self.push(Expr::number(v));
        }
        id
    }

    /// `getOutputVariableIndex` : rang d'une variable parmi les sorties, ajoutée au besoin.
    pub fn output_variable_index(&mut self, name: &str, must_exist: bool) -> Result<Option<usize>, String> {
        let idx = self.variable_idx(name, false);
        match idx {
            None if must_exist => return Err(format!("unknown variable: {name}")),
            Some(i) if i < self.min_write_idx => return Err(format!("bad access to global variable: {name}")),
            _ => {}
        }
        if let Some(pos) = self.build_in_idx.iter().position(|&b| b == idx) {
            return Ok(Some(pos));
        }
        self.build_in_idx.push(idx);
        if let Some(c) = &mut self.cache {
            c.clear();
        }
        Ok(Some(self.build_in_idx.len() - 1))
    }

    // ---------- évaluation ----------

    fn eval(&mut self, id: ExprId) -> f32 {
        let e = &self.exprs[id];
        let (op, o1, o2, o3) = (e.op, e.op1, e.op2, e.op3);
        let b = |v: bool| if v { 1.0 } else { 0.0 };
        match op {
            Op::Or => b(self.eval(o1.unwrap()) != 0.0 || self.eval(o2.unwrap()) != 0.0),
            Op::Xor => {
                let a = self.eval(o1.unwrap()) != 0.0;
                b(a ^ (self.eval(o2.unwrap()) != 0.0))
            }
            Op::And => b(self.eval(o1.unwrap()) != 0.0 && self.eval(o2.unwrap()) != 0.0),
            Op::Add => self.eval(o1.unwrap()) + self.eval(o2.unwrap()),
            Op::Sub => self.eval(o1.unwrap()) - self.eval(o2.unwrap()),
            Op::Multiply => self.eval(o1.unwrap()) * self.eval(o2.unwrap()),
            Op::Divide => {
                let a = self.eval(o1.unwrap());
                let d = self.eval(o2.unwrap());
                assert!(d != 0.0, "div by zero");
                a / d
            }
            Op::Max => {
                let (a, c) = (self.eval(o1.unwrap()), self.eval(o2.unwrap()));
                if a > c { a } else { c }
            }
            Op::Min => {
                let (a, c) = (self.eval(o1.unwrap()), self.eval(o2.unwrap()));
                if a < c { a } else { c }
            }
            Op::Equal => b(self.eval(o1.unwrap()) == self.eval(o2.unwrap())),
            Op::Greater => b(self.eval(o1.unwrap()) > self.eval(o2.unwrap())),
            Op::Lesser => b(self.eval(o1.unwrap()) < self.eval(o2.unwrap())),
            Op::Switch => {
                if self.eval(o1.unwrap()) != 0.0 {
                    self.eval(o2.unwrap())
                } else {
                    self.eval(o3.unwrap())
                }
            }
            Op::Assign => {
                let v = self.eval(o1.unwrap());
                let idx = self.exprs[id].variable_idx;
                self.variable_data[idx] = v;
                v
            }
            Op::Lookup => {
                let e = &self.exprs[id];
                let d = self.lookup_data[e.lookup_name_idx.unwrap()];
                b(e.lookup_values.contains(&d))
            }
            Op::Number => self.exprs[id].number,
            Op::Variable => self.variable_data[self.exprs[id].variable_idx],
            Op::ForeignVariable => self.foreign_vars[self.exprs[id].variable_idx],
            Op::VariableGet => self.lookup_value(self.exprs[id].lookup_name_idx),
            Op::Not => b(self.eval(o1.unwrap()) == 0.0),
        }
    }

    fn lookup_value(&self, key: Option<usize>) -> f32 {
        // Java lirait lookupData[-1] et lèverait une exception ; un profil valide ne le fait pas.
        let key = key.expect("v: sur un tag inconnu");
        let val = self.lookup_data[key];
        if val == 0 {
            return f32::NAN;
        }
        if val < 900 { java_parse_float(&self.lookup.values[key][val as usize].value).unwrap_or(0.0) } else { (val - 1000) as f32 / 100.0 }
    }

    fn evaluate_list(&mut self) {
        for i in 0..self.list.len() {
            self.eval(self.list[i]);
        }
    }

    /// Décode un jeu de tags BRouter dans `ld` (`BExpressionContext.decode`).
    pub fn decode_into(&self, ld: &mut [i32], inverse: bool, ab: &[u8]) {
        decode_lookup(&self.lookup, ld, inverse, ab);
    }

    fn evaluate_into(&mut self, out: &mut Vec<f32>) {
        self.evaluate_list();
        out.extend(self.build_in_idx.iter().map(|i| i.map_or(0.0, |i| self.variable_data[i])));
    }

    /// Évalue le profil pour un jeu de tags (`evaluate(inverseDirection, ab)`).
    /// `foreign` : sorties courantes du contexte des voies (contexte des nœuds seulement).
    pub fn evaluate(&mut self, inverse: bool, ab: &[u8]) {
        let n = self.build_in_idx.len();
        if let Some(cache) = &self.cache
            && let Some(v) = cache.get(ab)
        {
            self.current_vars = v.clone();
            self.current_offset = if inverse { n } else { 0 };
            return;
        }
        let mut ld = std::mem::take(&mut self.lookup_data);
        if self.cache.is_none() {
            self.decode_into(&mut ld, inverse, ab);
            self.lookup_data = ld;
            let mut vars = Vec::with_capacity(n);
            self.evaluate_into(&mut vars);
            self.current_vars = Arc::from(vars);
            self.current_offset = 0;
            return;
        }
        self.decode_into(&mut ld, false, ab);
        self.lookup_data = ld;
        let mut vars = Vec::with_capacity(2 * n);
        self.evaluate_into(&mut vars);
        self.lookup_data[0] = 2;
        self.evaluate_into(&mut vars);
        let vars: Arc<[f32]> = Arc::from(vars);
        let cache = self.cache.as_mut().expect("cache");
        if cache.len() > 200_000 {
            cache.clear();
        }
        cache.insert(Arc::from(ab), vars.clone());
        self.current_vars = vars;
        self.current_offset = if inverse { n } else { 0 };
    }

    /// Sortie `idx` de la dernière évaluation (`getBuildInVariable`).
    #[inline]
    pub fn var(&self, idx: usize) -> f32 {
        self.current_vars[idx + self.current_offset]
    }

    /// Sorties courantes, à passer au contexte des nœuds (`way:xxx`).
    pub fn current_outputs(&self) -> &[f32] {
        let n = self.build_in_idx.len();
        &self.current_vars[self.current_offset..self.current_offset + n]
    }

    pub fn set_foreign_vars(&mut self, v: &[f32]) {
        self.foreign_vars.clear();
        self.foreign_vars.extend_from_slice(v);
    }

    /// `setInverseVars` : lit les sorties du sens inverse de la dernière évaluation.
    pub fn set_inverse_vars(&mut self) {
        self.current_offset = self.build_in_idx.len();
    }

    pub fn signature(&self) -> u64 {
        self.signature
    }

    pub fn set_decode_forbidden(&mut self, v: bool) {
        self.decode_forbidden = v;
    }

    /// Valeur d'une variable (globale comprise) par son nom.
    pub fn variable_value(&self, name: &str, default: f32) -> f32 {
        self.variable_numbers.get(name).map_or(default, |&i| self.variable_data[i])
    }

    pub fn set_variable_value(&mut self, name: &str, value: f32, create: bool) {
        if let Some(&n) = self.variable_numbers.get(name) {
            self.variable_data[n] = value;
        } else if create {
            let n = self.variable_idx(name, true).expect("création");
            self.variable_data.resize(self.variable_numbers.len(), 0.0);
            self.variable_data[n] = value;
        }
    }

    pub fn is_lookup_idx_used(&self, idx: usize) -> bool {
        idx < self.lookup_idx_used.len() && self.lookup_idx_used[idx]
    }

    pub fn set_all_tags_used(&mut self) {
        self.lookup_idx_used.fill(true);
    }

    /// `getKeyValueDescription` : « highway=primary maxspeed=50 … ».
    pub fn key_value_description(&self, inverse: bool, ab: &[u8]) -> String {
        let mut ld = vec![0; self.lookup.len()];
        self.decode_into(&mut ld, inverse, ab);
        let mut out = String::new();
        for (inum, &val) in ld.iter().enumerate() {
            let value = if val >= 1000 {
                java_float_to_string((val - 1000) as f32 / 100.0)
            } else {
                self.lookup.values[inum][val as usize].value.clone()
            };
            if !value.is_empty() {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(&self.lookup.names[inum]);
                out.push('=');
                out.push_str(&value);
            }
        }
        out
    }

    /// `checkStartWay` : faux si la voie porte un tag listé dans le commentaire `noStartWay`.
    pub fn check_start_way(&self, ab: Option<&[u8]>) -> bool {
        let Some(ab) = ab else { return true };
        let mut ld = vec![0; 512.max(self.lookup.len())];
        self.decode_into(&mut ld, false, ab);
        !self.no_start_ways.iter().any(|&(k, v)| ld[k] == v)
    }

    /// `usedTagList` : noms des tags lus par le profil, séparés par des virgules.
    pub fn used_tag_list(&self) -> String {
        self.lookup.names.iter().zip(&self.lookup_idx_used).filter(|(_, u)| **u).map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(",")
    }

    /// Copie de ce qu'il faut pour `checkStartWay`, utilisable pendant le décodage des cases.
    pub fn start_way_checker(&self) -> StartWayChecker {
        StartWayChecker { lookup: self.lookup.clone(), no_start_ways: self.no_start_ways.clone() }
    }

    pub fn build_in_count(&self) -> usize {
        self.build_in_idx.len()
    }
}

/// `checkStartWay` détaché du contexte (l'apparieur en a besoin pendant que le contexte filtre les tags).
#[derive(Clone, Debug)]
pub struct StartWayChecker {
    lookup: LookupTable,
    no_start_ways: Vec<(usize, i32)>,
}

impl StartWayChecker {
    pub fn check(&self, ab: Option<&[u8]>) -> bool {
        let Some(ab) = ab else { return true };
        if self.no_start_ways.is_empty() {
            return true;
        }
        let mut ld = vec![0; 512.max(self.lookup.len())];
        decode_lookup(&self.lookup, &mut ld, false, ab);
        !self.no_start_ways.iter().any(|&(k, v)| ld[k] == v)
    }
}

/// `BExpressionContext.decode` sur une table donnée.
pub fn decode_lookup(lookup: &LookupTable, ld: &mut [i32], inverse: bool, ab: &[u8]) {
    let mut ctx = BitReader::new(ab);
    ld[0] = if inverse { 2 } else { 0 };
    let mut inum = 1usize;
    loop {
        let mut delta = ctx.decode_var_bits();
        if delta == 0 {
            break;
        }
        if inum + delta as usize > ld.len() {
            break;
        }
        while delta > 1 {
            ld[inum] = 0;
            inum += 1;
            delta -= 1;
        }
        let dd = ctx.decode_var_bits();
        let mut d = if dd == 7 {
            1
        } else if dd < 7 {
            dd + 2
        } else {
            dd + 1
        };
        if d as usize >= lookup.values[inum].len() && d < 1000 {
            d = 1;
        }
        ld[inum] = d;
        inum += 1;
    }
    for v in &mut ld[inum..] {
        *v = 0;
    }
}

impl TagValueValidator for ExpressionContext {
    fn access_type(&mut self, description: &[u8]) -> i32 {
        self.evaluate(false, description);
        let mut min_cost = self.var(way_var::COSTFACTOR);
        if min_cost >= 9999.0 {
            self.set_inverse_vars();
            let reverse = self.var(way_var::COSTFACTOR);
            if reverse < min_cost {
                min_cost = reverse;
            }
        }
        if min_cost < 9999.0 {
            2
        } else if self.decode_forbidden {
            if min_cost < 10000.0 { 1 } else { 0 }
        } else {
            0
        }
    }

    fn unify(&mut self, tag_value_set: &[u8]) -> Arc<[u8]> {
        if let Some(c) = &self.cache
            && let Some((k, _)) = c.get_key_value(tag_value_set)
        {
            return k.clone();
        }
        Arc::from(tag_value_set)
    }

    fn is_lookup_idx_used(&self, idx: i32) -> bool {
        idx >= 0 && ExpressionContext::is_lookup_idx_used(self, idx as usize)
    }

    fn check_start_way(&mut self, ab: &[u8]) -> bool {
        ExpressionContext::check_start_way(self, Some(ab))
    }
}

impl<'a> Tokenizer<'a> {
    fn new(text: &'a str, context: &str) -> Self {
        Self {
            chars: text.chars().peekable(),
            done: false,
            linenr: 1,
            in_our_context: false,
            context: context.to_string(),
            model_class: None,
        }
    }

    fn next_token(&mut self) -> Option<String> {
        loop {
            let token = self.raw_token()?;
            if let Some(c) = token.strip_prefix("---context:") {
                self.in_our_context = c == self.context;
            } else if let Some(m) = token.strip_prefix("---model:") {
                self.model_class = Some(m.trim().to_string());
            } else if self.in_our_context {
                return Some(token);
            }
        }
    }

    fn raw_token(&mut self) -> Option<String> {
        let mut sb = String::new();
        let mut in_comment = false;
        loop {
            let c = if self.done { None } else { self.chars.next() };
            let Some(c) = c else {
                if sb.is_empty() {
                    return None;
                }
                self.done = true;
                return Some(sb);
            };
            if c == '\n' {
                self.linenr += 1;
            }
            if in_comment {
                if c == '\r' || c == '\n' {
                    in_comment = false;
                }
                continue;
            }
            if java_whitespace(c) {
                if !sb.is_empty() {
                    return Some(sb);
                }
                continue;
            }
            if c == '#' && sb.is_empty() {
                in_comment = true;
            } else {
                sb.push(c);
            }
        }
    }
}
