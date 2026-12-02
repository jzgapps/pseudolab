//! PseudoLab en WebAssembly — capa de exposición del motor `pseudolab-core`.
//!
//! El motor es síncrono y se detiene con `RunError::Suspend` cuando necesita
//! datos del usuario. Este módulo replica el contrato de replays documentado
//! en `pseudolab_core::io`:
//!
//!   * `parse(src)`   → errores de sintaxis (equivalente a `load()` del JS).
//!   * `run(src, utf8, flags, tokens)` → re-ejecuta el programa desde el
//!     inicio con las entradas precargadas (`tokens`) y devuelve JSON con los
//!     eventos de salida, el snapshot de variables, la pila y el estado:
//!     `done | need_input | need_key | sleep | error | parse_error`.
//!
//! El PRNG del core es determinista (semilla fija), por lo que cada replay
//! reproduce exactamente la misma salida hasta el punto de suspensión.
//!
//! Codificación: los bytes del motor tienen semántica latin1 (1 byte = 1
//! unidad de código JS). El adaptador JS (`engine-wasm.js`) codifica el
//! fuente en latin1; si el programa contiene unidades > 255, se codifica en
//! UTF-8 y se pasa `utf8 = true`, bandera que también gobierna la
//! decodificación de la salida.

use pseudolab_core::interp::{Interpreter, Lang};
use pseudolab_core::io::{Io, RunError, Suspended};
use pseudolab_core::memoria::{MemRc, VarSnapshot};
use pseudolab_core::types::PSeIntError;
use serde_json::{json, Value};
use std::collections::VecDeque;
use wasm_bindgen::prelude::*;

/* ---------------- utilidades de codificación ---------------- */

/// Bytes → String JS: latin1 (byte = code unit) o UTF-8 (modo `utf8`).
fn s(b: &[u8], utf8: bool) -> String {
    if utf8 {
        String::from_utf8_lossy(b).into_owned()
    } else {
        b.iter().map(|&c| c as char).collect()
    }
}

/// Perfil de lenguaje desde flags JSON `{"integer_only_switch": true, ...}`
/// (mismo mapa que `Lang::aplicar_flag`, compartido con el CLI).
fn lang_de_json(flags: &str) -> Lang {
    let mut lang = Lang::default();
    if let Ok(Value::Object(o)) = serde_json::from_str::<Value>(flags) {
        for (k, v) in o {
            if let Some(b) = v.as_bool() {
                lang.aplicar_flag(&k, b);
            }
        }
    }
    lang
}

/// String JS → bytes (inverso de `s`).
fn bytes_of(text: &str, utf8: bool) -> Vec<u8> {
    let mut out = Vec::new();
    for c in text.chars() {
        let u = c as u32;
        if u <= 0xFF {
            out.push(u as u8);
        } else {
            // unidad no representable en latin1: se preserva en UTF-8 (el
            // motor la tratará como bytes sueltos, como el .psc equivalente).
            let mut tmp = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut tmp).as_bytes());
        }
    }
    out
}

/* ---------------- tokens de replay ---------------- */

#[derive(Debug, Clone)]
enum Tok {
    Input(Vec<u8>),
    Key,
    Sleep,
}

fn parse_tokens(json_str: &str, utf8: bool) -> VecDeque<Tok> {
    let v: Value = serde_json::from_str(json_str).unwrap_or(Value::Array(Vec::new()));
    let mut out = VecDeque::new();
    if let Some(arr) = v.as_array() {
        for it in arr {
            if let Some(t) = it.as_str() {
                out.push_back(Tok::Input(bytes_of(t, utf8)));
            } else if let Some(o) = it.as_object() {
                match o.get("k").and_then(|k| k.as_str()) {
                    Some("key") => out.push_back(Tok::Key),
                    Some("sleep") => out.push_back(Tok::Sleep),
                    _ => {}
                }
            }
        }
    }
    out
}

/* ---------------- eventos de salida ---------------- */

#[derive(Debug, Clone)]
enum Ev {
    Out { text: Vec<u8>, cls: String },
    Clear,
}

/// E/S de entorno web: consume tokens precargados y solo suspende cuando
/// se agotan (entonces el adaptador JS pide el dato al usuario y re-ejecuta).
struct WebIo {
    events: Vec<Ev>,
    toks: VecDeque<Tok>,
}

impl WebIo {
    fn new(toks: VecDeque<Tok>) -> Self {
        Self { events: Vec::new(), toks }
    }
}

impl Io for WebIo {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn output(&mut self, text: &[u8], cls: &str) {
        self.events.push(Ev::Out { text: text.to_vec(), cls: cls.to_string() });
    }
    fn input(&mut self) -> Result<Vec<u8>, Suspended> {
        // Sin eco: en la web el valor escrito lo imprime el propio UI
        // (igual que app.js con el motor JS).
        match self.toks.front() {
            Some(Tok::Input(v)) => {
                let v = v.clone();
                self.toks.pop_front();
                Ok(v)
            }
            _ => Err(Suspended::NeedInput),
        }
    }
    fn clear(&mut self) {
        self.events.push(Ev::Clear);
    }
    fn esperar_tecla(&mut self) -> Result<(), Suspended> {
        if matches!(self.toks.front(), Some(Tok::Key)) {
            self.toks.pop_front();
            Ok(())
        } else {
            Err(Suspended::NeedKey)
        }
    }
    fn sleep(&mut self, ms: i64) -> Result<(), Suspended> {
        if matches!(self.toks.front(), Some(Tok::Sleep)) {
            self.toks.pop_front();
            Ok(())
        } else {
            Err(Suspended::Sleep(ms))
        }
    }
    fn interactive(&self) -> bool {
        true
    }
}

/* ---------------- serialización ---------------- */

