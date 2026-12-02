//! Parser (SynCheck del PSeInt original) — port de engine-parser.js.
//!
//! Normalización de líneas, detección de instrucciones, condiciones
//! coloquiales y validación por instrucción. Contratos 1:1 con el JS:
//! los errores de sintaxis se registran en `inter.parse_errors` y la
//! línea se conserva (o se elimina) igual que en el original.

use crate::builtins::{Funcion, Pasaje};
use crate::eval::{check_dims, CheckDimsOpts, sirve_para_referencia};
use crate::interp::Interpreter;
use crate::io::RunError;
use crate::memoria;
use crate::program::{It, Linea, Programa};
use crate::types::*;
use crate::util::*;

/* ------------------------------------------------------------------ */
/* estructuras                                                         */
/* ------------------------------------------------------------------ */

/// Entrada de la pila de estructuras abiertas (`bucles` del original).
#[derive(Debug, Clone)]
pub struct Bucle {
    pub r#type: It,
    pub user_line: i32,
    pub func_name: Option<Vec<u8>>,
}

/// Resultado de procesar una línea del bucle principal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// La línea se procesó: continuar desde el x dado (el line_pass pudo
    /// avanzar x internamente, p. ej. insertando ENTONCES).
    Next(usize),
    /// La línea se borró: `x` no avanza.
    Stay,
}

/* ------------------------------------------------------------------ */
/* errores                                                             */
/* ------------------------------------------------------------------ */

/// Error de sintaxis con línea (el `err(...)` del original).
fn err_at(msg: Vec<u8>, linea: i32, code: i32) -> RunError {
    PSeIntError::new(msg, linea, true, code).into()
}

/// 'Identificador no válido (X).'
fn err_ident(nombre: &[u8], linea: i32, code: i32) -> RunError {
    let mut m = lat("Identificador no válido (");
    m.extend_from_slice(nombre);
    m.extend_from_slice(b").");
    err_at(m, linea, code)
}

/* ------------------------------------------------------------------ */
/* helpers léxicos locales                                             */
/* ------------------------------------------------------------------ */

/// lastIndexOfSpace del JS (índice con signo; `from` puede ser negativo).
fn last_space(s: &[u8], from: isize) -> isize {
    let mut i = from.min(s.len() as isize - 1);
    while i >= 0 {
        if s[i as usize] == b' ' {
            return i;
        }
        i -= 1;
    }
    -1
}

/// rightCompareFixObj del parser (SIN inserción de ')'; distinto de
/// `util::right_compare_fix`).
fn rcf(s: &[u8], e: &[u8]) -> bool {
    let fix = !e.is_empty() && e[0] == b' ';
    let e2: &[u8] = if fix { &e[1..] } else { e };
    let le = e2.len();
    let ls = s.len();
    if ls < le {
        return false;
    }
    if le == ls {
        return s == e2;
    }
    &s[ls - le..] == e2
}

/// trim() del JS (espacios, tab, CR, LF, VT, FF, NBSP).
fn js_trim(s: &[u8]) -> &[u8] {
    let is_ws = |c: u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C | 0xA0);
    let mut a = 0;
    let mut b = s.len();
    while a < b && is_ws(s[a]) {
        a += 1;
    }
    while b > a && is_ws(s[b - 1]) {
        b -= 1;
    }
    &s[a..b]
}

/// indexOf con avance (String.indexOf(pat, start) del JS).
fn idx_from(s: &[u8], pat: &[u8], from: usize) -> isize {
    if pat.is_empty() {
        return if from <= s.len() { from as isize } else { -1 };
    }
    if from >= s.len() {
        return -1;
    }
    s[from..]
        .windows(pat.len())
        .position(|w| w == pat)
        .map(|p| (p + from) as isize)
        .unwrap_or(-1)
}

/// replaceWord: reemplaza TODAS las ocurrencias avanzando `to.len`.
fn replace_word(s: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut s = s.to_vec();
    if from.is_empty() {
        return s;
    }
    let mut p = idx_from(&s, from, 0);
    while p != -1 {
        let mut out = substr(&s, 0, p);
        out.extend_from_slice(to);
        out.extend_from_slice(&substr(&s, p + from.len() as isize, s.len() as isize));
        s = out;
        let nxt = p as usize + to.len();
        p = if nxt > s.len() { -1 } else { idx_from(&s, from, nxt) };
    }
    s
}

/// findSkippingStrings: índice de `sub` fuera de comillas.
fn find_skipping_strings(s: &[u8], sub: &[u8]) -> isize {
    let mut in_str = false;
    let mut i = 0usize;
    while i + sub.len() <= s.len() {
        let c = s[i];
        if c == b'\'' || c == b'"' {
            in_str = !in_str;
        }
        if !in_str && &s[i..i + sub.len()] == sub {
            return i as isize;
        }
        i += 1;
    }
    -1
}

/// replaceIfFound: (¿encontrado?, cadena sin la primera aparición).
fn replace_if_found(cadena: &[u8], pat: &[u8]) -> (bool, Vec<u8>) {
    match find_skipping_strings(cadena, pat) {
        -1 => (false, cadena.to_vec()),
        x => {
            let mut out = substr(cadena, 0, x);
            out.extend_from_slice(&substr(cadena, x + pat.len() as isize, cadena.len() as isize));
            (true, out)
        }
    }
}

/// splitTopLevel: parte por comas de nivel superior (respeta () y strings).
fn split_top_level(s: &[u8]) -> Vec<Vec<u8>> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut last = 0usize;
    for (i, &ch) in s.iter().enumerate() {
        if ch == b'\'' {
            in_str = !in_str;
        } else if !in_str {
            if ch == b'(' {
                depth += 1;
            } else if ch == b')' {
                depth -= 1;
            } else if ch == b',' && depth == 0 {
                parts.push(substr(s, last as isize, i as isize));
                last = i + 1;
            }
        }
    }
    parts.push(substr(s, last as isize, s.len() as isize));
    parts
}

/* ------------------------------------------------------------------ */
/* condiciones coloquiales (SynCheckAux2)                              */
/* ------------------------------------------------------------------ */

struct Coloquial {
    cond: &'static [u8],
    pre: &'static [u8],
    rep: &'static [u8],
    post: &'static [u8],
    binary: bool,
}

// NOTA: Aux1 convierte O→| antes, por eso las formas con O usan |.
const COLOQUIALES: &[Coloquial] = &[
    Coloquial { cond: b"ES ENTERO ", pre: b"(", rep: b")=TRUNC(", post: b"<PRE>)", binary: false },
    Coloquial { cond: b"ES ENTERA ", pre: b"(", rep: b")=TRUNC(", post: b"<PRE>)", binary: false },
    Coloquial { cond: b"ES MENOR A ", pre: b"(", rep: b")<(", post: b")", binary: true },
    Coloquial { cond: b"ES MENOR QUE ", pre: b"(", rep: b")<(", post: b")", binary: true },
    Coloquial { cond: b"ES MAYOR A ", pre: b"(", rep: b")>(", post: b")", binary: true },
    Coloquial { cond: b"ES MAYOR QUE ", pre: b"(", rep: b")>(", post: b")", binary: true },
    Coloquial { cond: b"ES IGUAL | MAYOR A ", pre: b"(", rep: b")>=(", post: b")", binary: true },
    Coloquial { cond: b"ES IGUAL | MAYOR QUE ", pre: b"(", rep: b")>=(", post: b")", binary: true },
    Coloquial { cond: b"ES IGUAL | MENOR A ", pre: b"(", rep: b")<=(", post: b")", binary: true },
    Coloquial { cond: b"ES IGUAL | MENOR QUE ", pre: b"(", rep: b")<=(", post: b")", binary: true },
    Coloquial { cond: b"ES MAYOR | IGUAL A ", pre: b"(", rep: b")>=(", post: b")", binary: true },
    Coloquial { cond: b"ES MAYOR | IGUAL QUE ", pre: b"(", rep: b")>=(", post: b")", binary: true },
    Coloquial { cond: b"ES MENOR | IGUAL A ", pre: b"(", rep: b")<=(", post: b")", binary: true },
    Coloquial { cond: b"ES MENOR | IGUAL QUE ", pre: b"(", rep: b")<=(", post: b")", binary: true },
    Coloquial { cond: b"ES IGUAL A ", pre: b"(", rep: b")=(", post: b")", binary: true },
    Coloquial { cond: b"ES IGUAL QUE ", pre: b"(", rep: b")=(", post: b")", binary: true },
    Coloquial { cond: b"ES DISTINTO A ", pre: b"(", rep: b")<>(", post: b")", binary: true },
    Coloquial { cond: b"ES DISTINTO DE ", pre: b"(", rep: b")<>(", post: b")", binary: true },
    Coloquial { cond: b"ES DISTINTA A ", pre: b"(", rep: b")<>(", post: b")", binary: true },
    Coloquial { cond: b"ES DISTINTA DE ", pre: b"(", rep: b")<>(", post: b")", binary: true },
    Coloquial { cond: b"ES PAR ", pre: b"(", rep: b")%2=0 ", post: b"", binary: false },
    Coloquial { cond: b"ES IMPAR ", pre: b"(", rep: b")%2=1 ", post: b"", binary: false },
    Coloquial { cond: b"ES POSITIVO ", pre: b"(", rep: b")>0 ", post: b"", binary: false },
    Coloquial { cond: b"ES POSITIVA ", pre: b"(", rep: b")>0 ", post: b"", binary: false },
    Coloquial { cond: b"ES NEGATIVO ", pre: b"(", rep: b")<0 ", post: b"", binary: false },
    Coloquial { cond: b"ES NEGATIVA ", pre: b"(", rep: b")<0 ", post: b"", binary: false },
    Coloquial { cond: b"ES CERO ", pre: b"(", rep: b")=0 ", post: b"", binary: false },
    Coloquial { cond: b"ES DIVISIBLE POR ", pre: b"(", rep: b") % (", post: b")=0", binary: true },
    Coloquial { cond: b"ES MULTIPLO DE ", pre: b"(", rep: b") % (", post: b")=0", binary: true },
    Coloquial { cond: b"ES ", pre: b"(", rep: b")=(", post: b")", binary: true },
];

/// SynCheckAux2: reescribe condiciones coloquiales.
/// `on_error(msg, code)` reporta sin abortar (como el original).
pub fn syn_check_aux2(cadena_in: &[u8], on_error: &mut dyn FnMut(&[u8], i32)) -> Vec<u8> {
    if cadena_in.is_empty() {
        return cadena_in.to_vec();
    }
    let mut cadena = cadena_in.to_vec();
    if *cadena.last().unwrap() != b' ' {
        cadena.push(b' ');
    }
    // agregar espacio tras , y ;
    let mut out: Vec<u8> = Vec::with_capacity(cadena.len() + 8);
    let mut y = 0usize;
    while y < cadena.len() {
        let ch = cadena[y];
        if ch == b'\'' || ch == b'"' {
            out.push(ch);
            y += 1;
            while y < cadena.len() && cadena[y] != b'\'' && cadena[y] != b'"' {
                out.push(cadena[y]);
                y += 1;
            }
            if y < cadena.len() {
                out.push(cadena[y]);
                y += 1;
            }
            continue;
        }
        if y > 0 && (ch == b',' || ch == b';') && cadena[y - 1] != b' ' {
            out.push(b' ');
        }
        out.push(ch);
        y += 1;
    }
    cadena = out;

    let mut y: isize = 0;
    let mut len = cadena.len() as isize;
    while y < len {
        let ch = cadena[y as usize];
        if ch == b'\'' || ch == b'"' {
            y += 1;
            while y < len && cadena[y as usize] != b'\'' && cadena[y as usize] != b'"' {
                y += 1;
            }
            y += 1;
            continue;
        }
        if y + 2 >= len
            || (y > 0 && cadena[(y - 1) as usize] != b' ' && cadena[(y - 1) as usize] != b',')
            || ch != b'E'
            || cadena[(y + 1) as usize] != b'S'
            || cadena[(y + 2) as usize] != b' '
        {
            y += 1;
            continue;
        }
        let mut cual: i32 = -1;
        for (j, c) in COLOQUIALES.iter().enumerate() {
            let n = c.cond.len() as isize;
            if y + n <= len && &cadena[y as usize..(y + n) as usize] == c.cond {
                cual = j as i32;
                break;
            }
        }
        if cual == -1 {
            y += 1;
            continue;
        }
        let mut negate = y >= 2 && cadena[(y - 2) as usize] == b'~';
        if negate {
            let mut nc = substr(&cadena, 0, y - 2);
            nc.extend_from_slice(&substr(&cadena, y, len));
            cadena = nc;
            len = cadena.len() as isize;
            y -= 2;
        }
        let col = &COLOQUIALES[cual as usize];
        // cadena = prefix + rep + resto (reemplaza la condición)
        {
            let mut nc = substr(&cadena, 0, y);
            nc.extend_from_slice(col.rep);
            nc.extend_from_slice(&substr(&cadena, y + col.cond.len() as isize, len));
            cadena = nc;
            len = cadena.len() as isize;
        }
        // ---- buscar operando anterior ----
        let mut pre: Vec<u8> = Vec::new();
        {
            let mut parentesis = 0i32;
            let yold = y;
            let mut com = false;
            y -= 1;
            while y >= 0
                && ((parentesis > 0 || com)
                    || {
                        let c = cadena[y as usize];
                        c != b'&' && c != b',' && c != b'|' && c != b'~' && c != b'('
                    })
            {
                let c = cadena[y as usize];
                if c == b'\'' || c == b'"' {
                    com = !com;
                } else if !com {
                    if c == b')' {
                        parentesis += 1;
                    } else if c == b'(' {
                        parentesis -= 1;
                    }
                }
                y -= 1;
            }
            let mut y2 = yold - 1;
            while y2 > y && cadena[y2 as usize] == b' ' {
                y2 -= 1;
            }
            pre = substr(&cadena, y + 1, y2 + 1);
            if pre.is_empty() {
                on_error(b"Falta operando (antes de la condicion coloquial).", 317);
            }
            let mut insert: Vec<u8> = Vec::new();
            if !col.pre.is_empty() {
                insert.extend_from_slice(col.pre);
            }
            if negate {
                insert.insert(0, b'~');
            }
            if !insert.is_empty() {
                let mut nc = substr(&cadena, 0, y + 1);
                nc.extend_from_slice(&insert);
                nc.extend_from_slice(&substr(&cadena, y + 1, len));
                cadena = nc;
                len = cadena.len() as isize;
            }
            y = yold + insert.len() as isize;
            negate = false; // ya consumido
        }
        // ---- operando posterior + post ----
        {
            let mut parentesis = 0i32;
            let yold = y;
            let mut com = false;
            let y0 = y + col.rep.len() as isize;
            y = y0;
            while y < len
                && ((parentesis > 0 || com)
                    || {
                        let c = cadena[y as usize];
                        c != b'&' && c != b',' && c != b'|' && c != b'~' && c != b')' && c != b';'
                    })
                && (com
                    || (&cadena[y as usize..(y + 2).min(len) as usize] != b"//"
                        && &cadena[y as usize..(y + 10).min(len) as usize] != b" ENTONCES "
                        && &cadena[y as usize..(y + 7).min(len) as usize] != b" HACER "))
            {
                let c = cadena[y as usize];
                if c == b'\'' || c == b'"' {
                    com = !com;
                } else if !com {
                    if c == b')' {
                        parentesis -= 1;
                    } else if c == b'(' {
                        parentesis += 1;
                    }
                }
                y += 1;
            }
            while y > yold && cadena[(y - 1) as usize] == b' ' {
                y -= 1;
            }
            if !col.binary {
                if y0 < y {
                    on_error(
                        b"No corresponde operando (despues de la condicion coloquial).",
                        319,
                    );
                }
            } else if y0 >= y {
                on_error(b"Falta operando (despues de la condicion coloquial).", 318);
            }
            let mut post = col.post.to_vec();
            let npre = idx_from(&post, b"<PRE>", 0);
            if npre != -1 {
                let n = npre as usize;
                let mut np = substr(&post, 0, n as isize);
                np.extend_from_slice(&pre);
                np.extend_from_slice(&substr(&post, (n + 5) as isize, post.len() as isize));
                post = np;
            }
            let mut nc = substr(&cadena, 0, y);
            nc.extend_from_slice(&post);
            nc.extend_from_slice(&substr(&cadena, y, len));
            cadena = nc;
            len = cadena.len() as isize;
            y = yold;
        }
        y += 1;
    }
    cadena
}

