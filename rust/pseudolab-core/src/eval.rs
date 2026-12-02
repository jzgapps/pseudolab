//! Evaluador de expresiones — port de engine-eval.js (new_evaluar.cpp).
//!
//! Precedencia: , < O/| < Y/& < NO/~ < = < <,>,<=,>=,<> < +,- < *,/,%,MOD < ^
//! Comparaciones numéricas difusas con epsilon = 1e-11 (como PSeInt).

use crate::builtins::{Funcion, Pasaje};
use crate::interp::{call_builtin, Interpreter};
use crate::io::RunError;
use crate::memoria::{self};
use crate::types::*;
use crate::util::*;

pub const EPS: f64 = 1e-11;

/* tabla de operadores del original */
struct Op {
    oper: u8,
    level: i32,
    right: bool,
}
const OPERADORES: [Op; 15] = [
    Op { oper: b',', level: 0, right: true },
    Op { oper: b'|', level: 1, right: true },
    Op { oper: b'&', level: 2, right: true },
    Op { oper: b'~', level: 2, right: false },
    Op { oper: b'!', level: 2, right: true },
    Op { oper: b'=', level: 3, right: true },
    Op { oper: b'<', level: 4, right: true },
    Op { oper: b'>', level: 4, right: true },
    Op { oper: b'+', level: 8, right: true },
    Op { oper: b'-', level: 8, right: true },
    Op { oper: b'*', level: 10, right: true },
    Op { oper: b'/', level: 10, right: true },
    Op { oper: b'%', level: 10, right: true },
    Op { oper: b'^', level: 12, right: true },
    Op { oper: b' ', level: 14, right: true },
];
const MAX_IND: usize = OPERADORES.len() - 1;

fn get(s: &[u8], i: isize) -> Option<u8> {
    if i >= 0 && (i as usize) < s.len() {
        Some(s[i as usize])
    } else {
        None
    }
}

/* BuscarOperador: encuentra el operador principal (menor precedencia, asoc. der.)
   Devuelve (posicion, p1, p2) con p1/p2 recortados de paréntesis externos. */