fn tipo_json(t: &pseudolab_core::types::Tipo) -> Value {
    json!({
        "cb_log": t.cb_log,
        "cb_num": t.cb_num,
        "cb_car": t.cb_car,
        "rounded": t.rounded,
    })
}

fn var_json(v: &VarSnapshot, utf8: bool) -> Value {
    json!({
        "name": s(&v.name, utf8),
        "value": v.value.as_ref().map(|b| s(b, utf8)),
        "array": v.array,
        "type": tipo_json(&v.tipo),
        "elements": v.elements.iter().map(|e| var_json(e, utf8)).collect::<Vec<_>>(),
    })
}

fn snapshot_json(mem: &MemRc, utf8: bool) -> Value {
    let snap = mem.borrow().snapshot();
    Value::Array(snap.iter().map(|v| var_json(v, utf8)).collect())
}

fn err_json(e: &PSeIntError, utf8: bool) -> Value {
    json!({
        "linea": e.linea,
        "code": e.code,
        "msg": s(&e.msg, utf8),
        "is_syntax": e.is_syntax,
        "call_stack": e.call_stack.iter().map(|(n, _)| s(n, utf8)).collect::<Vec<_>>(),
    })
}

fn events_json(io: &WebIo, utf8: bool) -> Value {
    Value::Array(
        io.events
            .iter()
            .map(|ev| match ev {
                Ev::Out { text, cls } => json!([ "out", s(text, utf8), cls ]),
                Ev::Clear => json!([ "clear" ]),
            })
            .collect(),
    )
}

/// Estado común de la respuesta de `run`.
fn base(inter: &Interpreter, io: &WebIo, utf8: bool) -> serde_json::Map<String, Value> {
    let mut m = serde_json::Map::new();
    m.insert("events".into(), events_json(io, utf8));
    m.insert("vars".into(), snapshot_json(&inter.memoria, utf8));
    m.insert(
        "stack".into(),
        Value::Array(inter.call_stack.iter().map(|(n, _)| Value::String(s(n, utf8))).collect()),
    );
    m.insert(
        "main".into(),
        inter.main_process_name.as_ref().map(|n| Value::String(s(n, utf8))).unwrap_or(Value::Null),
    );
    m.insert("line".into(), json!(inter.current_user_line));
    m
}

fn response(m: serde_json::Map<String, Value>) -> String {
    Value::Object(m).to_string()
}

/* ---------------- API wasm ---------------- */

/// Parsea el programa y devuelve `{errors: [{linea, code, msg, is_syntax}],
/// fatal: null | {linea, code, msg, is_syntax, call_stack}}`.
/// `fatal` es el error 273 (sin proceso principal), igual que el `load()` JS.
#[wasm_bindgen]
pub fn parse(src: &[u8], utf8: bool, flags: &str) -> String {
    let io = WebIo::new(VecDeque::new());
    let mut inter = Interpreter::new(Box::new(io), Some(lang_de_json(flags)));
    let mut fatal = Value::Null;
    let mut errors = Vec::new();
    match inter.load(src) {
        Ok(()) => {
            for e in &inter.parse_errors {
                errors.push(err_json(e, utf8));
            }
        }
        Err(RunError::PSeint(e)) => {
            fatal = err_json(&e, utf8);
        }
        Err(RunError::Suspend(_)) => {
            fatal = json!({"linea": -1, "code": 0, "msg": "suspension inesperada en parse",
                           "is_syntax": true, "call_stack": []});
        }
    }
    response(serde_json::Map::from_iter([
        ("errors".into(), Value::Array(errors)),
        ("fatal".into(), fatal),
    ]))
}

/// Ejecuta el programa completo con `tokens` precargados.
///
/// Estados: `done`, `need_input`, `need_key`, `sleep` (+`ms`), `error`
/// (+`error`), `parse_error` (+`errors`).
#[wasm_bindgen]
pub fn run(src: &[u8], utf8: bool, flags: &str, tokens: &str) -> String {
    let toks = parse_tokens(tokens, utf8);
    let io = WebIo::new(toks);
    let mut inter = Interpreter::new(Box::new(io), Some(lang_de_json(flags)));

    let load_res = inter.load(src);
    if let Err(RunError::PSeint(e)) = load_res {
        let mut m = base(&inter, inter_io(&inter), utf8);
        m.insert("status".into(), json!("error"));
        m.insert("error".into(), err_json(&e, utf8));
        return response(m);
    }
    if !inter.parse_errors.is_empty() {
        let mut m = base(&inter, inter_io(&inter), utf8);
        m.insert("status".into(), json!("parse_error"));
        m.insert(
            "errors".into(),
            Value::Array(inter.parse_errors.iter().map(|e| err_json(e, utf8)).collect()),
        );
        return response(m);
    }

    let res = inter.run();
    let io = inter_io(&inter);
    let mut m = base(&inter, io, utf8);
    match res {
        Ok(()) => {
            m.insert("status".into(), json!("done"));
        }
        Err(RunError::PSeint(e)) => {
            m.insert("status".into(), json!("error"));
            m.insert("error".into(), err_json(&e, utf8));
        }
        Err(RunError::Suspend(s)) => match s {
            Suspended::NeedInput => {
                m.insert("status".into(), json!("need_input"));
            }
            Suspended::NeedKey => {
                m.insert("status".into(), json!("need_key"));
            }
            Suspended::Sleep(ms) => {
                m.insert("status".into(), json!("sleep"));
                m.insert("ms".into(), json!(ms));
            }
        },
    }
    response(m)
}

/// Acceso al WebIo embebido en el interpreter (downcast, como `output_text`).
fn inter_io(inter: &Interpreter) -> &WebIo {
    inter.io.as_any().downcast_ref::<WebIo>().expect("io es WebIo")
}