/* ------------------------------------------------------------------ */
/* SynCheckAux1: mayúsculas, comillas, comentarios, word operators     */
/* ------------------------------------------------------------------ */

pub fn syn_check_aux1(cadena_in: &[u8]) -> Vec<u8> {
    let mut cadena = cadena_in.to_vec();
    let mut len = cadena.len();
    if len > 0 && (cadena[len - 1] == b'\r' || cadena[len - 1] == b'\n') {
        cadena.pop();
        len -= 1;
    }
    if len > 0 && (cadena[len - 1] == b'\r' || cadena[len - 1] == b'\n') {
        cadena.pop();
        len -= 1;
    }
    let mut res: Vec<u8> = Vec::with_capacity(len + 4);
    let mut i = 0usize;
    while i < len {
        let mut c = cadena[i];
        if i > 0 && c == b'/' && cadena[i - 1] == b'/' {
            // comentario: quita el primer '/' y corta
            res.pop();
            break;
        }
        if c == b'"' || c == b'\'' {
            res.push(b'\'');
            i += 1;
            while i < len && cadena[i] != b'"' && cadena[i] != b'\'' {
                res.push(cadena[i]);
                i += 1;
            }
            if i < len {
                res.push(b'\'');
            }
        } else {
            if c == b'[' {
                c = b'(';
            } else if c == b']' {
                c = b')';
            } else if c == b'\t' {
                c = b' ';
            }
            if c == b' ' && i != 0 && res.last() == Some(&b' ') {
                i += 1;
                continue;
            }
            res.extend_from_slice(&to_upper_esp(&[c]));
        }
        i += 1;
    }
    let mut cadena = res;
    let len = cadena.len();
    // word operators: Y O NO MOD (palabras completas)
    let mut res: Vec<u8> = Vec::with_capacity(len + 4);
    let mut i2 = 0usize;
    while i2 < len {
        let c = cadena[i2];
        if c == b'\'' {
            res.push(c);
            i2 += 1;
            while i2 < len && cadena[i2] != b'\'' {
                res.push(cadena[i2]);
                i2 += 1;
            }
            if i2 < len {
                res.push(cadena[i2]);
                i2 += 1;
            }
            continue;
        }
        let prev = if i2 > 0 { Some(cadena[i2 - 1]) } else { None };
        let next = if i2 + 1 < len { Some(cadena[i2 + 1]) } else { None };
        if c == b'Y'
            && (i2 == 0 || !parte_de_palabra(prev.unwrap()))
            && (i2 == len - 1 || !parte_de_palabra(next.unwrap()))
        {
            res.push(b'&');
            i2 += 1;
            continue;
        }
        if c == b'O'
            && (i2 == 0 || !parte_de_palabra(prev.unwrap()))
            && (i2 == len - 1 || !parte_de_palabra(next.unwrap()))
        {
            res.push(b'|');
            i2 += 1;
            continue;
        }
        if c == b'O'
            && i2 > 0
            && cadena[i2 - 1] == b'N'
            && (i2 - 1 == 0 || !parte_de_palabra(cadena[i2 - 2]))
            && (i2 + 1 >= len || !parte_de_palabra(cadena[i2 + 1]))
        {
            res.pop(); // quita la 'N'
            res.push(b'~');
            i2 += 1;
            continue;
        }
        if c == b'D'
            && i2 > 1
            && cadena[i2 - 1] == b'O'
            && cadena[i2 - 2] == b'M'
            && (i2 - 2 == 0 || !parte_de_palabra(cadena[i2 - 3]))
            && (i2 + 1 >= len || !parte_de_palabra(cadena[i2 + 1]))
        {
            res.pop(); // quita la 'O'
            res.pop(); // quita la 'M'
            res.push(b'%');
            i2 += 1;
            continue;
        }
        res.push(c);
        i2 += 1;
    }
    trim_esp(&res).to_vec()
}

/* ------------------------------------------------------------------ */
/* SynCheckAux3: verificar operadores y quitar espacios               */
/* ------------------------------------------------------------------ */

#[derive(Clone, Copy, PartialEq, Eq)]
enum Wr {
    Null,
    Operand,
    Operator,
}

/// isValidOperator: (resultado, longitud, tipo).
fn is_valid_operator(act: u8, next: u8) -> (&'static str, usize, &'static str) {
    match act {
        b'+' | b'-' => ("ambiguous", 1, "aritmetic"),
        b'*' | b'/' | b'^' | b'%' => ("binary", 1, "aritmetic"),
        b'~' => ("unary", 1, "logic"),
        b'&' | b'|' => {
            if next == act {
                ("binary", 2, "logic")
            } else {
                ("binary", 1, "logic")
            }
        }
        b'!' => {
            if next == b'=' {
                ("binary", 2, "relational")
            } else {
                ("unary", 1, "logic")
            }
        }
        b'<' | b'>' | b'=' => {
            if next == b'=' || (act == b'<' && next == b'>') {
                ("binary", 2, "relational")
            } else {
                ("binary", 1, "relational")
            }
        }
        _ => ("none", 0, "other"),
    }
}

/// SynCheckAux3. No-fatal: reporta vía `on_error` y continúa.
/// `on_split(rest)` parte la línea tras un ';'.
pub fn syn_check_aux3(
    cadena_in: &[u8],
    allow_multiple: bool,
    allow_colon: bool,
    on_split: &mut dyn FnMut(&[u8]),
    on_error: &mut dyn FnMut(&[u8], i32),
) -> Vec<u8> {
    let mut w = Wr::Null;
    let mut wext: &str = "other";
    let mut parentesis = 0i32;
    let mut comillas = false;
    let mut out: Vec<u8> = Vec::with_capacity(cadena_in.len() + 4);
    let mut err = |m: &[u8], code: i32, on_error: &mut dyn FnMut(&[u8], i32)| {
        on_error(m, code);
    };
    let mut i = 0usize;
    let mut cadena = cadena_in.to_vec();
    while i < cadena.len() {
        let act = cadena[i];
        if act == b'\'' {
            if !comillas && w == Wr::Operand {
                err(b"Falta operador (antes de la cadena de caracteres).", 304, on_error);
            }
            out.push(act);
            if !comillas {
                // copiar literal entero
                i += 1;
                while i < cadena.len() && cadena[i] != b'\'' {
                    out.push(cadena[i]);
                    i += 1;
                }
                if i < cadena.len() {
                    out.push(cadena[i]);
                } else {
                    err(b"Falta cerrar comillas.", 37, on_error);
                }
                w = Wr::Operand;
                wext = "string";
                comillas = false;
                i += 1;
                continue;
            }
            comillas = !comillas;
            i += 1;
            continue;
        }
        if act == b' ' {
            let next_opt = cadena.get(i + 1).copied();
            let next_es_letra = next_opt.map(|c| es_letra(c, false)).unwrap_or(false);
            if w == Wr::Operator {
                if next_es_letra {
                    let mut j = i + 2;
                    while j < cadena.len() && es_letra(cadena[j], true) {
                        j += 1;
                    }
                    let word = &cadena[i + 1..j];
                    if palabra_reservada(word) && word != b"VERDADERO" && word != b"FALSO" {
                        let mut m = lat("Falta operando (antes de ");
                        m.extend_from_slice(word);
                        m.extend_from_slice(b")");
                        err(&m, 237, on_error);
                        out.push(b' ');
                        i += 1;
                        continue;
                    }
                } else if matches!(next_opt, Some(n)
                    if (n >= b'0' && n <= b'9') || n == b'.' || n == b'\'' || n == b'('
                        || n == b':' || n == b';')
                {
                    // quitar espacio
                } else {
                    let ret = match next_opt {
                        Some(n) => {
                            let n2 = cadena.get(i + 2).copied().unwrap_or(b' ');
                            is_valid_operator(n, n2)
                        }
                        None => ("none", 0, "other"),
                    };
                    if ret.0 != "unary" && ret.0 != "ambiguous" {
                        let mut m = lat("Falta operando (despues de ");
                        if i > 0 {
                            m.push(cadena[i - 1]);
                        } else {
                            m.extend_from_slice(b"undefined");
                        }
                        m.extend_from_slice(b")");
                        err(&m, 224, on_error);
                        out.push(b' ');
                        i += 1;
                        continue;
                    }
                }
                i += 1;
                continue;
            } else if w == Wr::Operand {
                if i + 1 >= cadena.len() {
                    // espacio al final: ignorar
                    i += 1;
                    continue;
                }
                if let Some(next) = next_opt {
                    if next == b')' || next == b':' || next == b';' {
                        i += 1;
                        continue;
                    } else if next_es_letra
                        || (next >= b'0' && next <= b'9')
                        || next == b'.'
                        || next == b'\''
                        || ((next == b'(' || next == b'~') && allow_multiple)
                    {
                        if allow_multiple {
                            out.push(b' ');
                            w = Wr::Null;
                            i += 1;
                            continue;
                        } else {
                            // el original empuja el error y sigue (sin agregar el espacio)
                            err(b"Falta operador o coma entre operandos.", 225, on_error);
                            i += 1;
                            continue;
                        }
                    } else {
                        i += 1;
                        continue;
                    }
                } else {
                    i += 1;
                    continue;
                }
            } else {
                i += 1;
                continue;
            }
        }
        if act == b';' || act == b':' {
            if act == b':' && !allow_colon {
                err(b"Operador no valido (:).", 226, on_error);
            }
            if w == Wr::Operator {
                let mut m = b"Falta operando (antes de ".to_vec();
                m.push(act);
                m.extend_from_slice(b")");
                err(&m, 227, on_error);
            }
            w = Wr::Null;
            wext = "other";
            out.push(act);
            if act == b';' {
                // partir la línea: lo que sigue va a una línea nueva
                let rest = substr(&cadena, i as isize + 1, cadena.len() as isize);
                on_split(&rest);
                cadena.truncate(i + 1);
                break;
            }
            i += 1;
            continue;
        }
        if act == b',' {
            if w == Wr::Operator {
                err(b"Falta operando.", 228, on_error);
            } else if w == Wr::Null && wext == "comma" {
                err(b"Parametro nulo.", 3, on_error);
            }
            w = Wr::Null;
            wext = "comma";
            out.push(act);
            i += 1;
            continue;
        }
        if act == b'(' {
            if w == Wr::Operand && wext != "id" {
                err(b"Falta operando.", 229, on_error);
            }
            w = Wr::Null;
            wext = "other";
            parentesis += 1;
            out.push(act);
            i += 1;
            continue;
        }
        if act == b')' {
            if w == Wr::Operator {
                err(b"Falta operando (antes de ').').", 230, on_error);
            }
            w = Wr::Operand;
            wext = "expr";
            parentesis -= 1;
            out.push(act);
            i += 1;
            continue;
        }
        if act >= b'0' && act <= b'9' {
            if w != Wr::Operand {
                w = Wr::Operand;
                wext = "number_int";
            } else if wext == "string" {
                err(b"Falta operador (despues de la cadena de caracteres).", 305, on_error);
            } else if wext == "expr" {
                err(b"Falta operador (despues de ')').", 239, on_error);
            }
            out.push(act);
            i += 1;
            continue;
        }
        if act == b'.' {
            if w != Wr::Operand {
                w = Wr::Operand;
                wext = "number_dec";
            } else if wext != "number_int" {
                err(b"Constante numerica no valida.", 231, on_error);
            } else {
                wext = "number_dec";
            }
            out.push(act);
            i += 1;
            continue;
        }
        if es_letra(act, false) {
            if w == Wr::Operand && wext != "id" {
                if wext == "string" {
                    err(b"Falta operando (despues de cadena de texto).", 233, on_error);
                } else if wext == "expr" {
                    err(b"Falta operando (posiblemente despues de ').').", 307, on_error);
                } else {
                    err(b"Constante numerica no valida.", 238, on_error);
                }
            }
            w = Wr::Operand;
            wext = "id";
            out.push(act);
            i += 1;
            continue;
        }
        let next = if i + 1 < cadena.len() { cadena[i + 1] } else { b' ' };
        let ret = is_valid_operator(act, next);
        if ret.0 != "none" {
            if ret.0 == "binary" {
                if w != Wr::Operand {
                    let mut m = lat("Falta operando (antes de ");
                    m.extend_from_slice(&substr(&cadena, i as isize, i as isize + ret.1 as isize));
                    m.extend_from_slice(b")");
                    err(&m, 234, on_error);
                }
            } else if w == Wr::Operator && wext == "aritmetic" {
                let mut m = lat("Falta operando (antes de ");
                m.extend_from_slice(&substr(&cadena, i as isize, i as isize + ret.1 as isize));
                m.extend_from_slice(b")");
                err(&m, 235, on_error);
            }
            w = Wr::Operator;
            wext = ret.2;
            out.extend_from_slice(&substr(&cadena, i as isize, i as isize + ret.1 as isize));
            i += ret.1;
            continue;
        }
        {
            let mut m = lat("Caracter no valido (");
            m.push(act);
            m.extend_from_slice(b")");
            err(&m, 68, on_error);
        }
        out.push(act);
        i += 1;
    }
    if w == Wr::Operator {
        err(b"Falta operando al final de la expresion", 236, on_error);
    }
    if parentesis < 0 {
        err(b"Se cerraron parentesis o corchetes demas.", 35, on_error);
    }
    if parentesis > 0 {
        err(b"Falta cerrar parentesis o corchete.", 36, on_error);
    }
    if comillas {
        err(b"Falta cerrar comillas.", 37, on_error);
    }
    out
}