pub fn buscar_operador(expr: &[u8], mut p1: isize, mut p2: isize) -> (isize, isize, isize) {
    let mut parentesis_externos = true;
    let mut indice_operador = MAX_IND as i32;
    let mut posicion_operador = -1isize;
    while parentesis_externos {
        let c0 = get(expr, p1);
        let mut i = p1;
        parentesis_externos = i <= p2 && c0 == Some(b'(');
        let mut comillas = false;
        let mut parentesis = 0i32;
        while i <= p2 {
            let c = get(expr, i);
            if c == Some(b'"') || c == Some(b'\'') {
                comillas = !comillas;
            } else if !comillas {
                match c {
                    Some(b'(') | Some(b'[') => parentesis += 1,
                    Some(b')') | Some(b']') => parentesis -= 1,
                    _ => {
                        if parentesis == 0 {
                            parentesis_externos = false;
                            if let Some(c) = c {
                                if !(c >= b'A' && c <= b'Z') && !(c >= b'0' && c <= b'9') {
                                    let mut j = 0usize;
                                    while j < MAX_IND && c != OPERADORES[j].oper {
                                        j += 1;
                                    }
                                    if j != MAX_IND
                                        && (OPERADORES[j].level < OPERADORES[indice_operador as usize].level
                                            || (OPERADORES[j].right
                                                && OPERADORES[j].level
                                                    == OPERADORES[indice_operador as usize].level))
                                    {
                                        posicion_operador = i;
                                        indice_operador = j as i32;
                                        let nc = get(expr, i + 1);
                                        if (c == b'<' || c == b'>' || c == b'=')
                                            && (nc == Some(b'=') || nc == Some(b'>'))
                                        {
                                            i += 1;
                                        } else if (c == b'&' || c == b'|')
                                            && (nc == Some(b'|') || nc == Some(b'&'))
                                        {
                                            i += 1;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            i += 1;
        }
        if parentesis_externos {
            p1 += 1;
            p2 -= 1;
        }
    }
    (posicion_operador, p1, p2)
}

/* DeterminarTipo (tipo estático de una expresión, sin evaluar) */
pub fn determinar_tipo(inter: &Interpreter, expr: &[u8], p1in: isize, p2in: isize) -> Tipo {
    let (mut p1, mut p2) = (p1in, p2in);
    if p2 < p1 {
        return tv_clone(VT_DESCONOCIDO);
    }
    let (pos_op, np1, np2) = buscar_operador(expr, p1, p2);
    p1 = np1;
    p2 = np2;
    if pos_op == -1 {
        let c = get(expr, p1);
        if c == Some(b'\'') || c == Some(b'"') {
            return tv_clone(VT_CARACTER);
        }
        if let Some(c) = c {
            if c.is_ascii_digit() || c == b'.' || c == b'+' || c == b'-' {
                return tv_clone(VT_NUMERICA);
            }
        }
        let sub = substr(expr, p1, p2 + 1);
        if sub == b"VERDADERO" || sub == b"FALSO" {
            return tv_clone(VT_LOGICA);
        }
        let pp = idx_of(expr, b"(", if p1 < 0 { 0 } else { p1 as usize });
        if pp != -1 && pp <= p2 {
            if let Some(func) = inter.es_funcion(&substr(expr, p1, pp)) {
                return tv_clone(func.get_tipo(0));
            }
        }
        memoria::leer_tipo(&inter.memoria, &sub)
    } else {
        let op = get(expr, pos_op).unwrap_or(0);
        let p1b = pos_op - 1;
        let p2a = pos_op + 1;
        match op {
            b'|' | b'&' | b'~' | b'=' | b'<' | b'>' | b'!' => tv_clone(VT_LOGICA),
            b'+' => {
                let mut t1 = determinar_tipo(inter, expr, p1, p1b);
                let mut t2 = determinar_tipo(inter, expr, p2a, p2);
                tv_intersect(&mut t1, VT_CARACTER_O_NUMERICA);
                tv_intersect(&mut t2, VT_CARACTER_O_NUMERICA);
                if !tv_intersect(&mut t1, t2) || !tv_intersect(&mut t2, t1) {
                    return tv_clone(VT_ERROR);
                }
                t1
            }
            b'-' | b'*' | b'/' | b'^' | b'%' => tv_clone(VT_NUMERICA),
            _ => tv_clone(VT_DESCONOCIDO),
        }
    }
}

/* AplicarTipo: aplica un tipo forzado a las variables de la expresión */
pub fn aplicar_tipo(inter: &Interpreter, expr: &[u8], p1in: isize, p2in: isize, tipo: Tipo) -> bool {
    let (mut p1, mut p2) = (p1in, p2in);
    if p2 < p1 {
        return true;
    }
    let (pos_op, np1, np2) = buscar_operador(expr, p1, p2);
    p1 = np1;
    p2 = np2;
    if pos_op == -1 {
        let sub = substr(expr, p1, p2 + 1);
        let c = sub.first().copied();
        if sub == b"VERDADERO" || sub == b"FALSO" {
            return tipo.cb_log;
        }
        if let Some(c) = c {
            if c == b'.' || c.is_ascii_digit() {
                return tipo.cb_num;
            }
            if c == b'\'' {
                return tipo.cb_car;
            }
        }
        let p = idx_of(&sub, b"(", 0);
        if p != -1 {
            let fname = substr(&sub, 0, p);
            if let Some(f) = inter.es_funcion_incl(&fname, true) {
                let mut tvv = tv_clone(f.get_tipo(0));
                return tv_intersect(&mut tvv, tipo);
            }
        }
        memoria::definir_tipo(&inter.memoria, &sub, tipo, None)
    } else {
        let op = get(expr, pos_op).unwrap_or(0);
        if op == b'=' || op == b'<' || op == b'>' || op == b'~' || op == b'!' {
            return tipo.cb_log;
        }
        let p1b = pos_op - 1;
        let p2a = pos_op + 1;
        let a1 = p1;
        let b2 = p2;
        let t1 = determinar_tipo(inter, expr, a1, p1b);
        if !tv_eq(t1, tipo) && !aplicar_tipo(inter, expr, a1, p1b, tipo) {
            return false;
        }
        let t2 = determinar_tipo(inter, expr, p2a, b2);
        if !tv_eq(t2, tipo) && !aplicar_tipo(inter, expr, p2a, b2, tipo) {
            return false;
        }
        true
    }
}

/* EvaluarFuncion: llamada a función predefinida o subproceso */
pub fn evaluar_funcion(
    inter: &mut Interpreter,
    func: &Funcion,
    argumentos: &[u8],
    forced_tipo: Option<Tipo>,
    for_expresion: bool,
) -> Result<DataValue, RunError> {
    if for_expresion && !tv_is_ok(func.get_tipo(0)) {
        let mut m = lat("El subproceso (");
        m.extend_from_slice(&func.id);
        m.extend_from_slice(b") no devuelve ning\xFAn valor.");
        return Err(inter.runtime_error(m, 278));
    }
    // contar argumentos
    let mut b = 0isize;
    let mut ca = if get(argumentos, 1) == Some(b')') { 0usize } else { 1usize };
    let l = argumentos.len() as isize - 1;
    if ca == 1 {
        loop {
            b = buscar_coma(argumentos, b + 1, l, b',');
            if b > 0 {
                ca += 1;
            } else {
                break;
            }
        }
    }
    if func.cant_arg != ca {
        let mut m = lat("Cantidad de argumentos incorrecta para el subproceso (");
        m.extend_from_slice(&func.id);
        m.push(b')');
        return Err(inter.runtime_error(m, 279));
    }
    let mut arg_vals: Vec<DataValue> = Vec::new();
    let mut arg_pasajes: Vec<Pasaje> = Vec::new();
    b = 0;
    for i in 0..ca {
        let mut b2 = buscar_coma(argumentos, b + 1, l, b',');
        if b2 == -1 {
            b2 = l;
        }
        let p1 = b + 1;
        let p2 = b2 - 1;
        b = b2;
        if !aplicar_tipo(inter, argumentos, p1, p2, func.get_tipo(i + 1)) {
            let mut m = lat("Tipo de dato incorrecto en el argumento ");
            m.extend_from_slice((i + 1).to_string().as_bytes());
            m.extend_from_slice(b" (");
            m.extend_from_slice(&substr(argumentos, p1, p2 + 1));
            m.push(b')');
            return Err(inter.runtime_error(m, 280));
        }
        let arg_actual = substr(argumentos, p1, p2 + 1);
        if es_arreglo(inter, &arg_actual) {
            // arreglos siempre por referencia
            if func.get_pasaje(i + 1) == Pasaje::Valor && func.builtin.is_none() {
                let mut m = lat("Los arreglos solo pueden pasarse a subprocesos/funciones por referencia (");
                m.extend_from_slice(&arg_actual);
                m.push(b')');
                return Err(inter.runtime_error(m, 281));
            }
            arg_pasajes.push(Pasaje::Referencia);
            arg_vals.push(DataValue::str(arg_actual));
        } else if func.get_pasaje(i + 1) == Pasaje::Referencia {
            if !sirve_para_referencia(inter, &arg_actual) {
                let mut m = lat("No puede utilizar una expresión en un pasaje por referencia (");
                m.extend_from_slice(&arg_actual);
                m.push(b')');
                return Err(inter.runtime_error(m, 268));
            }
            arg_pasajes.push(Pasaje::Referencia);
            let mut ref_name = arg_actual;
            if ref_name.iter().any(|&c| c == b'(') {
                match check_dims(inter, &ref_name, &CheckDimsOpts::default())? {
                    None => return Ok(DataValue::error()),
                    Some(cd) => ref_name = cd,
                }
            }
            arg_vals.push(DataValue::str(ref_name));
        } else {
            arg_pasajes.push(Pasaje::Valor);
            arg_vals.push(evaluar(inter, argumentos, p1, p2, Some(func.get_tipo(i + 1)))?);
        }
    }
    if func.builtin.is_none() && !inter.running {
        // análisis estático (SynCheck): no ejecutar el cuerpo, solo tipar
        return Ok(DataValue::empty(tv_clone(func.get_tipo(0))));
    }
    let mut ret = DataValue::empty(tv_clone(VT_DESCONOCIDO));
    if let Some(b) = func.builtin {
        // predefinida
        for i in 0..func.cant_arg {
            if arg_vals[i].can_be_string() && es_arreglo(inter, &arg_vals[i].as_string()) {
                let mut m = lat("La función espera un único valor, pero recibe un arreglo (");
                m.extend_from_slice(&arg_vals[i].as_string());
                m.push(b')');
                return Err(inter.runtime_error(m, 282));
            }
        }
        ret = call_builtin(inter, b, &arg_vals)?;
    } else {
        // subproceso del usuario
        let caller_memoria = inter.memoria.clone();
        inter.memoria = memoria::memoria_subproceso(
            inter.lang.base_zero_arrays,
            func.nombres.clone(),
        );
        for i in 0..func.cant_arg {
            if arg_pasajes[i] == Pasaje::Valor {
                memoria::escribir_valor(&inter.memoria, &func.nombres[i + 1], &arg_vals[i]);
                memoria::definir_tipo(&inter.memoria, &func.nombres[i + 1], arg_vals[i].tipo, None);
                if inter.lang.force_define_vars && inter.running {
                    memoria::definir_tipo(
                        &inter.memoria,
                        &func.nombres[i + 1],
                        arg_vals[i].tipo,
                        Some(arg_vals[i].tipo.rounded),
                    );
                }
            } else {
                memoria::agregar_alias(
                    &inter.memoria,
                    &func.nombres[i + 1],
                    &arg_vals[i].as_string(),
                    caller_memoria.clone(),
                );
            }
        }
        inter.call_stack.push((func.id.clone(), inter.current_user_line));
        let res = inter.ejecutar_rango(
            (func.line_start + 1) as usize,
            (func.line_end - 1) as usize,
        );
        if let Err(e) = res {
            inter.call_stack.pop();
            inter.memoria = caller_memoria;
            return Err(e);
        }
        inter.call_stack.pop();
        if !func.nombres[0].is_empty() {
            ret = memoria::leer_valor(&inter.memoria, &func.nombres[0]);
            ret.tipo = memoria::leer_tipo(&inter.memoria, &func.nombres[0]);
        }
        inter.memoria = caller_memoria;
    }
    if let Some(ft) = forced_tipo {
        /* tolerante como el original */
        let _ = tv_intersect(&mut ret.tipo, ft);
    }
    Ok(ret)
}

fn es_arreglo(inter: &Interpreter, nombre: &[u8]) -> bool {
    !nombre.iter().any(|&c| c == b'(')
        && memoria::existe(&inter.memoria, nombre)
        && memoria::leer_dims(&inter.memoria, nombre).is_some()
}

/* sirveParaReferencia: nombre o nombre(indices) */
pub fn sirve_para_referencia(inter: &Interpreter, s: &[u8]) -> bool {
    let mut p = 0usize;
    let l = s.len();
    let mut parentesis = 0i32;
    let mut in_name = true;
    while p < l {
        let c = s[p];
        if c == b'(' {
            if in_name {
                if !check_var_local(inter, &s[..p]) {
                    return false;
                }
                in_name = false;
            }
            parentesis += 1;
        } else if c == b')' {
            parentesis -= 1;
        } else if parentesis == 0 && !in_name {
            return false;
        }
        p += 1;
    }
    if in_name && !check_var_local(inter, s) {
        return false;
    }
    true
}

fn check_var_local(inter: &Interpreter, str_: &[u8]) -> bool {
    if str_.is_empty() || !es_letra(str_[0], false) {
        return false;
    }
    for &c in str_ {
        if !es_letra(c, false) && !(c >= b'0' && c <= b'9') && c != b'_' {
            return false;
        }
    }
    if inter.es_funcion(str_).is_some() {
        return false;
    }
    if palabra_reservada(str_) {
        return false;
    }
    true
}

/* Opciones de checkDims (countCode/staticCountCode/staticNumeric/...). */
#[derive(Debug, Clone, Copy)]
pub struct CheckDimsOpts {
    pub count_code: i32,
    pub static_count_code: i32,
    pub static_numeric: bool,
    pub static_numeric_code: i32,
}

impl Default for CheckDimsOpts {
    fn default() -> Self {
        CheckDimsOpts { count_code: 300, static_count_code: 299, static_numeric: false, static_numeric_code: 154 }
    }
}

/* checkDims: valida subíndices. En análisis estático solo cuenta dimensiones
   y evalúa sin chequear rangos (como el original); en ejecución valida todo.
   Ok(Some(canon)) = canónico; Ok(None) = false (fallo ya lanzado o tolerado);
   Err = error lanzado. */
pub fn check_dims(
    inter: &mut Interpreter,
    str_: &[u8],
    opts: &CheckDimsOpts,
) -> Result<Option<Vec<u8>>, RunError> {
    let pp = idx_of(str_, b"(", 0);
    if pp == -1 {
        // no debería ocurrir: los llamadores verifican
        return Ok(None);
    }
    let p2 = str_.len() as isize - 1;
    let nombre = substr(str_, 0, pp);
    let adims = memoria::leer_dims(&inter.memoria, str_);
    let adims = match adims {
        Some(d) => d,
        None => {
            if !inter.running && memoria::es_argumento(&inter.memoria, &nombre) {
                return Ok(Some(str_.to_vec())); // argumento: se verifica al invocar
            }
            let mut m = lat("El identificador ");
            m.extend_from_slice(&nombre);
            m.extend_from_slice(b" no corresponde a un arreglo o subproceso");
            return Err(inter.runtime_error(m, 202));
        }
    };
    // contar dimensiones
    let mut b = pp;
    let mut ca = 1usize;
    loop {
        b = buscar_coma(str_, b + 1, p2, b',');
        if b > 0 {
            ca += 1;
        } else {
            break;
        }
    }
    if adims[0] as usize != ca {
        let mut m = lat("Cantidad de índices incorrecta para el arreglo (");
        m.extend_from_slice(&nombre);
        m.push(b')');
        let code = if inter.running { opts.count_code } else { opts.static_count_code };
        return Err(inter.runtime_error(m, code));
    }
    if !inter.running {
        // análisis estático: evaluar índices sin chequear rangos ni enteridad
        let mut sb = pp;
        for _ in 0..ca {
            let np2 = buscar_coma(str_, sb + 1, str_.len() as isize, b',');
            let end_idx = if np2 == -1 { p2 } else { np2 - 1 };
            let forced = if opts.static_numeric { Some(VT_NUMERICA) } else { None };
            let t = evaluar(inter, str_, sb + 1, end_idx, forced)?.tipo;
            if !tv_is_ok(t) {
                return Ok(None);
            }
            if opts.static_numeric && !t.cb_num {
                return Err(inter.runtime_error(lat("No coinciden los tipos."), opts.static_numeric_code));
            }
            sb = if np2 == -1 { p2 + 1 } else { np2 };
        }
        return Ok(Some(str_.to_vec())); // sin canonicalizar
    }
    let mut nombre_final = nombre.clone();
    nombre_final.push(b'(');
    let mut str2 = substr(str_, 0, str_.len() as isize - 1);
    str2.push(b',');
    let mut ppi = pp;
    for i in 0..ca {
        let np = buscar_coma(&str2, ppi + 1, str2.len() as isize - 1, b',') - 1;
        let ret = evaluar(inter, &str2, ppi + 1, np, Some(VT_NUMERICA))?;
        if !ret.is_ok() {
            return Ok(None);
        }
        let real = ret.as_real();
        let idx = ret.as_int_f64();
        if real.trunc() != idx || real != idx {
            let mut m = lat("Subíndice no entero (");
            m.extend_from_slice(&ret.for_user());
            m.push(b')');
            return Err(inter.runtime_error(m, 301));
        }
        let idx_i = idx as i32;
        if inter.lang.base_zero_arrays {
            if idx_i < 0 || idx_i > adims[i + 1] - 1 {
                let mut m = lat("Subíndice (");
                m.extend_from_slice(&ret.for_user());
                m.extend_from_slice(b") fuera de rango (0...");
                m.extend_from_slice((adims[i + 1] - 1).to_string().as_bytes());
                m.push(b')');
                return Err(inter.runtime_error(m, 302));
            }
        } else if idx_i < 1 || idx_i > adims[i + 1] {
            let mut m = lat("Subíndice (");
            m.extend_from_slice(&ret.for_user());
            m.extend_from_slice(b") fuera de rango (1...");
            m.extend_from_slice(adims[i + 1].to_string().as_bytes());
            m.push(b')');
            return Err(inter.runtime_error(m, 303));
        }
        nombre_final.extend_from_slice(&ret.for_user());
        nombre_final.push(b',');
        ppi = np + 1;
    }
    nombre_final.pop(); // quitar la coma final
    nombre_final.push(b')');
    Ok(Some(nombre_final))
}

/* Evaluar: núcleo recursivo */
pub fn evaluar(
    inter: &mut Interpreter,
    expr: &[u8],
    p1in: isize,
    p2in: isize,
    forced_tipo: Option<Tipo>,
) -> Result<DataValue, RunError> {
    let (mut p1, mut p2) = (p1in, p2in);
    let (pos_op, np1, np2) = buscar_operador(expr, p1, p2);
    p1 = np1;
    p2 = np2;
    if pos_op != -1 && get(expr, pos_op) == Some(b',') {
        return Err(inter.runtime_error(lat("Se esperaba solo una expresión"), 284));
    }
    if pos_op == -1 {
        if p2 < p1 {
            return Ok(DataValue::empty(match forced_tipo {
                Some(t) => tv_clone(t),
                None => tv_clone(VT_DESCONOCIDO),
            }));
        }
        let c = get(expr, p1);
        if c == Some(b'\'') || c == Some(b'"') {
            return Ok(DataValue::str(substr(expr, p1 + 1, p2)));
        }
        if let Some(c) = c {
            if c.is_ascii_digit() || c == b'.' || c == b'-' || c == b'+' {
                let v = parse_float(&substr(expr, p1, p2 + 1));
                return Ok(DataValue::real(if v.is_nan() { 0.0 } else { v }));
            }
        }
        let sub = substr(expr, p1, p2 + 1);
        if sub == b"VERDADERO" || sub == b"FALSO" {
            return Ok(DataValue::logic(sub == b"VERDADERO"));
        }
        // buscar '(' saltando espacios: FOO1(2) o TRUNC (A/B)
        let mut pm = -1isize;
        for k in p1..=p2 {
            let ch = match get(expr, k) {
                Some(ch) => ch,
                None => break,
            };
            if ch == b' ' || ch == b'\t' {
                continue;
            }
            if ch == b'(' {
                pm = k;
                break;
            }
            // si es letra/dígito/_, es parte del nombre; si es otra cosa, no hay '('
            if !(es_letra(ch, false) || (ch >= b'0' && ch <= b'9') || ch == b'_') {
                break;
            }
        }
        if pm > p2 {
            pm = -1;
        }
        if pm == -1 {
            // variable común
            let nombre = substr(expr, p1, p2 + 1);
            if !inter.running
                && (palabra_reservada(&nombre)
                    || inter.main_process_name.as_deref() == Some(nombre.as_slice()))
            {
                let mut m = lat("Identificador no válido (");
                m.extend_from_slice(&nombre);
                m.push(b')');
                return Err(inter.runtime_error(m, 285));
            }
            if let Some(func) = inter.es_funcion(&nombre) {
                if func.cant_arg != 0 {
                    let mut m = lat("Faltan parámetros para la función (");
                    m.extend_from_slice(&nombre);
                    m.push(b')');
                    return Err(inter.runtime_error(m, 286));
                }
                return evaluar_funcion(inter, &func, b"()", forced_tipo, true);
            }
            if memoria::leer_dims(&inter.memoria, &nombre).is_some() {
                let mut m = lat("Faltan subíndices para el arreglo (");
                m.extend_from_slice(&nombre);
                m.push(b')');
                return Err(inter.runtime_error(m, 220));
            }
            if inter.lang.force_define_vars
                && inter.running
                && !memoria::esta_definida(&inter.memoria, &nombre)
            {
                let mut m = lat("Variable no definida (");
                m.extend_from_slice(&nombre);
                m.push(b')');
                return Err(inter.runtime_error(m, 210));
            }
            if inter.lang.force_init_vars
                && inter.running
                && !memoria::esta_inicializada(&inter.memoria, &nombre)
            {
                let mut m = lat("Variable no inicializada (");
                m.extend_from_slice(&nombre);
                m.push(b')');
                return Err(inter.runtime_error(m, 215));
            }
            return Ok(memoria::leer(&inter.memoria, &nombre));
        } else {
            // arreglo o función
            while pm > p1 && (get(expr, pm - 1) == Some(b' ') || get(expr, pm - 1) == Some(b'\t')) {
                pm -= 1;
            }
            let nombre = substr(expr, p1, pm);
            if let Some(func) = inter.es_funcion(&nombre) {
                // el substring de argumentos puede empezar con espacios si los quité
                let mut arg_start = pm;
                while arg_start <= p2 && get(expr, arg_start) != Some(b'(') {
                    arg_start += 1;
                }
                return evaluar_funcion(inter, &func, &substr(expr, arg_start, p2 + 1), forced_tipo, true);
            } else {
                if palabra_reservada(&nombre) {
                    let mut m = lat("Identificador no válido (");
                    m.extend_from_slice(&nombre);
                    m.push(b')');
                    return Err(inter.runtime_error(m, 287));
                }
                if inter.lang.force_define_vars
                    && inter.running
                    && !memoria::esta_definida(&inter.memoria, &nombre)
                {
                    let mut m = lat("Variable no definida (");
                    m.extend_from_slice(&nombre);
                    m.push(b')');
                    return Err(inter.runtime_error(m, 209));
                }
                let aux = substr(expr, p1, p2 + 1);
                match check_dims(inter, &aux, &CheckDimsOpts::default())? {
                    None => return Ok(DataValue::error()),
                    Some(canon) => {
                        if inter.lang.force_init_vars
                            && inter.running
                            && !memoria::esta_inicializada(&inter.memoria, &canon)
                        {
                            let mut m = lat("Posición no inicializada (");
                            m.extend_from_slice(&canon);
                            m.push(b')');
                            return Err(inter.runtime_error(m, 288));
                        }
                        return Ok(memoria::leer(&inter.memoria, &canon));
                    }
                }
            }
        }
    } else {
        let op = get(expr, pos_op).unwrap_or(0);
        let next = get(expr, pos_op + 1).unwrap_or(0);
        let p1a = p1;
        let mut p2a = pos_op + 1;
        let p1b = pos_op - 1;
        let p2b = p2;
        if next == b'=' || next == b'&' || next == b'|' || next == b'>' {
            p2a += 1;
        }
        let td1 = determinar_tipo(inter, expr, p1a, p1b);
        let td2 = determinar_tipo(inter, expr, p2a, p2b);
        if (op != b'~' && !tv_is_ok(td1)) || !tv_is_ok(td2) {
            if op != b'~' {
                evaluar(inter, expr, p1a, p1b, None)?;
            }
            evaluar(inter, expr, p2a, p2b, None)?;
            return Ok(DataValue::error());
        }
        match op {
            b'|' | b'&' => {
                if (!tv_eq(td1, VT_LOGICA) && !aplicar_tipo(inter, expr, p1a, p1b, VT_LOGICA))
                    || (!tv_eq(td2, VT_LOGICA) && !aplicar_tipo(inter, expr, p2a, p2b, VT_LOGICA))
                {
                    return Err(inter.runtime_error(
                        lat("No coinciden los tipos (|/O, &/Y). Los operandos deben ser lógicos."),
                        289,
                    ));
                }
                let mut s1 = evaluar(inter, expr, p1a, p1b, Some(VT_LOGICA))?;
                if inter.running {
                    if op == b'|' && s1.as_bool() {
                        return Ok(DataValue::logic(true));
                    }
                    if op == b'&' && !s1.as_bool() {
                        return Ok(DataValue::logic(false));
                    }
                }
                let s2 = evaluar(inter, expr, p2a, p2b, Some(VT_LOGICA))?;
                if !s1.can_be_logic() || !s2.can_be_logic() {
                    return Ok(DataValue::error());
                }
                return Ok(DataValue::logic(if op == b'|' {
                    s1.as_bool() || s2.as_bool()
                } else {
                    s1.as_bool() && s2.as_bool()
                }));
            }
            b'~' | b'!' => {
                if op != b'!' || next != b'=' {
                    if p1a != pos_op {
                        // reescribir como ~(expr) con el prefijo intacto
                        let mut aux = substr(expr, 0, pos_op);
                        aux.push(b'(');
                        aux.extend_from_slice(&substr(expr, pos_op, p2 + 1));
                        aux.push(b')');
                        return evaluar(inter, &aux, p1, p2 + 2, forced_tipo);
                    }
                    if p2a > p2 {
                        return Err(inter.runtime_error(lat("Falta operando para la negación (~/NO)."), 290));
                    }
                    if !tv_eq(td2, VT_LOGICA) && !aplicar_tipo(inter, expr, p2a, p2, VT_LOGICA) {
                        return Err(inter.runtime_error(
                            lat("No coinciden los tipos (~ o NO). El operando debe ser lógico."),
                            291,
                        ));
                    }
                    let s2 = evaluar(inter, expr, p2a, p2b, Some(VT_LOGICA))?;
                    return Ok(DataValue::logic(!s2.as_bool()));
                }
                // cae a comparación <> (distinto)
                return comparar(inter, b'<', b'>', expr, p1a, p1b, p2a, p2b, td1, td2);
            }
            b'<' | b'>' | b'=' => {
                return comparar(inter, op, next, expr, p1a, p1b, p2a, p2b, td1, td2);
            }
            b'+' => {
                let mut t1 = td1;
                let mut t2 = td2;
                if tv_can_be(t1, VT_LOGICA)
                    && !aplicar_tipo(inter, expr, p1a, p1b, VT_CARACTER_O_NUMERICA)
                {
                    return Err(inter.runtime_error(
                        lat("No coinciden los tipos (+). Los operandos deben ser numéricos o caracter."),
                        293,
                    ));
                }
                tv_intersect(&mut t1, VT_CARACTER_O_NUMERICA);
                if tv_can_be(t2, VT_LOGICA)
                    && !aplicar_tipo(inter, expr, p2a, p2b, VT_CARACTER_O_NUMERICA)
                {
                    return Err(inter.runtime_error(
                        lat("No coinciden los tipos (+). Los operandos deben ser numéricos o caracter."),
                        294,
                    ));
                }
                tv_intersect(&mut t2, VT_CARACTER_O_NUMERICA);
                if !tv_eq(t1, t2) {
                    let ot1 = t1;
                    let ot2 = t2;
                    tv_intersect(&mut t1, t2);
                    tv_intersect(&mut t2, ot1);
                    if !tv_is_ok(t1)
                        || !tv_is_ok(t2)
                        || (!tv_eq(ot1, t1) && !aplicar_tipo(inter, expr, p1a, p1b, t1))
                        || (!tv_eq(ot2, t2) && !aplicar_tipo(inter, expr, p2a, p2b, t2))
                        || !tv_eq(t1, t2)
                    {
                        return Err(inter.runtime_error(
                            lat("No coinciden los tipos (+). Los operandos deben ser de igual tipo."),
                            295,
                        ));
                    }
                }
                let tipo = if tv_eq(t1, VT_NUMERICA) || tv_eq(t2, VT_NUMERICA) {
                    VT_NUMERICA
                } else if tv_eq(t1, VT_CARACTER) || tv_eq(t2, VT_CARACTER) {
                    VT_CARACTER
                } else {
                    VT_CARACTER_O_NUMERICA
                };
                let mut s1 = evaluar(inter, expr, p1a, p1b, Some(tipo))?;
                let mut s2 = evaluar(inter, expr, p2a, p2b, Some(tipo))?;
                if !tv_intersect(&mut s1.tipo, s2.tipo) || !tv_intersect(&mut s2.tipo, s1.tipo) {
                    return Err(inter.runtime_error(
                        lat("No coinciden los tipos (+). Los operandos deben ser de igual tipo."),
                        295,
                    ));
                }
                if tv_eq(tipo, VT_CARACTER) {
                    let mut a = s1.as_string();
                    a.extend_from_slice(&s2.as_string());
                    return Ok(DataValue::str(a));
                }
                return Ok(DataValue::real(s1.as_real() + s2.as_real()));
            }
            b'-' | b'*' | b'/' | b'^' | b'%' => {
                if (!tv_eq(td1, VT_NUMERICA) && !aplicar_tipo(inter, expr, p1a, p1b, VT_NUMERICA))
                    || (!tv_eq(td2, VT_NUMERICA) && !aplicar_tipo(inter, expr, p2a, p2b, VT_NUMERICA))
                {
                    return Err(inter.runtime_error(
                        lat("No coinciden los tipos (+, -, *, /, ^, % o MOD). Los operandos deben ser numéricos."),
                        213,
                    ));
                }
                let s1 = evaluar(inter, expr, p1a, p1b, Some(VT_NUMERICA))?;
                let s2 = evaluar(inter, expr, p2a, p2b, Some(VT_NUMERICA))?;
                if !s1.can_be_real() || !s2.can_be_real() {
                    return Ok(DataValue::error());
                }
                let mut res = 0.0f64;
                let o1v = s1.as_real();
                let o2v = s2.as_real();
                match op {
                    b'-' => res = o1v - o2v,
                    b'*' => res = o1v * o2v,
                    b'/' => {
                        if o2v == 0.0 {
                            if inter.running {
                                return Err(inter.runtime_error(lat("División por cero"), 296));
                            }
                            res = 0.0;
                        } else {
                            res = o1v / o2v;
                        }
                    }
                    b'%' => {
                        if o2v.floor() == 0.0 {
                            if inter.running {
                                return Err(inter.runtime_error(
                                    lat("El segundo operando para el operador MOD no puede ser cero"),
                                    316,
                                ));
                            }
                            res = 0.0;
                        } else {
                            if o1v != o1v.floor() || o2v != o2v.floor() {
                                return Err(inter.runtime_error(
                                    lat("Los operandos para el operador MOD deben ser enteros"),
                                    298,
                                ));
                            }
                            res = o1v.trunc() % o2v.trunc();
                        }
                    }
                    b'^' => res = o1v.powf(o2v),
                    _ => {}
                }
                return Ok(DataValue::real(res));
            }
            _ => {}
        }
    }
    Ok(DataValue::error())
}

/* comparaciones (=, <>, <, >, <=, >=) con epsilon difuso */
fn comparar(
    inter: &mut Interpreter,
    op: u8,
    next: u8,
    expr: &[u8],
    p1a: isize,
    p1b: isize,
    p2a: isize,
    p2b: isize,
    td1in: Tipo,
    td2in: Tipo,
) -> Result<DataValue, RunError> {
    let mut td1 = td1in;
    let mut td2 = td2in;
    let (mut op_real, mut next_real) = (op, next);
    if op == b'!' && next == b'=' {
        op_real = b'<';
        next_real = b'>';
    }
    if (op_real == b'<' || op_real == b'>') && next_real != b'>' {
        if td1.cb_log {
            tv_intersect(&mut td1, VT_CARACTER_O_NUMERICA);
            aplicar_tipo(inter, expr, p1a, p1b, VT_CARACTER_O_NUMERICA);
        }
        if td2.cb_log {
            tv_intersect(&mut td2, VT_CARACTER_O_NUMERICA);
            aplicar_tipo(inter, expr, p2a, p2b, VT_CARACTER_O_NUMERICA);
        }
        if !tv_is_ok(td1) || !tv_is_ok(td2) {
            return Err(inter.runtime_error(
                lat("No coinciden los tipos (<, >, <= o >=). Los operandos no deben ser lógicos."),
                292,
            ));
        }
    }
    let mut t = tv_clone(VT_DESCONOCIDO);
    if !tv_is_known(td1) {
        if tv_is_known(td2) {
            t = tv_clone(td2);
            if !aplicar_tipo(inter, expr, p1a, p1b, td2) {
                return Ok(DataValue::error());
            }
        }
    } else {
        if !tv_is_known(td2) {
            t = tv_clone(td1);
            if !aplicar_tipo(inter, expr, p2a, p2b, td1) {
                return Ok(DataValue::error());
            }
        } else if !tv_eq(td1, td2) {
            return Err(inter.runtime_error(
                lat("No coinciden los tipos (<, >, <=, >=, <> o =). No se puede comparar variables o expresiones de distinto tipo."),
                207,
            ));
        }
    }
    let s1 = evaluar(inter, expr, p1a, p1b, Some(t))?;
    let s2 = evaluar(inter, expr, p2a, p2b, Some(t))?;
    if !tv_is_ok(s1.tipo) || !tv_is_ok(s2.tipo) {
        return Ok(DataValue::error());
    }
    tv_intersect(&mut t, s1.tipo);
    tv_intersect(&mut t, s2.tipo);
    if t.cb_num {
        if op_real == b'<' {
            if next_real == b'>' {
                let mut diff = s1.as_real() - s2.as_real();
                if diff < 0.0 {
                    diff = -diff;
                }
                return Ok(DataValue::logic(diff >= EPS));
            } else if next_real == b'=' {
                return Ok(DataValue::logic((s1.as_real() - EPS) <= s2.as_real()));
            } else {
                return Ok(DataValue::logic((s1.as_real() + EPS) < s2.as_real()));
            }
        } else if op_real == b'>' {
            if next_real == b'=' {
                return Ok(DataValue::logic((s1.as_real() + EPS) >= s2.as_real()));
            } else {
                return Ok(DataValue::logic((s1.as_real() - EPS) > s2.as_real()));
            }
        } else {
            let mut diff = s1.as_real() - s2.as_real();
            if diff < 0.0 {
                diff = -diff;
            }
            return Ok(DataValue::logic(diff < EPS));
        }
    } else if tv_eq(t, VT_LOGICA) {
        if op_real == b'<' && next_real == b'>' {
            return Ok(DataValue::logic(s1.as_bool() != s2.as_bool()));
        } else if op_real == b'=' {
            return Ok(DataValue::logic(s1.as_bool() == s2.as_bool()));
        }
        return Ok(DataValue::error());
    } else {
        let a = s1.as_string();
        let b = s2.as_string();
        if op_real == b'<' {
            if next_real == b'>' {
                return Ok(DataValue::logic(a != b));
            } else if next_real == b'=' {
                return Ok(DataValue::logic(a <= b));
            } else {
                return Ok(DataValue::logic(a < b));
            }
        } else if op_real == b'>' {
            if next_real == b'=' {
                return Ok(DataValue::logic(a >= b));
            } else {
                return Ok(DataValue::logic(a > b));
            }
        } else {
            return Ok(DataValue::logic(a == b));
        }
    }
}

/* Evaluar wrapper: expresión completa */
pub fn evaluar_expr(
    inter: &mut Interpreter,
    expr: &[u8],
    forced_tipo: Option<Tipo>,
) -> Result<DataValue, RunError> {
    let p1 = 0isize;
    let p2 = expr.len() as isize - 1;
    evaluar(inter, expr, p1, p2, forced_tipo)
}
