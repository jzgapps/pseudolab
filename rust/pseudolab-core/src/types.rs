//! Tipos (tipo_var), DataValue, errores y numToStr — port de engine-core.js.

use crate::util::parse_float;

/// Tipo de dato (tipo_var del original). `rounded` = entero (ENTERO).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tipo {
    pub cb_log: bool,
    pub cb_num: bool,
    pub cb_car: bool,
    pub rounded: bool,
    /// readOnly solo lo agrega Memoria.leerTipo (no participa de tvEq).
    pub read_only: bool,
}

pub const fn tv(log: bool, num: bool, car: bool, rounded: bool) -> Tipo {
    Tipo { cb_log: log, cb_num: num, cb_car: car, rounded, read_only: false }
}

pub const VT_ERROR: Tipo = tv(false, false, false, false);
pub const VT_DESCONOCIDO: Tipo = tv(true, true, true, false);
pub const VT_LOGICA: Tipo = tv(true, false, false, false);
pub const VT_NUMERICA: Tipo = tv(false, true, false, false);
pub const VT_NUMERICA_ENTERA: Tipo = tv(false, true, false, true);
pub const VT_CARACTER: Tipo = tv(false, false, true, false);
pub const VT_CARACTER_O_NUMERICA: Tipo = tv(false, true, true, false);
pub const VT_CARACTER_O_LOGICA: Tipo = tv(true, false, true, false);

/// set de 1 arg: muta `a` a la intersección; devuelve si queda no-vacío.
pub fn tv_intersect(a: &mut Tipo, b: Tipo) -> bool {
    a.cb_log = a.cb_log && b.cb_log;
    a.cb_num = a.cb_num && b.cb_num;
    a.cb_car = a.cb_car && b.cb_car;
    (a.cb_log as u8 + a.cb_num as u8 + a.cb_car as u8) != 0
}

/// set de 2 args (DefinirTipo implícito): solo muta si no se vacía.
pub fn tv_set(a: &mut Tipo, b: Tipo) -> bool {
    let nl = a.cb_log && b.cb_log;
    let nn = a.cb_num && b.cb_num;
    let nc = a.cb_car && b.cb_car;
    if (nl as u8 + nn as u8 + nc as u8) == 0 { return false; }
    a.cb_log = nl; a.cb_num = nn; a.cb_car = nc;
    true
}

pub fn tv_is_ok(t: Tipo) -> bool { (t.cb_log as u8 + t.cb_num as u8 + t.cb_car as u8) != 0 }
pub fn tv_is_known(t: Tipo) -> bool { (t.cb_log as u8 + t.cb_num as u8 + t.cb_car as u8) == 1 }
pub fn tv_eq(a: Tipo, b: Tipo) -> bool { a.cb_log == b.cb_log && a.cb_num == b.cb_num && a.cb_car == b.cb_car }
pub fn tv_can_be(a: Tipo, b: Tipo) -> bool { (a.cb_log && b.cb_log) || (a.cb_num && b.cb_num) || (a.cb_car && b.cb_car) }
pub fn tv_clone(t: Tipo) -> Tipo { Tipo { ..t } }