/* ------------------------------------------------------------------ */
/* parsear cabecera de subproceso                                      */
/* ------------------------------------------------------------------ */

/// nextToken: siguiente token (avanza `p`).
fn next_token(cadena: &[u8], p: &mut usize) -> Vec<u8> {
    let l = cadena.len();
    while *p < l && (cadena[*p] == b' ' || cadena[*p] == b'\t') {
        *p += 1;
    }
    if *p == l {
        return Vec::new();
    }
    let p1 = *p;
    if es_letra(cadena[*p], false) {
        while *p < l && parte_de_palabra(cadena[*p]) {
            *p += 1;
        }
    } else if (cadena[*p] >= b'0' && cadena[*p] <= b'9') || cadena[*p] == b'.' {
        while *p < l && ((cadena[*p] >= b'0' && cadena[*p] <= b'9') || cadena[*p] == b'.') {
            *p += 1;
        }
    } else if cadena[*p] == b'"' || cadena[*p] == b'\'' {
        let q = cadena[*p];
        *p += 1;
        while *p < l && cadena[*p] != q {
            *p += 1;
        }
        if *p < l {
            *p += 1;
        }
        return substr(cadena, p1 as isize, *p as isize);
    } else if cadena[*p] == b')' {
        *p += 1;
        return b")".to_vec();
    } else if cadena[*p] == b'(' {
        *p += 1;
        return b"(".to_vec();
    } else {
        if *p < l {
            *p += 1;
        }
        while *p < l
            && !parte_de_palabra(cadena[*p])
            && cadena[*p] != b' '
            && cadena[*p] != b'\t'
            && cadena[*p] != b')'
            && cadena[*p] != b'('
            && cadena[*p] != b','
            && cadena[*p] != b';'
            && cadena[*p] != b'"'
            && cadena[*p] != b'\''
        {
            *p += 1;
        }
    }
    substr(cadena, p1 as isize, *p as isize)
}

/// parsearCabeceraDeSubProceso (el parámetro `es_proceso` no se usa,
/// igual que en el JS original).
pub fn parsear_cabecera_de_sub_proceso(cadena: &[u8], _es_proceso: bool) -> Funcion {
    let mut f = Funcion::nueva(tv_clone(VT_DESCONOCIDO), None, &[]);
    f.nombres = vec![Vec::new()];
    f.tipos = vec![tv_clone(VT_DESCONOCIDO)];
    f.pasajes = vec![Pasaje::Desconocido];
    let mut p = 0usize;
    let mut fname = next_token(cadena, &mut p);
    let mut tok = next_token(cadena, &mut p);
    if tok == b"=" || tok == b"<-" {
        f.nombres[0] = fname;
        fname = next_token(cadena, &mut p);
        tok = next_token(cadena, &mut p);
    } else {
        // sin retorno: error si se usa en expresión (278)
        f.tipos = vec![VT_ERROR];
    }
    if fname.is_empty() {
        fname = lat("<sin_nombre>");
    }
    if tok == b"(" {
        tok = next_token(cadena, &mut p);
        while !tok.is_empty() {
            if tok == b")" {
                break;
            } else if tok == b"," {
                tok = next_token(cadena, &mut p);
                continue;
            } else {
                f.nombres.push(tok);
                f.tipos.push(tv_clone(VT_DESCONOCIDO));
                f.pasajes.push(Pasaje::Desconocido);
                tok = next_token(cadena, &mut p);
                if tok == b"POR" {
                    tok = next_token(cadena, &mut p);
                    let last = f.pasajes.len() - 1;
                    f.pasajes[last] =
                        if tok == b"REFERENCIA" { Pasaje::Referencia } else { Pasaje::Valor };
                    tok = next_token(cadena, &mut p);
                }
                if tok == b"," {
                    tok = next_token(cadena, &mut p);
                }
            }
        }
    }
    f.cant_arg = f.nombres.len() - 1;
    f.id = fname;
    f
}

/// extraerNombreDeSubProceso.
pub fn extraer_nombre_de_sub_proceso(cadena: &[u8]) -> Vec<u8> {
    let mut p = 0usize;
    let mut fname = next_token(cadena, &mut p);
    let tok = next_token(cadena, &mut p);
    if tok == b"=" || tok == b"<-" {
        fname = next_token(cadena, &mut p);
    }
    if fname.is_empty() {
        lat("<sin_nombre>")
    } else {
        fname
    }
}

/* ------------------------------------------------------------------ */
/* type2str / checkVariable / errUnclosed                              */
/* ------------------------------------------------------------------ */

/// type2str: texto normalizado de la línea según su tipo.
fn type2str(t: It, cadena: &[u8]) -> Vec<u8> {
    let mut with = |kw: &[u8]| {
        let mut v = kw.to_vec();
        v.extend_from_slice(cadena);
        v
    };
    match t {
        It::Escribir => with(b"ESCRIBIR "),
        It::EscribirNl => with(b"ESCRIBIR_SIN_SALTAR "),
        It::Leer => with(b"LEER "),
        It::Si => with(b"SI "),
        It::Entonces => lat("ENTONCES"),
        It::Sino => lat("SINO"),
        It::Mientras => with(b"MIENTRAS "),
        It::Segun => with(b"SEGUN "),
        It::Repetir => lat("REPETIR"),
        It::HastaQue => with(b"HASTA QUE "),
        It::MientrasQue => with(b"MIENTRAS QUE "),
        It::Para => with(b"PARA "),
        It::ParaCada => with(b"PARACADA "),
        It::Dimension => with(b"DIMENSION "),
        It::Definir => with(b"DEFINIR "),
        It::Asignar => with(b"ASIGNAR "),
        It::Proceso => with(b"PROCESO "),
        It::Subproceso => with(b"SUBPROCESO "),
        It::FinProceso => lat("FINPROCESO"),
        It::FinSubproceso => lat("FINSUBPROCESO"),
        It::FinSi => lat("FINSI"),
        It::FinPara => lat("FINPARA"),
        It::FinMientras => lat("FINMIENTRAS"),
        It::FinSegun => lat("FINSEGUN"),
        It::Opcion => with(b"OPCION "),
        It::DeOtroModo => lat("DE OTRO MODO:"),
        It::BorrarPantalla => lat("BORRAR PANTALLA;"),
        It::EsperarTecla => lat("ESPERAR TECLA;"),
        It::Esperar => with(b"ESPERAR "),
        It::Invocar => with(b"INVOCAR "),
        _ => cadena.to_vec(),
    }
}

/// checkVariable: identificador válido (CheckVariable). `err_code` se
/// ignora, como en el original.
pub fn check_variable(str_: &[u8], inter: &Interpreter, _err_code: i32) -> bool {
    if str_.is_empty() {
        return false;
    }
    if !es_letra(str_[0], false) {
        return false;
    }
    for &c in str_.iter() {
        if !es_letra(c, false) && !(c >= b'0' && c <= b'9') && c != b'_' {
            return false;
        }
    }
    if inter.es_funcion_incl(str_, true).is_some() {
        return false; // incluye el proceso principal
    }
    if palabra_reservada(str_) {
        return false;
    }
    const EXTRA: [&[u8]; 6] = [
        b"FINSUBPROCESO", b"SUBPROCESO", b"FINFUNCION", b"FUNCION", b"FINFUNCI\xD3N", b"FUNCI\xD3N",
    ];
    if EXTRA.contains(&str_) {
        return false;
    }
    true
}

/// errUnclosed: estructura sin cerrar (lanza PSeIntError).
fn err_unclosed(b: &Bucle) -> Result<(), PSeIntError> {
    let e: (&[u8], i32) = match b.r#type {
        It::Para | It::ParaCada => (b"Falta cerrar PARA.", 114),
        It::Repetir => (b"Falta cerrar REPETIR.", 115),
        It::Mientras => (b"Falta cerrar MIENTRAS.", 116),
        It::Si | It::Sino => (b"Falta cerrar SI.", 117),
        It::Segun => (b"Falta cerrar SEGUN.", 118),
        It::Proceso => (b"Falta cerrar ALGORITMO/PROCESO.", 119),
        It::Subproceso => (b"Falta cerrar FUNCION/SUBPROCESO.", 119),
        _ => (b"Falta cerrar estructura.", 0),
    };
    Err(PSeIntError::new(e.0.to_vec(), b.user_line, true, e.1))
}

/* ------------------------------------------------------------------ */
/* softLoop: valida por ítem sin abortar la línea                      */
/* ------------------------------------------------------------------ */

