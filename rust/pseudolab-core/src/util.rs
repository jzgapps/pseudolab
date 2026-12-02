//! Utilidades léxicas — port de las funciones de engine-core.js.

/// `_allowAccents` global del original (setAllowAccents).
use std::sync::atomic::{AtomicBool, Ordering};
static ALLOW_ACCENTS: AtomicBool = AtomicBool::new(true);
pub fn set_allow_accents(v: bool) { ALLOW_ACCENTS.store(v, Ordering::Relaxed); }
pub fn allow_accents() -> bool { ALLOW_ACCENTS.load(Ordering::Relaxed) }

/// esLetra(c, incluirNumeros): letra A-Z, '_', números opcionalmente,
/// y (con allow_accents) letras mayúsculas acentuadas >127.
pub fn es_letra(c: u8, incluir_numeros: bool) -> bool {
    if c == 0 { return false; }
    if c >= b'A' && c <= b'Z' { return true; }
    if c == b'_' { return true; }
    if incluir_numeros && c >= b'0' && c <= b'9' { return true; }
    if allow_accents() && c > 127 {
        // mayúscula latina acentuada: c === c.toUpperCase() en JS
        return es_mayuscula_latina(c);
    }
    false
}

/// ¿Es mayúscula con acento/Ñ en latin1? (Á=0xC1..Ý=0xDD excepto ×=0xD7,
/// plus ª=0xAA º=0xBA que en JS cumplen /\p{L}/ y c===c.toUpperCase()).
fn es_mayuscula_latina(c: u8) -> bool {
    matches!(c, 0xAA | 0xBA) || (c >= 0xC0 && c <= 0xD6) || (c >= 0xD8 && c <= 0xDD)
}

/// toUpperEsp: toUpperCase() del JS para latin1 (á→Á, ñ→Ñ...).
pub fn to_upper_esp(s: &[u8]) -> Vec<u8> {
    s.iter().map(|&c| {
        if c >= b'a' && c <= b'z' { c - 0x20 }
        else if (c >= 0xE0 && c <= 0xF6) || (c >= 0xF8 && c <= 0xFE) { c - 0x20 }
        else if c == 0xFF { 0xFF } // ÿ → Ÿ no existe en latin1; se deja
        else { c }
    }).collect()
}

pub fn parte_de_palabra(c: u8) -> bool { es_letra(c, false) || c == b'_' || (c >= b'0' && c <= b'9') }

/// Texto de mensajes a bytes latin1 (1 byte = 1 unidad de código JS).
pub fn lat(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| {
            let u = c as u32;
            if u < 256 { u as u8 } else { b'?' }
        })
        .collect()
}

/// firstWord: primer token de identificador (primero sin números).
pub fn first_word(s: &[u8]) -> &[u8] {
    let mut i = 0;
    while i < s.len() && es_letra(s[i], i != 0) { i += 1; }
    &s[..i]
}

pub fn left_compare(a: &[u8], b: &[u8]) -> bool {
    a.len() >= b.len() && &a[..b.len()] == b
}

pub fn right_compare(a: &[u8], b: &[u8]) -> bool {
    a.len() >= b.len() && &a[a.len() - b.len()..] == b
}

/// rightCompareFix del SynCheck original sobre cadena owned:
/// devuelve (match, cadena_posiblemente_modificada).
pub fn right_compare_fix(s: &[u8], e: &[u8]) -> (bool, Vec<u8>) {
    let fix = !e.is_empty() && e[0] == b' ';
    let e2: &[u8] = if fix { &e[1..] } else { e };
    let le = e2.len();
    let ls = s.len();
    if ls < le { return (false, s.to_vec()); }
    if le == ls {
        if s == e2 {
            let mut out = s.to_vec();
            if fix { out.insert(0, b' '); }
            return (true, out);
        }
        return (false, s.to_vec());
    }
    if &s[ls - le..] != e2 { return (false, s.to_vec()); }
    let mut out = s.to_vec();
    if out[ls - le - 1] == b')' {
        out.insert(ls - le, b' ');
    }
    let ok = out[ls - le - 1] == b' ' || out[ls - le - 1] == b')';
    (ok, out)
}

/// fixAcentos: ÑÁÉÍÓÚÜ → NAEIOUU.
pub fn fix_acentos(s: &[u8]) -> Vec<u8> {
    s.iter().map(|&c| match c {
        0xD1 => b'N', 0xC1 => b'A', 0xC9 => b'E', 0xCD => b'I',
        0xD3 => b'O', 0xDA => b'U', 0xDC => b'U', _ => c,
    }).collect()
}

/// trimEsp: quita solo espacios (como el original).
pub fn trim_esp(s: &[u8]) -> &[u8] {
    let mut ini = 0;
    let mut last = s.len();
    while ini < s.len() && s[ini] == b' ' { ini += 1; }
    while last > 0 && s[last - 1] == b' ' { last -= 1; }
    if ini >= last {
        return &s[0..0];
    }
    &s[ini..last]
}