/// Valor: kind del original ('none'|'real'|'int'|'string'|'bool').
#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    None,
    Real(f64),
    Int(i32),
    Str(Vec<u8>),
    Bool(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub struct DataValue {
    pub tipo: Tipo,
    pub val: Val,
}

impl DataValue {
    pub fn empty(t: Tipo) -> Self { DataValue { tipo: t, val: Val::None } }
    pub fn real(d: f64) -> Self { DataValue { tipo: tv_clone(VT_NUMERICA), val: Val::Real(d) } }
    pub fn int_v(i: i32) -> Self { DataValue { tipo: tv_clone(VT_NUMERICA_ENTERA), val: Val::Int(i) } }
    pub fn logic(b: bool) -> Self { DataValue { tipo: tv_clone(VT_LOGICA), val: Val::Bool(b) } }
    pub fn str(s: Vec<u8>) -> Self { DataValue { tipo: tv_clone(VT_CARACTER), val: Val::Str(s) } }
    pub fn error() -> Self { DataValue { tipo: tv_clone(VT_ERROR), val: Val::None } }

    pub fn is_ok(&self) -> bool { tv_is_ok(self.tipo) }
    pub fn is_empty(&self) -> bool { matches!(self.val, Val::None) }
    pub fn can_be_real(&self) -> bool { self.tipo.cb_num }
    pub fn can_be_logic(&self) -> bool { self.tipo.cb_log }
    pub fn can_be_string(&self) -> bool { self.tipo.cb_car }

    pub fn as_bool(&self) -> bool {
        match &self.val {
            Val::Bool(b) => *b,
            Val::Str(s) => !s.is_empty() && (s[0] == b'1' || s[0].to_ascii_uppercase() == b'V'),
            Val::Real(d) => *d == 1.0,
            Val::Int(i) => *i == 1,
            Val::None => false,
        }
    }
    pub fn as_real(&self) -> f64 {
        match &self.val {
            Val::Real(d) => *d,
            Val::Int(i) => *i as f64,
            Val::Str(s) => { let v = parse_float(s); if v.is_nan() { 0.0 } else { v } }
            _ => 0.0,
        }
    }
    pub fn as_int(&self) -> i32 {
        match &self.val {
            Val::Real(d) => trunc_i32(*d), // Math.trunc + ToInt32 (|0 del original)
            Val::Int(i) => *i,
            Val::Str(s) => crate::util::parse_int(s),
            _ => 0,
        }
    }
    /// asInt() del JS como f64 (sin ToInt32): Math.trunc(d) / parseInt(s).
    pub fn as_int_f64(&self) -> f64 {
        match &self.val {
            Val::Real(d) => d.trunc(),
            Val::Int(i) => *i as f64,
            Val::Str(s) => crate::util::parse_int(s) as f64,
            _ => 0.0,
        }
    }
    pub fn as_string(&self) -> Vec<u8> {
        match &self.val { Val::Str(s) => s.clone(), _ => Vec::new() }
    }

    /// DblToStr(d,true) + BoolToStr del original (salida al usuario).
    pub fn for_user(&self) -> Vec<u8> {
        if self.is_empty() {
            if tv_eq(self.tipo, VT_NUMERICA) { return b"0".to_vec(); }
            if tv_eq(self.tipo, VT_LOGICA) { return b"FALSO".to_vec(); }
            return Vec::new();
        }
        if tv_eq(self.tipo, VT_NUMERICA) || tv_eq(self.tipo, VT_NUMERICA_ENTERA) {
            return num_to_str(self.as_real());
        }
        if tv_eq(self.tipo, VT_LOGICA) {
            return if self.as_bool() { b"VERDADERO".to_vec() } else { b"FALSO".to_vec() };
        }
        self.as_string()
    }
}

/// DblToStr(d, low=true): "%.10f" recortando ceros.
pub fn num_to_str(d: f64) -> Vec<u8> {
    if !d.is_finite() {
        return if d > 0.0 { b"INF".to_vec() } else if d < 0.0 { b"-INF".to_vec() } else { b"NAN".to_vec() };
    }
    if d == 0.0 { return b"0".to_vec(); }
    // Como `d.toFixed(10)` de JS: redondeo half-away-from-zero sobre el
    // decimal exacto. Rust `format!("{:.10}")` usa round-half-to-even, así
    // que el empate exacto (d = impar/2048) se resuelve a mano.
    let t = d * 2048.0;
    let es_empate = t.fract() == 0.0 && ((t as i64) & 1) != 0;
    let mut bytes = if d.abs() >= 1e21 {
        // toFixed(10) de JS devuelve String(d) para |d| >= 1e21
        let mut e = format!("{:e}", d);
        if let Some(pos) = e.find('e') {
            let (mant, exp) = e.split_at(pos);
            let exp: String = exp[1..].chars().map(|c| if c == '-' { c } else { '+' }).collect();
            e = format!("{}e{}", mant, exp);
        }
        e.into_bytes()
    } else if es_empate {
        // d = m/2048 con m impar → d*10^10 = m*5^10/2 (fracción .5):
        // redondear a entero half-away-from-zero y reexpresar con 10 decimales.
        let m = (d * 2048.0) as i128;
        let n = m * 9765625i128; // 5^10
        let a = n.abs();
        let mut q = a / 2;
        if a % 2 == 1 {
            q += 1; // empate → alejándose de cero
        }
        if n < 0 {
            q = -q;
        }
        let signo = if q < 0 { "-" } else { "" };
        let digits = q.abs().to_string();
        let mut digits = if digits.len() < 11 {
            "0".repeat(11 - digits.len()) + &digits
        } else {
            digits
        };
        let split = digits.len() - 10;
        digits.insert(split, '.');
        format!("{}{}", signo, digits).into_bytes()
    } else {
        format!("{:.10}", d).into_bytes()
    };
    // como el original: recortar ceros finales y un punto final sobrante
    while bytes.last() == Some(&b'0') {
        bytes.pop();
    }
    if bytes.last() == Some(&b'.') {
        bytes.pop();
    }
    if bytes == b"-0" {
        return b"0".to_vec();
    }
    bytes
}

/// Math.trunc(d) seguido de `|0` (ToInt32) del JS.
pub fn trunc_i32(d: f64) -> i32 {
    if !d.is_finite() {
        return 0;
    }
    let t = d.trunc();
    let m = t % 4294967296.0; // ToInt32: módulo 2^32 con signo de t
    let m = if m < 0.0 { m + 4294967296.0 } else { m };
    m as u32 as i32
}

/// Error del intérprete (PSeIntError del original).
#[derive(Debug, Clone)]
pub struct PSeIntError {
    pub msg: Vec<u8>,       // sin prefijo 'ERROR: ' cuando es runtime (el original lo agrega al construir)
    pub linea: i32,
    pub is_syntax: bool,
    pub code: i32,
    pub call_stack: Vec<(Vec<u8>, i32)>,
}

impl PSeIntError {
    pub fn new(msg: Vec<u8>, linea: i32, is_syntax: bool, code: i32) -> Self {
        PSeIntError { msg, linea, is_syntax, code: code.max(0), call_stack: Vec::new() }
    }
}

/// GuestTipo: tipo estimado de un dato ingresado por teclado.
pub fn guest_tipo(str_: &[u8]) -> Tipo {
    if str_.is_empty() { return tv_clone(VT_DESCONOCIDO); }
    if str_ == b"VERDADERO" || str_ == b"FALSO" { return VT_CARACTER_O_LOGICA; }
    let mut ret = VT_CARACTER_O_NUMERICA;
    let mut punto = false;
    for (x, &c) in str_.iter().enumerate() {
        if c == b'.' {
            if punto { ret = tv(false, false, true, false); break; }
            punto = true;
        } else if c < b'0' || c > b'9' {
            if x != 0 || (c != b'-' && c != b'+') { ret = tv(false, false, true, false); break; }
        }
    }
    ret
}

/// palabraReservada (PalabraReservada original).
pub fn palabra_reservada(s: &[u8]) -> bool {
    const WORDS: [&[u8]; 38] = [
        b"Y", b"O", b"NO", b"MOD", b"LEER", b"ESCRIBIR", b"MIENTRAS", b"HACER", b"SEGUN",
        b"VERDADERO", b"FALSO", b"PARA", b"REPETIR", b"SI", b"SINO", b"ENTONCES", b"DIMENSION",
        b"PROCESO", b"FINSI", b"FINPARA", b"FINSEGUN", b"FINPROCESO", b"FINMIENTRAS", b"HASTA",
        b"DEFINIR", b"COMO", b"FIN", b"IMPRIMIR", b"BORRAR", b"LIMPIAR", b"PANTALLA",
        b"BORRARPANTALLA", b"LIMPIARPANTALLA", b"SIN", b"BAJAR", b"SINBAJAR", b"SALTAR",
        b"SINSALTAR",
    ];
    WORDS.contains(&s)
}