fn soft_loop<T>(
    inter: &mut Interpreter,
    line_no: i32,
    items: Vec<T>,
    mut f: impl FnMut(&mut Interpreter, T) -> Result<(), RunError>,
) -> Result<(), RunError> {
    for item in items {
        match f(inter, item) {
            Ok(()) => {}
            Err(RunError::PSeint(e)) if e.is_syntax => {
                inter.parse_errors
                    .push(PSeIntError::new(e.msg, line_no, true, e.code));
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/* ------------------------------------------------------------------ */
/* line_pass: procesa una línea del programa                           */
/* ------------------------------------------------------------------ */

#[allow(clippy::too_many_arguments)]
fn line_pass(
    inter: &mut Interpreter,
    prog: &mut Programa,
    bucles: &mut Vec<Bucle>,
    in_process: &mut bool,
    current_func: &mut Option<Vec<u8>>,
    x_in: usize,
    line_no: i32,
) -> Result<Step, RunError> {
    let mut x = x_in;
    if std::env::var("PSL_TRACE").is_ok() {
        eprintln!(
            "[pass] x={} ln={} text={:?}",
            x, line_no, String::from_utf8_lossy(&prog.lines[x].text)
        );
    }

    /* ---- normalización previa ---- */
    let mut cadena = syn_check_aux1(&prog.lines[x].text);
    cadena = trim_esp(&cadena).to_vec();
    if cadena.is_empty() {
        prog.erase(x);
        return Ok(Step::Stay);
    }
    let lazy = inter.lang.lazy_syntax;
    if lazy && left_compare(&cadena, b"FIN ") {
        let mut nc = lat("FIN");
        nc.extend_from_slice(&substr(&cadena, 4, cadena.len() as isize));
        cadena = nc;
    }
    if left_compare(&cadena, b"BORRAR ") {
        let mut nc = lat("BORRAR");
        nc.extend_from_slice(&substr(&cadena, 7, cadena.len() as isize));
        cadena = nc;
    }
    // asegurar espacio final antes de ; para procesamiento uniforme
    let len = cadena.len();
    if len > 2 && cadena[len - 1] == b';' && cadena[len - 2] != b' ' {
        let mut nc = substr(&cadena, 0, len as isize - 1);
        nc.extend_from_slice(b" ;");
        cadena = nc;
    } else if len > 1 && cadena[len - 1] != b';' {
        cadena.push(b' ');
    }

    let full_cadena = cadena.clone();
    let fw = first_word(&cadena).to_vec();
    let trace = std::env::var("PSL_TRACE").is_ok();
    let fw_fixed = fix_acentos(&fw);
    let mut cadena = substr(&cadena, fw.len() as isize, cadena.len() as isize);
    if cadena.len() > 1 && cadena[0] == b' ' {
        cadena = substr(&cadena, 1, cadena.len() as isize);
    }
    let mut it = It::Null;
    let err_count0 = inter.parse_errors.len();

    /* ---- detección de instrucción ---- */
    if fw_fixed == b"ENTONCES" {
        if x == 0 || prog.lines[x - 1].r#type != It::Si {
            return Err(err_at(lat("ENTONCES mal colocado."), line_no, 1));
        }
        let t = trim_esp(&cadena).to_vec();
        if !t.is_empty() {
            prog.insert(x + 1, t, line_no);
        }
        it = It::Entonces;
        cadena = Vec::new();
    } else if fw_fixed == b"SINO" {
        if bucles.last().map(|b| b.r#type) != Some(It::Si) {
            return Err(err_at(lat("SINO mal colocado."), line_no, 2));
        } else {
            bucles.pop();
            bucles.push(Bucle { r#type: It::Sino, user_line: line_no, func_name: None });
        }
        let t = trim_esp(&cadena).to_vec();
        if !t.is_empty() {
            prog.insert(x + 1, t, line_no);
        }
        it = It::Sino;
        cadena = Vec::new();
    } else if fw_fixed == b"ESCRIBIR"
        || (lazy
            && (fw_fixed == b"IMPRIMIR" || fw_fixed == b"MOSTRAR" || fw_fixed == b"INFORMAR"))
    {
        it = It::Escribir;
        let mut hit = false;
        for pat in [b"SIN SALTAR".as_ref(), b"SIN BAJAR", b"SINBAJAR", b"SINSALTAR"] {
            let (found, out) = replace_if_found(&cadena, pat);
            if found {
                cadena = out;
                hit = true;
                break;
            }
        }
        if hit {
            it = It::EscribirNl;
        }
    } else if fw_fixed == b"LEER" {
        it = It::Leer;
    } else if fw_fixed == b"SI" && first_word(&cadena) != b"ES" {
        it = It::Si;
        bucles.push(Bucle { r#type: It::Si, user_line: line_no, func_name: None });
        // separar ")ENTONCES" pegado
        {
            let mut com0 = false;
            let mut y = 0usize;
            while y < cadena.len().saturating_sub(8) {
                let c = cadena[y];
                if c == b'\'' || c == b'"' {
                    com0 = !com0;
                }
                if !com0
                    && to_upper_esp(&substr(&cadena, y as isize, y as isize + 9)) == b")ENTONCES"
                {
                    let mut nc = substr(&cadena, 0, y as isize + 1);
                    nc.push(b' ');
                    nc.extend_from_slice(&substr(&cadena, y as isize + 1, cadena.len() as isize));
                    cadena = nc;
                    break;
                }
                y += 1;
            }
        }
        // cortar ENTONCES en la misma línea
        if rcf(&cadena, b" ENTONCES ") {
            cadena = substr(&cadena, 0, cadena.len() as isize - 10);
            prog.insert(x + 1, lat("ENTONCES"), line_no);
        } else {
            let mut comillas = false;
            let mut found: isize = -1;
            let mut y = 0usize;
            while y < cadena.len().saturating_sub(10) {
                let c = cadena[y];
                if c == b'\'' || c == b'"' {
                    comillas = !comillas;
                }
                if !comillas
                    && to_upper_esp(&substr(&cadena, y as isize, y as isize + 10)) == b" ENTONCES "
                {
                    found = y as isize;
                    break;
                }
                y += 1;
            }
            if found != -1 {
                let str_ = substr(&cadena, found + 1, cadena.len() as isize);
                let head = trim_esp(&substr(&cadena, 0, found + 1)).to_vec();
                let tail = trim_esp(&str_).to_vec();
                cadena = head;
                prog.insert(x + 1, tail, line_no);
            }
        }
    } else if fw_fixed == b"MIENTRAS" && first_word(&cadena) != b"QUE" {
        it = It::Mientras;
        bucles.push(Bucle { r#type: It::Mientras, user_line: line_no, func_name: None });
    } else if fw_fixed == b"SEGUN" || fw_fixed == b"SEG\xDAn" {
        it = It::Segun;
        bucles.push(Bucle { r#type: It::Segun, user_line: line_no, func_name: None });
    } else if fw_fixed == b"DE"
        && (left_compare(&cadena, b"OTRO MODO:") || left_compare(&cadena, b"OTRO MODO "))
    {
        if bucles.last().map(|b| b.r#type) != Some(It::Segun) {
            return Err(err_at(lat("DE OTRO MODO mal colocado."), line_no, 321));
        }
        cadena = substr(&cadena, 10, cadena.len() as isize);
        let t = trim_esp(&cadena).to_vec();
        if !t.is_empty() {
            prog.insert(x + 1, t, line_no);
        }
        it = It::DeOtroModo;
        cadena = Vec::new();
    } else if fw_fixed == b"DIMENSION" || fw_fixed == b"DIMENSI\xD3N" {
        it = It::Dimension;
    } else if fw_fixed == b"HASTA" && first_word(&cadena) == b"QUE" {
        it = It::HastaQue;
        cadena = substr(&cadena, 3, cadena.len() as isize);
    } else if inter.lang.allow_repeat_while
        && fw_fixed == b"MIENTRAS"
        && first_word(&cadena) == b"QUE"
    {
        it = It::MientrasQue;
        cadena = substr(&cadena, 3, cadena.len() as isize);
    } else if fw_fixed == b"FINSI" {
        it = It::FinSi;
    } else if fw_fixed == b"FINPARA" {
        it = It::FinPara;
    } else if fw_fixed == b"FINMIENTRAS" {
        it = It::FinMientras;
    } else if fw_fixed == b"FINSEGUN" || fw_fixed == b"FINSEG\xDAn" {
        it = It::FinSegun;
    } else if fw_fixed == b"ESPERARTECLA" {
        it = It::EsperarTecla;
    } else if fw_fixed == b"ESPERAR" {
        if left_compare(&cadena, b"UNA TECLA ") {
            it = It::EsperarTecla;
            cadena = substr(&cadena, 9, cadena.len() as isize);
        } else if left_compare(&cadena, b"TECLA ") {
            it = It::EsperarTecla;
            cadena = substr(&cadena, 6, cadena.len() as isize);
        } else {
            it = It::Esperar;
        }
    } else if fw_fixed == b"LIMPIARPANTALLA" || fw_fixed == b"BORRARPANTALLA" {
        it = It::BorrarPantalla;
    } else if (fw_fixed == b"BORRAR" || fw_fixed == b"LIMPIAR")
        && first_word(&cadena) == b"PANTALLA"
    {
        it = It::BorrarPantalla;
        cadena = substr(&cadena, 8, cadena.len() as isize);
    } else if fw_fixed == b"PROCESO" || fw_fixed == b"ALGORITMO" {
        it = It::Proceso;
    } else if fw_fixed == b"SUBPROCESO"
        || fw_fixed == b"SUBALGORITMO"
        || fw_fixed == b"FUNCION"
        || fw_fixed == b"FUNCI\xD3N"
    {
        it = It::Subproceso;
    } else if inter.lang.allow_for_each && fw_fixed == b"PARACADA" {
        it = It::ParaCada;
        bucles.push(Bucle { r#type: It::ParaCada, user_line: line_no, func_name: None });
    } else if inter.lang.allow_for_each && fw_fixed == b"PARA" && first_word(&cadena) == b"CADA" {
        it = It::ParaCada;
        cadena = substr(&cadena, 4, cadena.len() as isize);
        bucles.push(Bucle { r#type: It::ParaCada, user_line: line_no, func_name: None });
    } else if fw_fixed == b"PARA" {
        it = It::Para;
        bucles.push(Bucle { r#type: It::Para, user_line: line_no, func_name: None });
        if inter.lang.overload_equal {
            let cl = cadena.len();
            let mut ci = 0usize;
            while ci < cl && es_letra(cadena[ci], false) {
                ci += 1;
            }
            while ci < cl && (cadena[ci] == b' ' || cadena[ci] == b'\t') {
                ci += 1;
            }
            if ci < cl
                && cadena[ci] == b'='
                && cadena.get(ci + 1) != Some(&b'=')
            {
                let mut nc = substr(&cadena, 0, ci as isize);
                nc.extend_from_slice(b"<-");
                nc.extend_from_slice(&substr(&cadena, (ci + 1) as isize, cl as isize));
                cadena = nc;
            }
        }
        if lazy && idx_of(&cadena, b"<-", 0) == -1 && idx_of(&cadena, b" DESDE ", 0) != -1 {
            let p = idx_of(&cadena, b" DESDE ", 0) as usize;
            let mut nc = substr(&cadena, 0, p as isize);
            nc.extend_from_slice(b"<-");
            nc.extend_from_slice(&substr(&cadena, (p + 7) as isize, cadena.len() as isize));
            cadena = nc;
        }
        // poner paréntesis al valor inicial
        let pos_flecha = idx_of(&cadena, b"<-", 0);
        if pos_flecha != -1 {
            let mut comillas = false;
            let mut y = (pos_flecha + 3) as usize;
            while y < cadena.len() {
                let c = cadena[y];
                if c == b'"' || c == b'\'' {
                    comillas = !comillas;
                }
                if !comillas
                    && (substr(&cadena, y as isize, y as isize + 7) == b" HASTA "
                        || substr(&cadena, y as isize, y as isize + 10) == b" CON PASO ")
                {
                    let mut nc = substr(&cadena, 0, y as isize);
                    nc.push(b')');
                    nc.extend_from_slice(&substr(&cadena, y as isize, cadena.len() as isize));
                    cadena = nc;
                    let mut nc = substr(&cadena, 0, pos_flecha + 2);
                    nc.push(b'(');
                    nc.extend_from_slice(&substr(&cadena, pos_flecha + 2, cadena.len() as isize));
                    cadena = nc;
                    break;
                }
                y += 1;
            }
        }
    } else if fw_fixed == b"FINPROCESO" || fw_fixed == b"FINALGORITMO" {
        it = It::FinProceso;
    } else if fw_fixed == b"FINFUNCION"
        || fw_fixed == b"FINFUNCI\xD3N"
        || fw_fixed == b"FINSUBPROCESO"
        || fw_fixed == b"FINSUBALGORITMO"
    {
        it = It::FinSubproceso;
    } else if fw_fixed == b"REPETIR" || (lazy && fw_fixed == b"HACER") {
        it = It::Repetir;
        bucles.push(Bucle { r#type: It::Repetir, user_line: line_no, func_name: None });
    } else if fw_fixed == b"DEFINIR" {
        it = It::Definir;
    } else {
        /* ---- ¿opción de SEGUN o asignación/invocación? ---- */
        cadena = full_cadena.clone();
        let mut flag_segun = false;
        {
            let pos_dp = pseudo_find(&cadena, b':', 0, None);
            if pos_dp != -1 && cadena.get(pos_dp as usize + 1) != Some(&b'=') {
                if lazy {
                    if cadena.len() > 6 && left_compare(&cadena, b"CASO ") {
                        cadena = substr(&cadena, 5, cadena.len() as isize);
                    } else if cadena.len() > 6 && left_compare(&cadena, b"SIES ") {
                        cadena = substr(&cadena, 5, cadena.len() as isize);
                    } else if cadena.len() > 7 && left_compare(&cadena, b"SI ES ") {
                        cadena = substr(&cadena, 6, cadena.len() as isize);
                    } else if cadena.len() > 8 && left_compare(&cadena, b"OPCION ") {
                        cadena = substr(&cadena, 7, cadena.len() as isize);
                    } else if cadena.len() > 8 && left_compare(&cadena, b"OPCI\xD3N ") {
                        cadena = substr(&cadena, 7, cadena.len() as isize);
                    }
                }
                let pos_dp2 = pseudo_find(&cadena, b':', 0, None);
                it = It::Opcion;
                let resto = trim_esp(&substr(&cadena, pos_dp2 + 1, cadena.len() as isize)).to_vec();
                cadena = trim_esp(&substr(&cadena, 0, pos_dp2 + 1)).to_vec();
                if !resto.is_empty() {
                    prog.insert(x + 1, resto, line_no);
                }
                flag_segun = true;
                if bucles.last().map(|b| b.r#type) != Some(It::Segun) {
                    return Err(err_at(lat("Opción fuera de SEGUN."), line_no, 241));
                }
            }
        }
        if !flag_segun {
            it = It::Error;
            // ¿asignación?
            let l = cadena.len();
            let mut i = 0usize;
            while i < l && (cadena[i] == b'\t' || cadena[i] == b' ') {
                i += 1;
            }
            let mut par = 0i32;
            while i < l
                && (par > 0
                    || es_letra(cadena[i], false)
                    || (cadena[i] >= b'0' && cadena[i] <= b'9')
                    || cadena[i] == b'_'
                    || cadena[i] == b'('
                    || cadena[i] == b')')
            {
                if cadena[i] == b'(' {
                    par += 1;
                } else if cadena[i] == b')' {
                    if par > 0 {
                        par -= 1;
                    }
                }
                i += 1;
            }
            while i < l && (cadena[i] == b'\t' || cadena[i] == b' ') {
                i += 1;
            }
            if i > 0 && i < l {
                if i + 1 < l && cadena[i] == b':' && cadena[i + 1] == b'=' {
                    let mut nc = substr(&cadena, 0, i as isize);
                    nc.extend_from_slice(b"<-");
                    nc.extend_from_slice(&substr(&cadena, (i + 2) as isize, l as isize));
                    cadena = nc;
                } else if inter.lang.overload_equal && cadena[i] == b'=' {
                    let mut nc = substr(&cadena, 0, i as isize);
                    nc.extend_from_slice(b"<-");
                    nc.extend_from_slice(&substr(&cadena, (i + 1) as isize, l as isize));
                    cadena = nc;
                }
                if i + 1 < cadena.len()
                    && cadena[i] == b'<'
                    && cadena[i + 1] == b'-'
                {
                    let mut comillas = false;
                    let first = idx_of(&cadena, b"<-", 0);
                    for y in 0..first.max(0) {
                        if cadena[y as usize] == b'"' || cadena[y as usize] == b'\'' {
                            comillas = !comillas;
                        }
                    }
                    if !comillas {
                        it = It::Asignar;
                        // envolver el valor en paréntesis (como el original)
                        let mut nc = substr(&cadena, 0, i as isize + 2);
                        nc.push(b'(');
                        nc.extend_from_slice(&substr(&cadena, i as isize + 2, cadena.len() as isize));
                        nc.extend_from_slice(b") ");
                        cadena = nc;
                        let mut comillas2 = false;
                        let mut y = i + 3;
                        while y < cadena.len() {
                            let c = cadena[y];
                            if c == b'"' || c == b'\'' {
                                comillas2 = !comillas2;
                            }
                            if !comillas2 && c == b';' {
                                let mut nc = substr(&cadena, 0, y as isize);
                                nc.push(b')');
                                nc.extend_from_slice(&substr(&cadena, y as isize, cadena.len() as isize));
                                nc = substr(&nc, 0, nc.len() as isize - 2);
                                cadena = nc;
                                break;
                            }
                            y += 1;
                        }
                    }
                }
            }
            if lazy && !cadena.is_empty() && it != It::Asignar {
                // definición alternativa: "x es entero"
                let end_pad = if cadena[cadena.len() - 1] == b';' { 3 } else { 2 };
                let mut pos = last_space(&cadena, cadena.len() as isize - end_pad);
                if pos != -1 {
                    pos = last_space(&cadena, pos - 1);
                    if pos != -1 && substr(&cadena, pos + 1, pos + 5) == b"SON " {
                        it = It::Definir;
                        let mut nc = substr(&cadena, 0, pos + 1);
                        nc.extend_from_slice(b"COMO");
                        nc.extend_from_slice(&substr(&cadena, pos + 4, cadena.len() as isize));
                        cadena = nc;
                    } else if pos != -1 && substr(&cadena, pos + 1, pos + 4) == b"ES " {
                        it = It::Definir;
                        let mut nc = substr(&cadena, 0, pos + 1);
                        nc.extend_from_slice(b"COMO");
                        nc.extend_from_slice(&substr(&cadena, pos + 3, cadena.len() as isize));
                        cadena = nc;
                    }
                }
            }
            if it != It::Asignar && it != It::Definir {
                let l2 = cadena.len();
                let mut p = 0usize;
                while p < l2 && es_letra(cadena[p], true) {
                    p += 1;
                }
                if p > 0 && inter.es_funcion(&cadena[..p]).is_some() {
                    it = It::Invocar;
                }
            }
        }
    }

    /* ---- condiciones coloquiales ---- */
    {
        let mut push_err = |m: &[u8], code: i32| {
            inter.parse_errors.push(PSeIntError::new(m.to_vec(), line_no, true, code));
        };
        let c2 = syn_check_aux2(&cadena, &mut push_err);
        cadena = c2;
    }
    // verificación de operadores y compactación de espacios
    let allow_multiple =
        it != It::DeOtroModo && it != It::Asignar && it != It::Opcion;
    {
        let mut on_split = |rest: &[u8]| {
            let t = trim_esp(rest).to_vec();
            if !t.is_empty() {
                prog.insert(x + 1, t, line_no);
            }
        };
        let mut push_err = |m: &[u8], code: i32| {
            inter.parse_errors.push(PSeIntError::new(m.to_vec(), line_no, true, code));
        };
        let c3 = syn_check_aux3(
            &cadena,
            allow_multiple,
            it == It::Opcion,
            &mut on_split,
            &mut push_err,
        );
        cadena = c3;
    }

    /* ---- cortar después de HACER ---- */
    {
        let mut comillas = false;
        let len2 = cadena.len();
        let mut tmp = 0usize;
        while tmp < len2 {
            let c = cadena[tmp];
            if c == b'\'' {
                comillas = !comillas;
            } else if !comillas
                && tmp + 5 < len2
                && substr(&cadena, tmp as isize, tmp as isize + 6) == b"HACER "
            {
                let t = trim_esp(&substr(&cadena, tmp as isize + 5, len2 as isize)).to_vec();
                prog.insert(x + 1, t, line_no);
                cadena = substr(&cadena, 0, tmp as isize + 5);
                break;
            }
            tmp += 1;
        }
    }
    if cadena.last() == Some(&b',') {
        return Err(err_at(lat("Parámetro nulo."), line_no, 31));
    }
    while !cadena.is_empty() && cadena[0] == b';' && cadena.len() > 1 {
        cadena = substr(&cadena, 1, cadena.len() as isize);
    }
    // si la línea anterior era SI, debe seguir ENTONCES
    if x > 0 && prog.lines[x - 1].r#type == It::Si {
        if it != It::Entonces && it != It::Null && it != It::Error {
            if lazy {
                prog.insert(x, lat("ENTONCES"), line_no);
                prog.lines[x].r#type = It::Entonces;
                x += 1;
            } else {
                return Err(err_at(lat("Se esperaba ENTONCES."), line_no, 32));
            }
        }
    }
    // si entramos en SEGUN, lo siguiente debe ser opción
    if bucles.last().map(|b| b.r#type) == Some(It::Segun)
        && x > 0
        && prog.lines[x - 1].r#type == It::Segun
        && !cadena.is_empty()
    {
        if it != It::Opcion {
            return Err(err_at(lat("Se esperaba <opción>:."), line_no, 33));
        }
    }
    // punto y coma en instrucciones secuenciales
    let lleva_pyc = matches!(
        it,
        It::Dimension
            | It::Definir
            | It::Escribir
            | It::EscribirNl
            | It::Asignar
            | It::Leer
            | It::Esperar
            | It::EsperarTecla
            | It::BorrarPantalla
            | It::Invocar
    );
    if lleva_pyc && (cadena.is_empty() || cadena[cadena.len() - 1] != b';') {
        cadena.push(b';');
    }
    while cadena.last() == Some(&b' ') {
        cadena.pop();
    }
    cadena = replace_word(&cadena, b" HASTA-", b" HASTA -");
    cadena = replace_word(&cadena, b" PASO-", b" PASO -");
    cadena = replace_word(&cadena, b" QUE-", b" QUE -");

    /* ---- procesos y subprocesos (JS 794-840) ---- */
    if it == It::Subproceso || it == It::Proceso {
        if *in_process {
            // informar estructuras sin cerrar (InformUnclosedLoops)
            while !bucles.is_empty() {
                let b = bucles.pop().unwrap();
                if let Err(e) = err_unclosed(&b) {
                    inter.parse_errors.push(e);
                }
            }
        }
        *in_process = true;
        let es_proceso = it == It::Proceso;
        let nombre = extraer_nombre_de_sub_proceso(&cadena);
        {
            let f = inter
                .subprocesos
                .entry(nombre.clone())
                .or_insert_with(|| parsear_cabecera_de_sub_proceso(&cadena, es_proceso));
            f.line_start = x as i32;
        }
        let nombres = inter
            .subprocesos
            .get(&nombre)
            .map(|f| f.nombres.clone())
            .unwrap_or_default();
        *current_func = Some(nombre.clone()); // currentFunc = entry del mapa (JS 805-806)
        bucles.push(Bucle {
            r#type: if es_proceso { It::Proceso } else { It::Subproceso },
            user_line: line_no,
            func_name: Some(nombre.clone()),
        });
        let mem = memoria::memoria_subproceso(inter.lang.base_zero_arrays, nombres);
        inter.memoria = mem.clone();
        if let Some(f) = inter.subprocesos.get_mut(&nombre) {
            f.memoria = Some(mem);
        }
    }
    if !*in_process && it != It::Null && !cadena.is_empty() {
        return Err(err_at(
            lat("Instrucción fuera de proceso/subproceso."),
            line_no,
            43,
        ));
    }
    if it == It::FinProceso || it == It::FinSubproceso {
        let sub = it == It::FinSubproceso;
        *in_process = false;
        let nombre_esperado = bucles.last().and_then(|b| b.func_name.clone());
        let match_top = bucles.last().map(|b| {
            if sub {
                b.r#type == It::Subproceso
            } else {
                b.r#type == It::Proceso
            }
        }).unwrap_or(false);
        if match_top {
            if let Some(n) = &nombre_esperado {
                if let Some(f) = inter.subprocesos.get_mut(n) {
                    f.line_end = x as i32;
                }
            }
            // currentFunc === closing && currentFunc.nombres[0].length
            if let (Some(cf), Some(ne)) = (current_func.as_ref(), nombre_esperado.as_ref()) {
                if cf == ne {
                    let ret_name = inter
                        .subprocesos
                        .get(ne)
                        .and_then(|f| f.nombres.get(0).cloned())
                        .unwrap_or_default();
                    if !ret_name.is_empty() {
                        let ret_t = memoria::leer_tipo(&inter.memoria, &ret_name);
                        if let Some(f) = inter.subprocesos.get_mut(ne) {
                            if !f.tipos.is_empty() {
                                f.tipos[0] = ret_t;
                            }
                        }
                    }
                }
            }
            *current_func = None;
            bucles.pop();
        } else {
            let match_first = bucles.first().map(|b| {
                if sub {
                    b.r#type == It::Subproceso
                } else {
                    b.r#type == It::Proceso
                }
            }).unwrap_or(false);
            if match_first {
                if let Some(n) = bucles.first().and_then(|b| b.func_name.clone()) {
                    if let Some(f) = inter.subprocesos.get_mut(&n) {
                        f.line_end = x as i32;
                    }
                }
                if !bucles.is_empty() {
                    bucles.remove(0);
                }
                while !bucles.is_empty() {
                    let b = bucles.pop().unwrap();
                    if let Err(e) = err_unclosed(&b) {
                        inter.parse_errors.push(e);
                    }
                }
            } else {
                return Err(err_at(
                    if sub {
                        lat("FINSUBPROCESO mal colocado.")
                    } else {
                        lat("FINPROCESO mal colocado.")
                    },
                    line_no,
                    308,
                ));
            }
        }
        inter.memoria = inter.global_memoria.clone();
    }

    /* ---- validación por instrucción (JS 844-1282: catch interno) ---- */
    match validate_inner(inter, prog, &mut cadena, it, x, line_no, err_count0) {
        Ok(()) => {}
        Err(RunError::PSeint(e)) if e.is_syntax => {
            if std::env::var("PSL_TRACE").is_ok() {
                eprintln!("[catch-int] x={} ln={} code={} msg={:?}", x, line_no, e.code, String::from_utf8_lossy(&e.msg));
            }
            inter.parse_errors
                .push(PSeIntError::new(e.msg, line_no, true, e.code));
        }
        Err(e) => return Err(e),
    }

    /* ---- control de cierre de bucles (JS 1284-1307) ---- */
    if it == It::FinSegun {
        if bucles.last().map(|b| b.r#type) == Some(It::Segun) {
            bucles.pop();
        } else {
            return Err(err_at(lat("FINSEGUN mal colocado."), line_no, 107));
        }
    }
    if it == It::FinPara {
        if matches!(
            bucles.last().map(|b| b.r#type),
            Some(It::Para) | Some(It::ParaCada)
        ) {
            bucles.pop();
        } else {
            return Err(err_at(lat("FINPARA mal colocado."), line_no, 108));
        }
    }
    if it == It::FinMientras {
        if bucles.last().map(|b| b.r#type) == Some(It::Mientras) {
            bucles.pop();
        } else {
            return Err(err_at(lat("FINMIENTRAS mal colocado."), line_no, 109));
        }
    }
    if it == It::FinSi {
        if matches!(bucles.last().map(|b| b.r#type), Some(It::Si) | Some(It::Sino)) {
            bucles.pop();
        } else {
            return Err(err_at(lat("FINSI mal colocado."), line_no, 110));
        }
    }
    if it == It::HastaQue || it == It::MientrasQue {
        if bucles.last().map(|b| b.r#type) == Some(It::Repetir) {
            bucles.pop();
        } else if it == It::MientrasQue {
            return Err(err_at(lat("MIENTRAS QUE mal colocado."), line_no, 270));
        } else {
            return Err(err_at(lat("HASTA QUE mal colocado."), line_no, 111));
        }
    }
    if x > 0
        && it == It::Sino
        && matches!(prog.lines[x - 1].r#type, It::Si | It::Entonces)
    {
        return Err(err_at(
            lat("Debe haber acciones en la salida por verdadero."),
            line_no,
            113,
        ));
    }

    /* ---- asignación final de la línea (JS 1309-1312) ---- */
    if trace {
        eprintln!(
            "[line] x={} ln={} it={:?} bucles={:?} cadena={:?}",
            x, line_no, it,
            bucles.iter().map(|b| (b.r#type as u8, b.user_line)).collect::<Vec<_>>(),
            String::from_utf8_lossy(&cadena)
        );
    }
    prog.lines[x].r#type = it;
    if (it == It::Null || it == It::Error) && (cadena.is_empty() || cadena == b";") {
        prog.erase(x);
        return Ok(Step::Stay);
    }
    prog.lines[x].text = type2str(it, &cadena);
    Ok(Step::Next(x))
}

/* ------------------------------------------------------------------ */
/* validate: validación por instrucción (JS 844-1277)                  */
/* ------------------------------------------------------------------ */

#[allow(clippy::too_many_arguments)]
fn validate_inner(
    inter: &mut Interpreter,
    prog: &mut Programa,
    cadena: &mut Vec<u8>,
    it: It,
    x: usize,
    line_no: i32,
    err_count0: usize,
) -> Result<(), RunError> {
    let lazy = inter.lang.lazy_syntax;
    let integer_only = inter.lang.integer_only_switch;
    let allow_dyn = inter.lang.allow_dynamic_dimensions;

    /* ---- DEFINIR (JS 845-897) ---- */
    if it == It::Definir {
        if cadena.is_empty() || cadena == b";" {
            return Err(err_at(lat("Faltan parámetros."), line_no, 44));
        }
        if cadena.last() != Some(&b';') {
            cadena.push(b';');
        }
        let mut def_tipo: Vec<u8> = Vec::new();
        let pos_tipo = last_space(cadena, cadena.len() as isize - 1);
        if pos_tipo != -1 {
            def_tipo = fix_acentos(&substr(cadena, pos_tipo + 1, cadena.len() as isize - 1));
            *cadena = substr(cadena, 0, pos_tipo + 1);
        }
        let dt: &[u8] = &def_tipo;
        if dt == b"ENTEROS" || dt == b"ENTERAS" || dt == b"ENTERA" {
            def_tipo = b"ENTERO".to_vec();
        } else if dt == b"REALES"
            || dt == b"NUMERO"
            || dt == b"NUMEROS"
            || dt == b"NUMERICA"
            || dt == b"NUMERICO"
            || dt == b"NUMERICAS"
            || dt == b"NUMERICOS"
            || dt == b"N\xDAMERO"
            || dt == b"N\xDAMEROS"
            || dt == b"NUM\xC9RICO"
            || dt == b"NUM\xC9RICA"
        {
            def_tipo = b"REAL".to_vec();
        } else if dt == b"CARACTER"
            || dt == b"CARACTERES"
            || dt == b"TEXTO"
            || dt == b"TEXTOS"
            || dt == b"CADENA"
            || dt == b"CADENAS"
            || dt == b"CAR\xC1CTER"
        {
            def_tipo = b"CARACTER".to_vec();
        } else if dt == b"LOGICOS"
            || dt == b"LOGICAS"
            || dt == b"LOGICA"
            || dt == b"L\xD3GICO"
            || dt == b"L\xD3GICA"
        {
            def_tipo = b"LOGICO".to_vec();
        }
        cadena.extend_from_slice(&def_tipo);
        cadena.push(b';');
        let (tipo_def, largo_tipo): (Tipo, usize) =
            if right_compare(cadena, b" COMO REAL;") {
                (VT_NUMERICA, 11)
            } else if right_compare(cadena, b" COMO ENTERO;") {
                (VT_NUMERICA_ENTERA, 13)
            } else if right_compare(cadena, b" COMO LOGICO;") {
                (VT_LOGICA, 13)
            } else if right_compare(cadena, b" COMO CARACTER;") {
                (VT_CARACTER, 15)
            } else {
                return Err(err_at(
                    lat("Falta tipo de dato o tipo no válido."),
                    line_no,
                    46,
                ));
            };
        let cut_pos = cadena.len() - largo_tipo;
        // el JS REEMPLAZA el espacio por ',' (no inserta)
        {
            let mut nueva = substr(cadena, 0, cut_pos as isize);
            nueva.push(b',');
            nueva.extend_from_slice(&substr(cadena, cut_pos as isize + 1, cadena.len() as isize));
            *cadena = nueva;
        }
        let lista_nombres = substr(cadena, 0, cut_pos as isize + 1);
        let is_entero = tv_eq(tipo_def, VT_NUMERICA_ENTERA);
        // split en línea (sin empujar el resto final, como el original)
        let mut parts_d: Vec<Vec<u8>> = Vec::new();
        {
            let mut tmp3 = 0usize;
            let mut tmp2 = 0i32;
            for tmp1 in 0..lista_nombres.len() {
                let ch = lista_nombres[tmp1];
                if ch == b'(' {
                    tmp2 += 1;
                }
                if ch == b')' {
                    tmp2 -= 1;
                }
                if tmp2 == 0 && ch == b',' {
                    parts_d.push(substr(&lista_nombres, tmp3 as isize, tmp1 as isize));
                    tmp3 = tmp1 + 1;
                }
            }
        }
        soft_loop(inter, line_no, parts_d, |inter, nombre| {
            if idx_of(&nombre, b"(", 0) == -1 {
                if !check_variable(&nombre, inter, 0) {
                    return Err(err_ident(&nombre, line_no, 48));
                }
                if memoria::es_argumento(&inter.memoria, &nombre) {
                    return Err(err_at(
                        lat("No debe redefinir el tipo de un argumento."),
                        line_no,
                        222,
                    ));
                }
                memoria::definir_tipo(&inter.memoria, &nombre, tipo_def, Some(is_entero));
            } else {
                let p = idx_of(&nombre, b"(", 0);
                let mut m = lat("No debe utilizar subíndices (");
                m.extend_from_slice(&substr(&nombre, 0, p));
                m.extend_from_slice(b").");
                return Err(err_at(m, line_no, 212));
            }
            Ok(())
        })?;
        // restaurar (reemplazar la ',' insertada por un espacio)
        let mut restored = substr(cadena, 0, cut_pos as isize);
        restored.push(b' ');
        restored.extend_from_slice(&substr(cadena, cut_pos as isize + 1, cadena.len() as isize));
        *cadena = restored;
    }

    /* ---- ESCRIBIR / ESCRIBIR_SIN_SALTAR (JS 898-927) ---- */
    if it == It::Escribir || it == It::EscribirNl {
        if cadena.is_empty() || cadena == b";" {
            return Err(err_at(lat("Faltan parámetros."), line_no, 53));
        }
        let mut tmp: Vec<u8> = if cadena.last() == Some(&b';') {
            substr(cadena, 0, cadena.len() as isize - 1)
        } else {
            cadena.clone()
        };
        tmp.push(b',');
        let mut comillas = false;
        let mut parentesis = 0i32;
        let mut last_i = 0usize;
        let idxs: Vec<usize> = (0..tmp.len()).collect();
        soft_loop(inter, line_no, idxs, |_inter, i| {
            let ch = tmp[i];
            if ch == b'\'' {
                comillas = !comillas;
                return Ok(());
            } else if comillas {
                return Ok(());
            }
            if ch == b'(' {
                parentesis += 1;
            }
            if ch == b')' {
                parentesis -= 1;
            }
            if i > 0 && i < tmp.len() - 1 {
                if lazy && tmp[i] == b' ' {
                    tmp[i] = b',';
                }
                if tmp[i] == b' '
                    && tmp[i - 1] != b'&'
                    && tmp[i - 1] != b'|'
                    && tmp[i + 1] != b'&'
                    && tmp[i + 1] != b'|'
                {
                    return Err(err_at(lat("Se esperaba fin de expresión."), line_no, 54));
                }
            }
            if parentesis == 0 && tmp[i] == b',' {
                last_i = i + 1; // (lastI: no se reutiliza en el original)
            }
            Ok(())
        })?;
        *cadena = substr(&tmp, 0, tmp.len() as isize - 1);
        cadena.push(b';');
        if inter.parse_errors.len() == err_count0 {
            let partes = split_top_level(&substr(&tmp, 0, tmp.len() as isize - 1));
            soft_loop(inter, line_no, partes, |inter, p| {
                if !js_trim(&p).is_empty() {
                    inter.evaluar_estatico(&p, None, line_no)?;
                }
                Ok(())
            })?;
        }
        let _ = last_i;
    }

    /* ---- ESPERAR (JS 928-947) ---- */
    if it == It::Esperar {
        if cadena.is_empty() || cadena == b";" {
            return Err(err_at(lat("Faltan parámetros."), line_no, 217));
        }
        let mut args = cadena.clone();
        if right_compare(&args, b" SEGUNDOS;") {
            args = substr(&args, 0, args.len() as isize - 10);
        } else if right_compare(&args, b" SEGUNDO;") {
            args = substr(&args, 0, args.len() as isize - 9);
        } else if right_compare(&args, b" MILISEGUNDOS;") {
            args = substr(&args, 0, args.len() as isize - 14);
        } else if right_compare(&args, b" MILISEGUNDO;") {
            args = substr(&args, 0, args.len() as isize - 13);
        } else {
            return Err(err_at(
                lat("Falta unidad o unidad desconocida."),
                line_no,
                218,
            ));
        }
        if inter.parse_errors.len() == err_count0 {
            let idxs: Vec<usize> = (0..args.len()).collect();
            soft_loop(inter, line_no, idxs, |_inter, ti| {
                if args[ti] == b' ' {
                    return Err(err_at(lat("Se esperaba una sola expresión."), line_no, 240));
                }
                Ok(())
            })?;
            let res = inter.evaluar_estatico(&args, Some(VT_NUMERICA), line_no)?;
            if res.is_ok() && !res.can_be_real() {
                return Err(err_at(
                    lat("La longitud del intervalo debe ser numérica."),
                    line_no,
                    219,
                ));
            }
        }
    }

    /* ---- DIMENSION (JS 948-989) ---- */
    if it == It::Dimension {
        if cadena.is_empty() || cadena == b";" {
            return Err(err_at(lat("Faltan parámetros."), line_no, 56));
        }
        let mut tmp: Vec<u8> = if cadena.last() == Some(&b';') {
            substr(cadena, 0, cadena.len() as isize - 1)
        } else {
            cadena.clone()
        };
        tmp.push(b',');
        let mut parts_m: Vec<Vec<u8>> = Vec::new();
        {
            let mut tmp2 = 0i32;
            let mut tmp3 = 0usize;
            for tmp1 in 0..tmp.len() {
                let ch = tmp[tmp1];
                if ch == b'(' {
                    tmp2 += 1;
                }
                if ch == b')' {
                    tmp2 -= 1;
                }
                if tmp2 == 0 && ch == b',' {
                    parts_m.push(substr(&tmp, tmp3 as isize, tmp1 as isize));
                    tmp3 = tmp1 + 1;
                }
            }
        }
        soft_loop(inter, line_no, parts_m, |inter, str_| {
            let p = idx_of(&str_, b"(", 0);
            if p == -1 {
                if !check_variable(&str_, inter, 0) {
                    return Err(err_ident(&str_, line_no, 59));
                }
                if !memoria::esta_definida(&inter.memoria, &str_) {
                    memoria::definir_tipo(&inter.memoria, &str_, tv_clone(VT_DESCONOCIDO), None);
                }
                return Err(err_at(lat("Faltan subíndices."), line_no, 58));
            }
            let aname = substr(&str_, 0, p);
            if !check_variable(&aname, inter, 0) {
                return Err(err_ident(&aname, line_no, 60));
            }
            if memoria::es_argumento(&inter.memoria, &aname) {
                return Err(err_at(
                    lat("No debe redimensionar un argumento."),
                    line_no,
                    223,
                ));
            }
            if inter.parse_errors.len() == err_count0 {
                let mut dims_part = substr(&str_, p + 1, str_.len() as isize);
                if dims_part.last() == Some(&b')') {
                    dims_part = substr(&dims_part, 0, dims_part.len() as isize - 1);
                }
                let dim_exprs = split_top_level(&dims_part);
                let mut dims: Vec<i32> = vec![dim_exprs.len() as i32];
                soft_loop(inter, line_no, dim_exprs, |inter, d| {
                    if js_trim(&d).is_empty() {
                        return Err(err_at(lat("Parámetro nulo."), line_no, 61));
                    }
                    let mut in_s = false;
                    let mut has_letter = false;
                    for &ch in &d {
                        if ch == b'\'' {
                            in_s = !in_s;
                        } else if !in_s && es_letra(ch, false) {
                            has_letter = true;
                            break;
                        }
                    }
                    if has_letter && !allow_dyn {
                        return Err(err_at(
                            lat("Las dimensiones deben ser constantes."),
                            line_no,
                            153,
                        ));
                    }
                    let res = inter.evaluar_estatico(&d, Some(VT_NUMERICA), line_no)?;
                    if !res.is_ok() {
                        dims.push(-1);
                        return Ok(());
                    }
                    if !res.can_be_real() {
                        return Err(err_at(lat("No coinciden los tipos."), line_no, 62));
                    }
                    dims.push(if has_letter { -1 } else { res.as_int() });
                    Ok(())
                })?;
                memoria::agregar_arreglo(&inter.memoria, &aname, &dims);
            }
            Ok(())
        })?;
    }

    /* ---- LEER (JS 990-1032) ---- */
    if it == It::Leer {
        if cadena.is_empty() || cadena == b";" {
            return Err(err_at(lat("Faltan parámetros."), line_no, 63));
        }
        let mut tmp: Vec<u8> = if cadena.last() == Some(&b';') {
            let mut t = substr(cadena, 0, cadena.len() as isize - 1);
            t.push(b',');
            t
        } else {
            let mut t = cadena.clone();
            t.push(b',');
            t
        };
        let mut parentesis = 0i32;
        let mut in_str = false;
        let idxs_l: Vec<usize> = (0..tmp.len()).collect();
        soft_loop(inter, line_no, idxs_l, |_inter, i| {
            let ch = tmp[i];
            if ch == b'\'' {
                in_str = !in_str;
                return Ok(());
            }
            if in_str {
                return Ok(());
            }
            if ch == b'(' {
                parentesis += 1;
            }
            if ch == b')' {
                parentesis -= 1;
            }
            if i > 0 && i < tmp.len() - 1 {
                if lazy && tmp[i] == b' ' {
                    tmp[i] = b',';
                }
                if tmp[i] == b' '
                    && tmp[i - 1] != b'&'
                    && tmp[i - 1] != b'|'
                    && tmp[i + 1] != b'&'
                    && tmp[i + 1] != b'|'
                {
                    return Err(err_at(
                        lat("Se esperaba fin de expresión."),
                        line_no,
                        64,
                    ));
                }
            }
            let _ = parentesis;
            Ok(())
        })?;
        let mut nueva = substr(&tmp, 0, tmp.len() as isize - 1);
        nueva.push(b';');
        *cadena = nueva;
        let partes_l = split_top_level(&substr(&tmp, 0, tmp.len() as isize - 1));
        soft_loop(inter, line_no, partes_l, |inter, vname| {
            if js_trim(&vname).is_empty() {
                return Ok(());
            }
            let pi = idx_of(&vname, b"(", 0);
            if pi == -1 {
                if !check_variable(&vname, inter, 0) {
                    return Err(err_ident(&vname, line_no, 65));
                }
                if !memoria::esta_definida(&inter.memoria, &vname) {
                    memoria::definir_tipo(&inter.memoria, &vname, tv_clone(VT_DESCONOCIDO), None);
                }
                if memoria::leer_dims(&inter.memoria, &vname).is_some() {
                    let mut m = lat("Faltan subíndices para el arreglo (");
                    m.extend_from_slice(&vname);
                    m.extend_from_slice(b").");
                    return Err(err_at(m, line_no, 255));
                }
            } else {
                let aname = substr(&vname, 0, pi);
                if !memoria::es_argumento(&inter.memoria, &aname) {
                    if !check_variable(&aname, inter, 0) {
                        return Err(err_ident(&aname, line_no, 66));
                    }
                    if !memoria::esta_definida(&inter.memoria, &aname) {
                        memoria::definir_tipo(&inter.memoria, &aname, tv_clone(VT_DESCONOCIDO), None);
                    }
                    if memoria::leer_dims(&inter.memoria, &aname).is_none() {
                        let mut m = lat("La variable (");
                        m.extend_from_slice(&aname);
                        m.extend_from_slice(b") no es un arreglo.");
                        return Err(err_at(m, line_no, 256));
                    } else if inter.parse_errors.len() == err_count0 {
                        let opts = CheckDimsOpts {
                            count_code: 300,
                            static_count_code: 257,
                            static_numeric: true,
                            static_numeric_code: 154,
                        };
                        check_dims(inter, &vname, &opts)?;
                    }
                }
            }
            Ok(())
        })?;
    }

    /* ---- PARA (JS 1033-1081) ---- */
    if it == It::Para {
        let mut str: Vec<u8> = cadena.clone();
        if idx_of(&str, b" ", 0) == -1 {
            inter.parse_errors.push(PSeIntError::new(lat(""), line_no, true, 70));
        }
        if !rcf(&str, b" HACER") {
            if lazy {
                str.extend_from_slice(b" HACER");
                cadena.extend_from_slice(b" HACER");
            } else {
                return Err(err_at(lat("Falta HACER."), line_no, 71));
            }
        }
        if rcf(&str, b" HACER") {
            let sp = idx_of(&str, b" ", 0);
            let asg = substr(&str, 0, sp);
            if idx_of(&asg, b"<-", 0) == -1 {
                return Err(err_at(lat("Se esperaba asignación."), line_no, 72));
            }
            if asg == b"<-"
                || right_compare(&asg, b"<-HASTA")
                || right_compare(&asg, b"<-CON PASO")
                || left_compare(&asg, b"<-")
            {
                return Err(err_at(lat("Asignación incompleta."), line_no, 73));
            }
            let ci0 = idx_of(cadena, b"<-", 0);
            let mut resto: Vec<u8> = if ci0 != -1 {
                substr(cadena, ci0 as isize + 2, cadena.len() as isize)
            } else {
                substr(cadena, sp as isize + 1, cadena.len() as isize)
            };
            // saltar el valor inicial (entre paréntesis)
            let mut pos = 0usize;
            if resto.first() == Some(&b'(') {
                let mut depth = 0i32;
                let mut instr = false;
                let mut p2 = 0usize;
                while p2 < resto.len() {
                    let ch = resto[p2];
                    if ch == b'\'' {
                        instr = !instr;
                    } else if !instr {
                        if ch == b'(' {
                            depth += 1;
                        } else if ch == b')' {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                    }
                    p2 += 1;
                }
                pos = p2 + 1;
            }
            let cola = substr(&resto, pos as isize, resto.len() as isize);
            let pos_h = idx_of(&cola, b" HASTA ", 0);
            let pos_c = idx_of(&cola, b" CON PASO ", 0);
            if pos_h == -1 && pos_c != -1 && left_compare(&cola, b" CON PASO ") {
                return Err(err_at(
                    lat("CON PASO va después de HASTA."),
                    line_no,
                    216,
                ));
            } else if pos_c != -1 && pos_h != -1 && (pos_c as isize) < pos_h {
                if lazy {
                    // reordenar: "CON PASO P" al final
                    let e = idx_from(&cola, b" ", (pos_c as usize) + 10);
                    let paso = if e == -1 {
                        substr(&cola, pos_c as isize, cola.len() as isize)
                    } else {
                        substr(&cola, pos_c as isize, e)
                    };
                    let sin_paso = if e == -1 {
                        substr(&cola, 0, pos_c as isize)
                    } else {
                        let mut v = substr(&cola, 0, pos_c as isize);
                        v.extend_from_slice(&substr(&cola, e, cola.len() as isize));
                        v
                    };
                    let mut sin_hacer = substr(&sin_paso, 0, sin_paso.len() as isize - 6);
                    // cadena = cadena.substring(0, indexOf(' ')+1) + resto.substring(0,pos) + sinHacer + paso + ' HACER'
                    let mut nueva = substr(cadena, 0, sp as isize + 1);
                    nueva.extend_from_slice(&substr(&resto, 0, pos as isize));
                    nueva.extend_from_slice(&sin_hacer);
                    nueva.extend_from_slice(&paso);
                    nueva.extend_from_slice(b" HACER");
                    *cadena = nueva;
                    let _ = &mut sin_hacer;
                } else {
                    return Err(err_at(
                        lat("CON PASO va después de HASTA."),
                        line_no,
                        216,
                    ));
                }
            } else if pos_h == -1 {
                return Err(err_at(lat("Falta HASTA."), line_no, 78));
            } else if left_compare(&substr(&cola, pos_h as isize, cola.len() as isize), b" HASTA HACER") {
                return Err(err_at(
                    lat("Falta el valor final del PARA."),
                    line_no,
                    79,
                ));
            } else {
                let despues = substr(
                    &cola,
                    pos_h as isize + 7,
                    cola.len() as isize - 6,
                );
                let pc2 = idx_of(&despues, b" CON PASO ", 0);
                if pc2 != -1 {
                    let paso_raw = substr(
                        &despues,
                        pc2 as isize + 10,
                        despues.len() as isize,
                    );
                    let paso_v = js_trim(&paso_raw);
                    if paso_v.is_empty() {
                        return Err(err_at(
                            lat("Falta el valor del paso."),
                            line_no,
                            258,
                        ));
                    }
                } else if right_compare(&despues, b" CON PASO") {
                    return Err(err_at(lat("Falta el valor del paso."), line_no, 258));
                }
            }
        }
    }

    /* ---- chequeo estático del PARA (JS 1082-1109) ---- */
    if it == It::Para && inter.parse_errors.len() == err_count0 {
        let ci_c = idx_of(cadena, b"<-", 0);
        let sp_c = idx_of(cadena, b" ", 0);
        let contador: Vec<u8> = if ci_c != -1 {
            substr(cadena, 0, ci_c)
        } else {
            substr(cadena, 0, sp_c)
        };
        if !check_variable(&contador, inter, 0) {
            let mut m = lat("Identificador no válido (");
            m.extend_from_slice(&contador);
            m.extend_from_slice(b").");
            return Err(err_at(m, line_no, 74));
        }
        memoria::definir_tipo(&inter.memoria, &contador, tv_clone(VT_NUMERICA), None);
        let ci0b = idx_of(cadena, b"<-", 0);
        let resto2: Vec<u8> = if ci0b != -1 {
            substr(cadena, ci0b as isize + 2, cadena.len() as isize)
        } else {
            substr(cadena, sp_c as isize + 1, cadena.len() as isize)
        };
        let mut init_end = 0usize;
        if resto2.first() == Some(&b'(') {
            let mut depth = 0i32;
            let mut instr2 = false;
            let mut p2 = 0usize;
            while p2 < resto2.len() {
                let ch = resto2[p2];
                if ch == b'\'' {
                    instr2 = !instr2;
                } else if !instr2 {
                    if ch == b'(' {
                        depth += 1;
                    } else if ch == b')' {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                }
                p2 += 1;
            }
            init_end = p2 + 1;
        }
        let init_expr = substr(&resto2, 1, init_end as isize - 1);
        let cola2 = substr(&resto2, init_end as isize, resto2.len() as isize);
        let ph2 = idx_of(&cola2, b" HASTA ", 0);
        let resto3 = substr(&cola2, ph2 as isize + 7, cola2.len() as isize - 6);
        let pc2 = idx_of(&resto3, b" CON PASO ", 0);
        let final_expr: Vec<u8> = if pc2 == -1 {
            resto3.clone()
        } else {
            substr(&resto3, 0, pc2)
        };
        let paso_expr: Option<Vec<u8>> = if pc2 == -1 {
            None
        } else {
            Some(substr(&resto3, pc2 as isize + 10, resto3.len() as isize))
        };
        let rc = inter.evaluar_estatico(&contador, Some(tv_clone(VT_NUMERICA)), line_no)?;
        if rc.is_ok() && !rc.can_be_real() {
            return Err(err_at(lat("No coinciden los tipos."), line_no, 76));
        }
        let ri = inter.evaluar_estatico(&init_expr, Some(tv_clone(VT_NUMERICA)), line_no)?;
        if ri.is_ok() && !ri.can_be_real() {
            return Err(err_at(lat("No coinciden los tipos."), line_no, 77));
        }
        let rf = inter.evaluar_estatico(&final_expr, Some(tv_clone(VT_NUMERICA)), line_no)?;
        if rf.is_ok() && !rf.can_be_real() {
            return Err(err_at(
                lat("No coinciden los tipos."),
                line_no,
                if pc2 == -1 { 80 } else { 81 },
            ));
        }
        if let Some(pe) = &paso_expr {
            let rp = inter.evaluar_estatico(pe, Some(tv_clone(VT_NUMERICA)), line_no)?;
            if rp.is_ok() && !rp.can_be_real() {
                return Err(err_at(lat("No coinciden los tipos."), line_no, 84));
            }
        }
    }

    /* ---- PARACADA (JS 1110-1126) ---- */
    if it == It::ParaCada {
        let mut str: Vec<u8> = cadena.clone();
        if idx_of(&str, b" ", 0) == -1 {
            inter.parse_errors.push(PSeIntError::new(lat(""), line_no, true, 70));
        }
        if !rcf(&str, b" HACER") {
            if lazy {
                str.extend_from_slice(b" HACER");
                cadena.extend_from_slice(b" HACER");
            } else {
                return Err(err_at(lat("Falta HACER."), line_no, 71));
            }
        }
        let mut pi = 0usize;
        while pi < str.len() && str[pi] != b' ' {
            pi += 1;
        }
        let var_name = substr(&str, 0, pi as isize);
        if !check_variable(&var_name, inter, 0) {
            inter
                .parse_errors
                .push(PSeIntError::new(lat(""), line_no, true, 259));
        }
        if substr(&str, pi as isize, (pi + 4) as isize) == b" EN " {
            // cadena = cadena.substring(0,pi) + ' DE ' + cadena.substring(pi+4)
            let mut nueva = substr(cadena, 0, pi as isize);
            nueva.extend_from_slice(b" DE ");
            nueva.extend_from_slice(&substr(cadena, (pi + 4) as isize, cadena.len() as isize));
            *cadena = nueva;
        } else if substr(&str, pi as isize, (pi + 4) as isize) != b" DE " {
            return Err(err_at(lat("Se esperaba DE o EN."), line_no, 260));
        } else {
            let di = idx_of(cadena, b" DE ", 0);
            let arr = substr(cadena, di as isize + 4, cadena.len() as isize - 6);
            if !check_variable(&arr, inter, 0) {
                let mut m = lat("Identificador no válido (");
                m.extend_from_slice(&arr);
                m.extend_from_slice(b").");
                return Err(err_at(m, line_no, 261));
            }
        }
    }

    /* ---- OPCION (JS 1127-1138) ---- */
    if it == It::Opcion {
        if lazy {
            // replace(/ O /g, ',').replace(/\|/g, ',')
            let mut res: Vec<u8> = Vec::with_capacity(cadena.len());
            let mut i = 0usize;
            while i < cadena.len() {
                if i + 2 < cadena.len()
                    && cadena[i] == b' '
                    && cadena[i + 1] == b'O'
                    && cadena[i + 2] == b' '
                {
                    res.push(b',');
                    i += 3;
                } else {
                    if cadena[i] == b'|' {
                        res.push(b',');
                    } else {
                        res.push(cadena[i]);
                    }
                    i += 1;
                }
            }
            *cadena = res;
        }
        if cadena.last() != Some(&b':') {
            cadena.push(b':');
        }
        if inter.parse_errors.len() == err_count0 {
            let forced = if integer_only {
                tv_clone(VT_NUMERICA)
            } else {
                tv_clone(VT_CARACTER_O_NUMERICA)
            };
            let partes_o = split_top_level(&substr(cadena, 0, cadena.len() as isize - 1));
            soft_loop(inter, line_no, partes_o, |inter, o| {
                let res = inter.evaluar_estatico(&o, Some(forced.clone()), line_no)?;
                if res.is_ok() && !res.can_be_real() && integer_only {
                    return Err(err_at(
                        lat("Las opciones deben ser de tipo numérico."),
                        line_no,
                        203,
                    ));
                }
                Ok(())
            })?;
        }
    }

    /* ---- ASIGNAR (JS 1139-1158) ---- */
    if it == It::Asignar {
        let pos_flecha = idx_of(cadena, b"<-", 0);
        if pos_flecha == -1 {
            return Err(err_at(lat("Asignación incompleta."), line_no, 85));
        }
        let vname = substr(cadena, 0, pos_flecha);
        if vname.is_empty() {
            return Err(err_at(lat("Asignación incompleta."), line_no, 85));
        }
        // vname.replace(/\(.*$/, '')
        let corte = idx_of(&vname, b"(", 0);
        let vname_base = if corte == -1 {
            vname.clone()
        } else {
            substr(&vname, 0, corte)
        };
        if !check_variable(&vname_base, inter, 0) {
            let mut m = lat("Identificador no válido (");
            m.extend_from_slice(&vname);
            m.extend_from_slice(b").");
            return Err(err_at(m, line_no, 86));
        }
        if inter.parse_errors.len() == err_count0 {
            let mut rhs = substr(cadena, pos_flecha as isize + 2, cadena.len() as isize);
            if rhs.last() == Some(&b';') {
                rhs.pop();
            }
            if rhs.first() == Some(&b'(') && rhs.last() == Some(&b')') {
                rhs = substr(&rhs, 1, rhs.len() as isize - 1);
            }
            let mut tipo_left = memoria::leer_tipo(&inter.memoria, &vname);
            tipo_left.rounded = false;
            let forced = if tv_is_ok(tipo_left) {
                Some(tipo_left.clone())
            } else {
                Some(tv_clone(VT_DESCONOCIDO))
            };
            let res = inter.evaluar_estatico(&rhs, forced, line_no)?;
            if res.is_ok() && !tv_can_be(res.tipo, tipo_left) {
                return Err(err_at(lat("No coinciden los tipos."), line_no, 125));
            } else {
                let mut t = res.tipo;
                t.rounded = false;
                memoria::definir_tipo(&inter.memoria, &vname, t, None);
            }
        }
    }

    /* ---- SI (JS 1159-1186) ---- */
    if it == It::Si {
        if cadena.is_empty() {
            return Err(err_at(
                lat("Falta la condición en la estructura Si-Entonces."),
                line_no,
                90,
            ));
        }
        // partir instrucción tras la condición (sintaxis flexible)
        {
            let mut comillas_si = false;
            let mut found_si: isize = -1;
            for tmp1 in 0..cadena.len() {
                if cadena[tmp1] == b'\'' {
                    comillas_si = !comillas_si;
                }
                if tmp1 > 0 && tmp1 < cadena.len() - 1 {
                    if !comillas_si
                        && cadena[tmp1] == b' '
                        && cadena[tmp1 - 1] != b'&'
                        && cadena[tmp1 - 1] != b'|'
                        && cadena[tmp1 + 1] != b'&'
                        && cadena[tmp1 + 1] != b'|'
                    {
                        found_si = tmp1 as isize;
                        break;
                    }
                }
            }
            if found_si != -1 {
                if lazy {
                    let resto = trim_esp(&substr(cadena, found_si, cadena.len() as isize)).to_vec();
                    let cab = trim_esp(&substr(cadena, 0, found_si)).to_vec();
                    prog.insert(x + 1, resto, line_no);
                    *cadena = cab;
                } else {
                    return Err(err_at(
                        lat("Se esperaba ENTONCES o fin de expresión."),
                        line_no,
                        91,
                    ));
                }
            }
        }
        if inter.parse_errors.len() == err_count0 {
            let res = inter.evaluar_estatico(cadena, Some(tv_clone(VT_LOGICA)), line_no)?;
            if res.is_ok() && !res.can_be_logic() {
                return Err(err_at(lat("No coinciden los tipos."), line_no, 92));
            }
        }
    }

    /* ---- HASTA QUE / MIENTRAS QUE (JS 1187-1196) ---- */
    if it == It::HastaQue || it == It::MientrasQue {
        if cadena.is_empty() || cadena == b";" {
            return Err(err_at(
                lat("Falta la condición en la estructura Repetir."),
                line_no,
                93,
            ));
        }
        if cadena.last() == Some(&b';') {
            cadena.pop();
        }
        if inter.parse_errors.len() == err_count0 {
            let res = inter.evaluar_estatico(cadena, Some(tv_clone(VT_LOGICA)), line_no)?;
            if res.is_ok() && !res.can_be_logic() {
                return Err(err_at(lat("No coinciden los tipos."), line_no, 95));
            }
        }
    }

    /* ---- SEGUN (JS 1197-1208) ---- */
    if it == It::Segun {
        if cadena == b"HACER" || cadena.is_empty() {
            return Err(err_at(
                lat("Falta la variable/expresión de control en la estructura Segun."),
                line_no,
                96,
            ));
        } else if !rcf(cadena, b" HACER") {
            if lazy {
                cadena.extend_from_slice(b" HACER");
            } else {
                return Err(err_at(lat("Falta HACER."), line_no, 97));
            }
        } else if inter.parse_errors.len() == err_count0 {
            let ctrl = substr(cadena, 0, cadena.len() as isize - 6);
            let forced = if integer_only {
                tv_clone(VT_NUMERICA)
            } else {
                tv_clone(VT_CARACTER_O_NUMERICA)
            };
            let res = inter.evaluar_estatico(&ctrl, Some(forced), line_no)?;
            if res.is_ok() && !res.can_be_real() && integer_only {
                return Err(err_at(lat("No coinciden los tipos."), line_no, 100));
            }
        }
    }

    /* ---- MIENTRAS (JS 1209-1224) ---- */
    if it == It::Mientras {
        if cadena.is_empty() || cadena == b"HACER" {
            return Err(err_at(
                lat("Falta la condición en la estructura Mientras."),
                line_no,
                101,
            ));
        }
        if right_compare(cadena, b";") {
            cadena.pop();
        }
        if !rcf(cadena, b" HACER") {
            if lazy {
                cadena.extend_from_slice(b" HACER");
            } else {
                return Err(err_at(lat("Falta HACER."), line_no, 102));
            }
        } else if inter.parse_errors.len() == err_count0 {
            let cond = substr(cadena, 0, cadena.len() as isize - 6);
            let res = inter.evaluar_estatico(&cond, Some(tv_clone(VT_LOGICA)), line_no)?;
            if res.is_ok() && !res.can_be_logic() {
                return Err(err_at(lat("No coinciden los tipos."), line_no, 104));
            }
        }
    }

    /* ---- finAlgo / REPETIR / BORRAR / ESPERARTECLA (JS 1225-1229) ---- */
    let fin_algo = matches!(
        it,
        It::FinSi
            | It::FinPara
            | It::FinMientras
            | It::FinProceso
            | It::FinSubproceso
            | It::FinSegun
    );
    if fin_algo || it == It::Repetir || it == It::BorrarPantalla || it == It::EsperarTecla {
        if fin_algo && cadena == b";" {
            *cadena = Vec::new();
        } else if !cadena.is_empty() && cadena != b";" {
            return Err(err_at(
                lat("La instrucción no debe tener parámetros."),
                line_no,
                105,
            ));
        }
    }

    /* ---- ERROR (JS 1230-1233) ---- */
    if it == It::Error && !cadena.is_empty() && cadena != b";" {
        if left_compare(cadena, b"FIN ") {
            return Err(err_at(lat("Instrucción no válida."), line_no, 99));
        } else {
            return Err(err_at(lat("Instrucción no válida."), line_no, 106));
        }
    }

    /* ---- INVOCAR (JS 1234-1277) ---- */
    if it == It::Invocar {
        let mut p = 0usize;
        let fname = next_token(cadena, &mut p);
        let func = match inter.es_funcion(&fname) {
            Some(f) => f,
            None => {
                let mut m = lat("Subproceso no definido (");
                m.extend_from_slice(&fname);
                m.extend_from_slice(b").");
                return Err(err_at(m, line_no, 0));
            }
        };
        if tv_is_ok(func.get_tipo(0)) {
            inter
                .parse_errors
                .push(PSeIntError::new(lat(""), line_no, true, 310));
        }
        let mut args = trim_esp(&substr(cadena, p as isize, cadena.len() as isize)).to_vec();
        if args.last() == Some(&b';') {
            args.pop();
        }
        if args.is_empty() {
            args = b"()".to_vec();
        }
        if args == b"()" {
            if func.cant_arg != 0 {
                let mut m = lat("Se esperaban argumentos para el subproceso (");
                m.extend_from_slice(&fname);
                m.extend_from_slice(b").");
                return Err(err_at(m, line_no, 264));
            }
        } else if func.cant_arg == 0 {
            if args != b"()" {
                let mut m = lat("El subproceso (");
                m.extend_from_slice(&fname);
                m.extend_from_slice(b") no debe recibir argumentos.");
                return Err(err_at(m, line_no, 265));
            }
        } else if args.first() != Some(&b'(') {
            return Err(err_at(
                lat("Los argumentos para invocar a un subproceso deben ir entre paréntesis."),
                line_no,
                266,
            ));
        } else {
            let close_par = buscar_coma(&args, 1, args.len() as isize - 1, b')');
            if close_par != -1 {
                let mut pos_coma: isize = 0;
                let mut last_pos: isize = 0;
                let mut cant_args = 0usize;
                let mut arg_list: Vec<Vec<u8>> = Vec::new();
                loop {
                    pos_coma = buscar_coma(&args, pos_coma + 1, close_par, b',');
                    if pos_coma == -1 {
                        pos_coma = close_par;
                    }
                    arg_list.push(substr(&args, last_pos + 1, pos_coma));
                    cant_args += 1;
                    last_pos = pos_coma;
                    if pos_coma == close_par {
                        break;
                    }
                }
                let idxs_a: Vec<usize> = (0..arg_list.len())
                    .filter(|ai| *ai < func.cant_arg)
                    .collect();
                let mut fallo_ref: Option<PSeIntError> = None;
                let mut fallo_eval: Option<RunError> = None;
                for ai in idxs_a {
                    let arg_actual = trim_esp(&arg_list[ai]);
                    if !sirve_para_referencia(inter, &arg_actual) {
                        let es_ref = func.get_pasaje(ai + 1) == Pasaje::Referencia;
                        if es_ref {
                            let mut m = lat("No puede utilizar una expresión en un pasaje por referencia (");
                            m.extend_from_slice(&arg_actual);
                            m.extend_from_slice(b")");
                            fallo_ref = Some(PSeIntError::new(m, line_no, true, 268));
                            break;
                        } else if inter.parse_errors.len() == err_count0 {
                            match inter.evaluar_estatico(
                                &arg_actual,
                                Some(tv_clone(func.get_tipo(ai + 1))),
                                line_no,
                            ) {
                                Ok(_) => {}
                                Err(e) => {
                                    fallo_eval = Some(e);
                                    break;
                                }
                            }
                        }
                    }
                }
                if let Some(e) = fallo_ref {
                    return Err(e.into());
                }
                if let Some(e) = fallo_eval {
                    return Err(e);
                }
                if cant_args != func.cant_arg {
                    let mut m = lat("Cantidad de argumentos incorrecta para el subproceso (");
                    m.extend_from_slice(&fname);
                    m.extend_from_slice(b")");
                    return Err(err_at(m, line_no, 268));
                } else if (close_par as usize) != args.len() - 1 {
                    return Err(err_at(
                        lat("Se esperaba fin de instrucción."),
                        line_no,
                        269,
                    ));
                }
            }
        }
    }

    Ok(())
}

/// Entrada principal del parser (SynCheck del PSeInt original).
/// Devuelve el `Programa` normalizado y registra errores de sintaxis en
/// `inter.parse_errors`. Propaga los errores no-syntax (p. ej. check_dims)
/// hasta el llamador de `load`.
pub fn parse(inter: &mut Interpreter, source: &[u8]) -> Result<Programa, RunError> {
    let mut programa = Programa::new();
    let mut start = 0usize;
    let bytes = source;
    let mut i = 0usize;
    while i <= bytes.len() {
        if i == bytes.len() || bytes[i] == b'\n' {
            let mut line = substr(bytes, start as isize, i as isize);
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            programa.lines.push(Linea {
                r#type: It::Null,
                text: line,
                user_line: (programa.lines.len() + 1) as i32,
                inst: 0,
            });
            start = i + 1;
        }
        i += 1;
    }
    // línea en blanco final (como el original JS 471)
    programa.lines.push(Linea {
        r#type: It::Null,
        text: Vec::new(),
        user_line: (programa.lines.len() + 1) as i32,
        inst: 0,
    });

    inter.subprocesos.clear();
    inter.main_process_name = None;
    inter.parse_errors.clear();

    /* ---- prescan de cabeceras (JS 474-496) ---- */
    let mut have_proceso = false;
    for x in 0..programa.lines.len() {
        let cadena = syn_check_aux1(&programa.lines[x].text);
        if cadena.is_empty() {
            continue;
        }
        let user_line = programa.lines[x].user_line;
        let fw = fix_acentos(first_word(&cadena));
        let es_proceso = fw == b"PROCESO" || fw == b"ALGORITMO";
        if es_proceso
            || fw == b"SUBPROCESO"
            || fw == b"SUBALGORITMO"
            || fw == b"FUNCION"
            || fw == b"FUNCI\xd3N"
        {
            let mut resto = substr(&cadena, fw.len() as isize, cadena.len() as isize);
            if !resto.is_empty() && resto[0] == b' ' {
                resto = substr(&resto, 1, resto.len() as isize);
            }
            let f = parsear_cabecera_de_sub_proceso(&resto, es_proceso);
            let fid = f.id.clone();
            if inter.subprocesos.contains_key(&fid) {
                inter
                    .parse_errors
                    .push(PSeIntError::new(lat(""), user_line, true, 243));
            }
            inter.subprocesos.insert(fid.clone(), f);
            if es_proceso {
                if have_proceso {
                    inter
                        .parse_errors
                        .push(PSeIntError::new(lat(""), user_line, true, 272));
                }
                inter.main_process_name = Some(fid);
                have_proceso = true;
            }
        }
    }

    /* ---- bucle principal ---- */
    let mut bucles: Vec<Bucle> = Vec::new();
    let mut in_process = false;
    let mut current_func: Option<Vec<u8>> = None;
    let mut x = 0usize;
    while x < programa.lines.len() {
        let line_no = programa.lines[x].user_line;
        match line_pass(
            inter,
            &mut programa,
            &mut bucles,
            &mut in_process,
            &mut current_func,
            x,
            line_no,
        ) {
            // JS: al final de cada iteración del bucle principal hay un `x++` (engine-parser.js 1312).
            // `nx` es el índice tras los inserts internos de line_pass.
            Ok(Step::Next(nx)) => x = nx + 1,
            Ok(Step::Stay) => {} // línea borrada: x no avanza
            Err(RunError::PSeint(e)) if e.is_syntax => {
                if std::env::var("PSL_TRACE").is_ok() {
                    eprintln!("[catch-ext] x={} ln={} code={} msg={:?}", x, line_no, e.code, String::from_utf8_lossy(&e.msg));
                }
                inter.parse_errors.push(PSeIntError::new(
                    e.msg,
                    if e.linea == -1 { line_no } else { e.linea },
                    true,
                    e.code,
                ));
                x += 1;
            }
            Err(e) => return Err(e),
        }
    }

    /* ---- errUnclosed para bucles restantes (JS 1322-1325) ---- */
    while !bucles.is_empty() {
        let b = bucles.pop().unwrap();
        if let Err(e) = err_unclosed(&b) {
            inter.parse_errors.push(e);
        }
    }

    /* ---- error 273 si no hay proceso/algoritmo principal (JS 1326-1329) ---- */
    if !have_proceso {
        let first_line = if !programa.lines.is_empty() {
            programa.lines[0].user_line
        } else {
            1
        };
        inter
            .parse_errors
            .push(PSeIntError::new(lat(""), first_line, true, 273));
    }

    /* ---- pop de la línea en blanco final (JS 1330: borra la última línea real) ---- */
    programa.lines.pop();

    Ok(programa)
}





/// Depuración: muestra aux1/aux2/aux3, first_word y detección de una línea.
pub fn debug_line(line: &[u8]) -> String {
    let a1 = syn_check_aux1(line);
    let a1t = trim_esp(&a1).to_vec();
    let mut a2 = syn_check_aux2(&a1t, &mut |_m, _c| {});
    a2 = trim_esp(&a2).to_vec();
    let fw = first_word(&a2).to_vec();
    let fwf = fix_acentos(&fw);
    let rest = substr(&a2, fw.len() as isize, a2.len() as isize);
    let mut errs3: Vec<String> = Vec::new();
    let _ = syn_check_aux3(
        &a2,
        false,
        false,
        &mut |_s| {},
        &mut |m, code| errs3.push(format!("{}|{}", String::from_utf8_lossy(m), code)),
    );
    format!(
        "aux1={:?}\n aux2={:?}\n fw={:?} fwf={:?} rest={:?}\n aux3_errs={:?}",
        String::from_utf8_lossy(&a1),
        String::from_utf8_lossy(&a2),
        String::from_utf8_lossy(&fw),
        String::from_utf8_lossy(&fwf),
        String::from_utf8_lossy(&rest),
        errs3
    )
}