/// BuscarComa: posición de `coma` fuera de paréntesis/comillas, o -1.
pub fn buscar_coma(expr: &[u8], p1: isize, p2: isize, coma: u8) -> isize {
    let mut p1 = p1;
    let p2 = p2;
    let mut parentesis = 0i32;
    while p1 <= p2 {
        let c = *expr.get(p1 as usize).unwrap_or(&b' ');
        if c == b'\'' || c == b'"' {
            loop {
                p1 += 1;
                if p1 >= p2 { break; }
                let cc = *expr.get(p1 as usize).unwrap_or(&b' ');
                if cc == b'\'' || cc == b'"' { break; }
            }
        } else {
            if c == b'(' || c == b'[' { parentesis += 1; }
            else if parentesis > 0 && (c == b')' || c == b']') { parentesis -= 1; }
            else if parentesis == 0 && c == coma { return p1; }
        }
        p1 += 1;
    }
    -1
}

/// PSeudoFind del original.
pub fn pseudo_find(s: &[u8], mut x: u8, from: usize, to: Option<usize>) -> isize {
    let to = to.unwrap_or(s.len());
    if x == b'"' { x = b'\''; } else if x == b'[' { x = b'('; } else if x == b']' { x = b')'; }
    let mut par = 0i32;
    let mut com = false;
    for i in from..to {
        let c = s[i];
        if c == b'\'' || c == b'"' {
            if x == b'\'' { return i as isize; }
            com = !com;
        } else if !com {
            if c == b'(' || c == b'[' {
                if par == 0 && x == b'(' { return i as isize; }
                par += 1;
            } else if c == b')' || c == b']' {
                if par == 0 && x == b')' { return i as isize; }
                par -= 1;
            } else if par == 0 && c == x { return i as isize; }
        }
    }
    -1
}

/// indexOf desde posición (code-unit = byte).
pub fn idx_of(s: &[u8], pat: &[u8], from: usize) -> isize {
    if pat.is_empty() { return from as isize; }
    if from >= s.len() { return -1; }
    s[from..].windows(pat.len()).position(|w| w == pat).map(|p| (p + from) as isize).unwrap_or(-1)
}

/// lastIndexOf espacio antes de `from`.
pub fn last_index_of_space(s: &[u8], from: usize) -> isize {
    let mut i = from.min(s.len().saturating_sub(1)) as isize;
    while i >= 0 {
        if s[i as usize] == b' ' { return i; }
        i -= 1;
    }
    -1
}

/// Subcadena tipo JS `substring(a, b)`: argumentos negativos → 0,
/// si a > b se intercambian, y ambos se recortan al largo de la cadena.
pub fn substr(s: &[u8], a: isize, b: isize) -> Vec<u8> {
    let mut a = if a < 0 { 0 } else { a as usize };
    let mut b = if b < 0 { 0 } else { b as usize };
    if a > b {
        std::mem::swap(&mut a, &mut b);
    }
    let a = a.min(s.len());
    let b = b.min(s.len());
    s[a..b].to_vec()
}

/// toLowerCase() del JS para latin1 (Á→á, Ñ→ñ...).
pub fn to_lower_esp(s: &[u8]) -> Vec<u8> {
    s.iter()
        .map(|&c| {
            if c >= b'A' && c <= b'Z' {
                c + 0x20
            } else if (c >= 0xC0 && c <= 0xD6) || (c >= 0xD8 && c <= 0xDE) {
                c + 0x20
            } else {
                c
            }
        })
        .collect()
}

/// parseFloat del JS: signo opcional, dígitos, un punto, expo opcional.
pub fn parse_float(s: &[u8]) -> f64 {
    let mut i = 0;
    let n = s.len();
    while i < n && s[i].is_ascii_whitespace() { i += 1; }
    if i < n && (s[i] == b'+' || s[i] == b'-') { i += 1; }
    let mut digits = 0;
    while i < n && s[i].is_ascii_digit() { i += 1; digits += 1; }
    if i < n && s[i] == b'.' {
        i += 1;
        while i < n && s[i].is_ascii_digit() { i += 1; digits += 1; }
    }
    if digits == 0 { return f64::NAN; }
    if i < n && (s[i] == b'e' || s[i] == b'E') {
        let mut j = i + 1;
        if j < n && (s[j] == b'+' || s[j] == b'-') { j += 1; }
        let mut edig = 0;
        while j < n && s[j].is_ascii_digit() { j += 1; edig += 1; }
        if edig > 0 { i = j; }
    }
    let text = std::str::from_utf8(&s[..i]).unwrap_or("");
    text.parse::<f64>().unwrap_or(f64::NAN)
}

/// parseInt(s, 10) del JS.
pub fn parse_int(s: &[u8]) -> i32 {
    let mut i = 0;
    let n = s.len();
    while i < n && s[i].is_ascii_whitespace() { i += 1; }
    let neg = if i < n && (s[i] == b'-' || s[i] == b'+') { let x = s[i] == b'-'; i += 1; x } else { false };
    let start = i;
    while i < n && s[i].is_ascii_digit() { i += 1; }
    if i == start { return 0; } // NaN → 0
    let v: i64 = std::str::from_utf8(&s[start..i]).ok().and_then(|t| t.parse().ok()).unwrap_or(0);
    let v = if neg { -v } else { v };
    v as i32 // como (parseInt|0)? NO: JS parseInt no trunca a 32; ver nota en eval
}
