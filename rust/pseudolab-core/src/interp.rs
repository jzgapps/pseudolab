//! Ejecutor — port de engine-interp.js (Ejecutar.cpp del PSeInt original).

use std::collections::HashMap;

use crate::builtins::{builtin_funcion, lookup_builtin, Builtin, Funcion};
use crate::eval::{self, CheckDimsOpts};
use crate::io::{BufferedIo, Io, RunError, Suspended};
use crate::memoria::{self, MemRc};
use crate::program::{It, Linea, Programa};
use crate::types::*;
use crate::util::*;

/// Perfil de lenguaje (lang del original).
#[derive(Debug, Clone)]
pub struct Lang {
    pub force_define_vars: bool,
    pub force_init_vars: bool,
    pub force_semicolon: bool,
    pub base_zero_arrays: bool,
    pub allow_concatenation: bool,
    pub allow_dynamic_dimensions: bool,
    pub overload_equal: bool,
    pub coloquial_conditions: bool,
    pub lazy_syntax: bool,
    pub word_operators: bool,
    pub enable_user_functions: bool,
    pub enable_string_functions: bool,
    pub integer_only_switch: bool,
    pub deduce_negative_step: bool,
    pub allow_accents: bool,
    pub allow_repeat_while: bool,
    pub allow_for_each: bool,
    pub protect_for_counter: bool,
}

impl Lang {
    /// nombre de flag del `.arg` original -> campo de Lang (compartido por
    /// el CLI y la capa WASM; el mapa es1:1 con `run-one.js`).
    pub fn aplicar_flag(&mut self, nombre: &str, valor: bool) {
        match nombre {
            "integer_only_switch" => self.integer_only_switch = valor,
            "force_define_vars" => self.force_define_vars = valor,
            "force_init_vars" => self.force_init_vars = valor,
            "force_semicolon" => self.force_semicolon = valor,
            "base_zero_arrays" => self.base_zero_arrays = valor,
            "allow_concatenation" => self.allow_concatenation = valor,
            "allow_dinamyc_dimensions" => self.allow_dynamic_dimensions = valor,
            "overload_equal" => self.overload_equal = valor,
            "coloquial_conditions" => self.coloquial_conditions = valor,
            "lazy_syntax" => self.lazy_syntax = valor,
            "word_operators" => self.word_operators = valor,
            "enable_user_functions" => self.enable_user_functions = valor,
            "enable_string_functions" => self.enable_string_functions = valor,
            "deduce_negative_for_step" => self.deduce_negative_step = valor,
            "allow_accents" => self.allow_accents = valor,
            "allow_repeat_while" => self.allow_repeat_while = valor,
            "allow_for_each" => self.allow_for_each = valor,
            "protect_for_counter" => self.protect_for_counter = valor,
            _ => {}
        }
    }
}

impl Default for Lang {
    fn default() -> Self {
        Lang {
            force_define_vars: false,
            force_init_vars: false,
            force_semicolon: false,
            base_zero_arrays: false,
            allow_concatenation: true,
            allow_dynamic_dimensions: true,
            overload_equal: false,
            coloquial_conditions: true,
            lazy_syntax: true,
            word_operators: true,
            enable_user_functions: true,
            enable_string_functions: true,
            integer_only_switch: false,
            deduce_negative_step: true,
            allow_accents: true,
            allow_repeat_while: true,
            allow_for_each: true,
            protect_for_counter: false,
        }
    }
}

pub struct Interpreter {
    pub io: Box<dyn Io>,
    pub lang: Lang,
    pub subprocesos: HashMap<Vec<u8>, Funcion>,
    pub main_process_name: Option<Vec<u8>>,
    pub global_memoria: MemRc,
    pub memoria: MemRc,
    pub running: bool,
    pub programa: Programa,
    pub current_line: usize,
    pub current_user_line: i32,
    pub call_stack: Vec<(Vec<u8>, i32)>,
    pub halted: bool,
    pub on_line: Option<Box<dyn FnMut(i32)>>,
    pub parse_errors: Vec<PSeIntError>,
    pub main_func: Option<Funcion>,
    /// Estado del generador aleatorio (determinista → replay idéntico).
    pub rng: u64,
}

fn interrumpido(linea: i32) -> RunError {
    PSeIntError::new(lat("Ejecución interrumpida por el usuario."), linea, false, 0).into()
}

impl Interpreter {
    pub fn new(io: Box<dyn Io>, lang: Option<Lang>) -> Self {
        let lang = lang.unwrap_or_default();
        set_allow_accents(lang.allow_accents);
        let global_memoria = memoria::new_memoria(lang.base_zero_arrays);
        Interpreter {
            io,
            memoria: global_memoria.clone(),
            lang,
            subprocesos: HashMap::new(),
            main_process_name: None,
            global_memoria,
            running: false,
            programa: Programa::new(),
            current_line: 0,
            current_user_line: 0,
            call_stack: Vec::new(),
            halted: false,
            on_line: None,
            parse_errors: Vec::new(),
            main_func: None,
            rng: 0x2545F4914F6CDD1D,
        }
    }

    /// Salida acumulada si la E/S es un BufferedIo (CLI/harness).
    pub fn output_text(&self) -> Vec<u8> {
        match self.io.as_any().downcast_ref::<BufferedIo>() {
            Some(b) => b.text(),
            None => Vec::new(),
        }
    }

    pub fn es_funcion(&self, nombre: &[u8]) -> Option<Funcion> {
        self.es_funcion_incl(nombre, false)
    }

    pub fn es_funcion_incl(&self, nombre: &[u8], include_main: bool) -> Option<Funcion> {
        if !include_main && self.main_process_name.as_deref() == Some(nombre) {
            return None;
        }
        if let Some(f) = self.subprocesos.get(nombre) {
            return Some(f.clone());
        }
        lookup_builtin(nombre).map(builtin_funcion)
    }

    pub fn runtime_error(&self, msg: Vec<u8>, code: i32) -> RunError {
        let mut m = b"ERROR: ".to_vec();
        m.extend_from_slice(&msg);
        let mut e = PSeIntError::new(m, self.current_user_line, false, code);
        e.call_stack = self.call_stack.clone();
        e.into()
    }

    /* Evaluación estática durante el parseo (EvaluarSC del original):
       infiere tipos sin ejecutar; los errores se reportan como sintaxis. */
    pub fn evaluar_estatico(
        &mut self,
        expr: &[u8],
        forced_tipo: Option<Tipo>,
        user_line: i32,
    ) -> Result<DataValue, RunError> {
        match eval::evaluar_expr(self, expr, forced_tipo) {
            Err(RunError::PSeint(e)) if !e.is_syntax => {
                let mut msg = e.msg;
                if msg.starts_with(b"ERROR: ") {
                    msg = msg[7..].to_vec();
                }
                Err(PSeIntError::new(msg, user_line, true, e.code).into())
            }
            other => {
                // si no hubo nada raro, aplica el tipo a las variables (como el original)
                if let (Some(ft), Ok(ret)) = (forced_tipo, &other) {
                    if !tv_eq(ft, VT_DESCONOCIDO) && ret.is_ok() {
                        let _ = eval::aplicar_tipo(self, expr, 0, expr.len() as isize - 1, ft);
                    }
                }
                other
            }
        }
    }

    /* ---------- preparación ---------- */
    pub fn load(&mut self, source: &[u8]) -> Result<(), RunError> {
        self.memoria = memoria::new_memoria(self.lang.base_zero_arrays);
        self.global_memoria = self.memoria.clone();
        self.subprocesos.clear();
        self.main_process_name = None;
        self.call_stack.clear();
        self.halted = false;
        self.parse_errors.clear();
        self.main_func = None;
        self.programa = crate::parser::parse(self, source)?;
        // limpiar el análisis estático antes de ejecutar (como el original)
        memoria::reset(&mut self.global_memoria.borrow_mut());
        for f in self.subprocesos.values() {
            if let Some(m) = &f.memoria {
                memoria::reset(&mut m.borrow_mut());
            }
        }
        // localizar proceso principal
        let mut main_found: Option<Funcion> = None;
        for i in 0..self.programa.lines.len() {
            if self.programa.lines[i].r#type == It::Proceso {
                let t = self.programa.lines[i].text.clone();
                let nombre =
                    crate::parser::extraer_nombre_de_sub_proceso(&substr(&t, 8, t.len() as isize));
                if let Some(f) = self.subprocesos.get(&nombre) {
                    let esperado = self.main_process_name.clone().unwrap_or_default();
                    if f.id == esperado {
                        let mut f = f.clone();
                        f.line_start = i as i32;
                        main_found = Some(f);
                        break;
                    }
                }
            }
        }
        if main_found.is_none() && self.parse_errors.is_empty() {
            return Err(
                PSeIntError::new(lat("No hay un proceso/algoritmo principal."), 1, true, 273)
                    .into(),
            );
        }
        // si hay errores de parseo (incluido el 273), no se ejecuta
        self.main_func = main_found;
        Ok(())
    }

    /* ---------- ejecución completa ---------- */
    pub fn run(&mut self) -> Result<(), RunError> {
        self.running = true;
        let mainf = match &self.main_func {
            Some(f) => f.clone(),
            None => {
                self.running = false;
                return Err(PSeIntError::new(lat("No hay un proceso/algoritmo principal."), 1, true, 273).into());
            }
        };
        // reutiliza la memoria del parseo (tipos inferidos, como el original)
        self.memoria = mainf.memoria.clone().unwrap_or_else(|| self.global_memoria.clone());
        let res = self.ejecutar_rango(
            (mainf.line_start + 1) as usize,
            (mainf.line_end - 1) as usize,
        );
        self.running = false;
        res
    }

    fn mark(&mut self, line: usize) -> Result<(), RunError> {
        self.current_line = line;
        self.current_user_line = self
            .programa
            .lines
            .get(line)
            .map(|l| l.user_line)
            .unwrap_or(0);
        if let Some(hook) = &mut self.on_line {
            hook(self.current_user_line);
        }
        if self.halted {
            return Err(interrumpido(self.current_user_line));
        }
        Ok(())
    }

    pub fn ejecutar_rango(&mut self, from: usize, to: usize) -> Result<(), RunError> {
        let mut line = from;
        while line <= to {
            if self.halted {
                return Err(interrumpido(self.current_user_line));
            }
            let node = match self.programa.lines.get(line) {
                Some(n) => n.clone(),
                None => {
                    line += 1;
                    continue;
                }
            };
            self.mark(line)?;
            let t = node.r#type;
            let jump = match t {
                It::Null | It::Entonces | It::Sino | It::Opcion | It::DeOtroModo => None,
                It::Escribir => {
                    self.exec_escribir(&node, true)?;
                    None
                }
                It::EscribirNl => {
                    self.exec_escribir(&node, false)?;
                    None
                }
                It::Leer => {
                    self.exec_leer(&node)?;
                    None
                }
                It::Asignar => {
                    self.exec_asignar(&node)?;
                    None
                }
                It::Dimension => {
                    self.exec_dimension(&node)?;
                    None
                }
                It::Definir => {
                    self.exec_definir(&node)?;
                    None
                }
                It::BorrarPantalla => {
                    self.io.clear();
                    None
                }
                It::EsperarTecla => {
                    self.io.esperar_tecla()?;
                    None
                }
                It::Esperar => {
                    self.exec_esperar(&node)?;
                    None
                }
                It::Invocar => {
                    self.exec_invocar(&node)?;
                    None
                }
                It::Si => Some(self.exec_si(line)?),
                It::Mientras => Some(self.exec_mientras(line)?),
                It::Repetir => Some(self.exec_repetir(line)?),
                It::Para => Some(self.exec_para(line)?),
                It::ParaCada => Some(self.exec_para_cada(line)?),
                It::Segun => Some(self.exec_segun(line)?),
                It::FinSi
                | It::FinMientras
                | It::FinPara
                | It::FinSegun
                | It::HastaQue
                | It::MientrasQue
                | It::FinProceso
                | It::FinSubproceso => {
                    // manejados por la estructura padre; si aparecen aquí se ignoran
                    None
                }
                _ => None,
            };
            line = match jump {
                Some(n) => n.saturating_sub(1),
                None => line,
            };
            line += 1;
        }
        Ok(())
    }

    /* ---------- ESCRIBIR ---------- */
    fn exec_escribir(&mut self, node: &Linea, saltar: bool) -> Result<(), RunError> {
        let mut cadena = if node.text.starts_with(b"ESCRIBIR_SIN_SALTAR ") {
            substr(&node.text, 20, node.text.len() as isize)
        } else {
            substr(&node.text, 9, node.text.len() as isize)
        };
        let clen = cadena.len() as isize;
        cadena = substr(&cadena, 0, clen - 1); // quitar ;
        // separar parámetros por comas al nivel 0
        let mut i = 0usize;
        while i < cadena.len() {
            let mut par_level = 0i32;
            let start = i;
            while i < cadena.len() {
                let c = cadena[i];
                if c == b'\'' {
                    i += 1;
                    while i <cadena.len() && cadena[i] != b'\'' {
                        i += 1;
                    }
                    i += 1;
                    continue;
                }
                if c == b'(' {
                    par_level += 1;
                } else if c == b')' {
                    par_level -= 1;
                } else if par_level == 0 && c == b',' {
                    break;
                }
                i += 1;
            }
            let expr = substr(&cadena, start as isize, i as isize);
            i += 1; // saltar coma
            if expr.iter().all(|c| c.is_ascii_whitespace()) {
                break;
            }
            let res = eval::evaluar_expr(self, &expr, None)?;
            if res.is_ok() {
                let out = res.for_user();
                self.io.output(&out, "output");
            }
        }
        if saltar {
            self.io.output(b"\n", "output");
        }
        Ok(())
    }

    /* ---------- LEER ---------- */
    fn exec_leer(&mut self, node: &Linea) -> Result<(), RunError> {
        let mut cadena = substr(&node.text, 5, node.text.len() as isize);
        let clen = cadena.len() as isize;
        cadena = substr(&cadena, 0, clen - 1); // quitar ;
        let mut i = 0usize;
        while i < cadena.len() {
            let mut par_level = 0i32;
            let start = i;
            while i < cadena.len() {
                let c = cadena[i];
                if c == b'\'' {
                    i += 1;
                    while i < cadena.len() && cadena[i] != b'\'' {
                        i += 1;
                    }
                    i += 1;
                    continue;
                }
                if c == b'(' {
                    par_level += 1;
                } else if c == b')' {
                    par_level -= 1;
                } else if par_level == 0 && c == b',' {
                    break;
                }
                i += 1;
            }
            let mut aux2 = substr(&cadena, start as isize, i as isize);
            i += 1;
            if aux2.iter().all(|c| c.is_ascii_whitespace()) {
                break;
            }
            if self.lang.force_define_vars && !memoria::esta_definida(&self.memoria, &aux2) {
                let mut m = lat("Variable no definida (");
                m.extend_from_slice(&aux2);
                m.extend_from_slice(b").");
                return Err(self.runtime_error(m, 208));
            }
            let mut tipo = memoria::leer_tipo(&self.memoria, &aux2);
            let dims = memoria::leer_dims(&self.memoria, &aux2);
            let pp = idx_of(&aux2, b"(", 0);
            if dims.is_some() && pp == -1 {
                let mut m = lat("Faltan subíndices para el arreglo (");
                m.extend_from_slice(&aux2);
                m.extend_from_slice(b").");
                return Err(self.runtime_error(m, 200));
            } else if dims.is_none() && pp != -1 {
                let mut m = lat("La variable (");
                m.extend_from_slice(&substr(&aux2, 0, pp));
                m.extend_from_slice(b") no es un arreglo.");
                return Err(self.runtime_error(m, 201));
            }
            if dims.is_some() {
                let canon = eval::check_dims(self, &aux2, &CheckDimsOpts::default())?;
                let canon = match canon {
                    Some(c) => c,
                    None => return Ok(()),
                };
                aux2 = canon;
            }
            if tipo.read_only {
                let mut m = lat("No se puede modificar la variable ");
                m.extend_from_slice(&aux2);
                return Err(self.runtime_error(m, 322));
            }
            self.io.output(b"> ", "input-prompt");
            let mut aux1 = match self.io.input() {
                Ok(v) => v,
                Err(Suspended::NeedInput) if !self.io.interactive() => {
                    return Err(PSeIntError::new(
                        lat("Sin entradas disponibles."),
                        self.current_user_line,
                        false,
                        214,
                    )
                    .into());
                }
                Err(s) => return Err(s.into()),
            };
            while aux1.last() == Some(&b'\r') || aux1.last() == Some(&b'\n') {
                aux1.pop();
            }
            let aux_up = to_upper_esp(&aux1);
            if aux_up == b"VERDADERO" || aux_up == b"FALSO" {
                aux1 = aux_up;
            }
            if tv_eq(tipo, VT_LOGICA)
                && aux1.len() == 1
                && (aux1[0].to_ascii_uppercase() == b'F' || aux1[0] == b'0')
            {
                aux1 = lat("FALSO");
            }
            if tv_eq(tipo, VT_LOGICA)
                && aux1.len() == 1
                && (aux1[0].to_ascii_uppercase() == b'V' || aux1[0] == b'1')
            {
                aux1 = lat("VERDADERO");
            }
            let tipo2 = guest_tipo(&aux1);
            if !tv_intersect(&mut tipo, tipo2) {
                let mut m = lat("No coinciden los tipos (");
                m.extend_from_slice(&aux2);
                m.extend_from_slice(b").");
                return Err(self.runtime_error(m, 120));
            } else if tv_eq(tipo, VT_NUMERICA_ENTERA)
                && tipo.rounded
                && idx_of(&aux1, b".", 0) != -1
            {
                let mut m = lat("No coinciden los tipos (");
                m.extend_from_slice(&aux2);
                m.extend_from_slice(b"), el valor ingresado debe ser un entero.");
                return Err(self.runtime_error(m, 313));
            }
            memoria::definir_tipo(&self.memoria, &aux2, tipo, None);
            // convertir al tipo
            let val;
            if tipo.cb_num && !tipo.cb_car && !tipo.cb_log {
                let v = parse_float(&aux1);
                val = DataValue::real(if v.is_nan() { 0.0 } else { v });
            } else if tipo.cb_log && !tipo.cb_num && !tipo.cb_car {
                val = DataValue::logic(aux1 == b"VERDADERO");
            } else if tipo.cb_car && !tipo.cb_num && !tipo.cb_log {
                val = DataValue::str(aux1);
            } else if aux1 == b"VERDADERO" || aux1 == b"FALSO" {
                val = DataValue {
                    tipo: Tipo { cb_log: true, cb_num: false, cb_car: true, rounded: false, read_only: false },
                    val: Val::Bool(aux1 == b"VERDADERO"),
                };
            } else {
                let g = guest_tipo(&aux1);
                if g.cb_num && !g.cb_car {
                    val = DataValue {
                        tipo: Tipo { cb_log: false, cb_num: true, cb_car: true, rounded: false, read_only: false },
                        val: Val::Real(parse_float(&aux1)),
                    };
                } else {
                    val = DataValue {
                        tipo: Tipo { cb_log: false, cb_num: false, cb_car: true, rounded: false, read_only: false },
                        val: Val::Str(aux1),
                    };
                }
            }
            memoria::escribir_valor(&self.memoria, &aux2, &val);
        }
        Ok(())
    }

    /* ---------- ASIGNAR ---------- */
    fn exec_asignar(&mut self, node: &Linea) -> Result<(), RunError> {
        let cadena = substr(&node.text, 8, node.text.len() as isize); // "ASIGNAR "
        let tmp1 = idx_of(&cadena, b"<-", 0);
        let mut aux1 = substr(&cadena, 0, tmp1);
        // aux2: quitar flecha, ; y paréntesis extras
        let mut aux2 = substr(&cadena, tmp1 + 3, cadena.len() as isize); // quita "<-(" inicial
                                                     // quitar el paréntesis final añadido por el parser y el ;
        let mut depth = 1i32;
        let mut end = 0usize;
        while end < aux2.len() {
            let c = aux2[end];
            if c == b'\'' {
                end += 1;
                while end < aux2.len() && aux2[end] != b'\'' {
                    end += 1;
                }
                end += 1;
                continue;
            }
            if c == b'(' {
                depth += 1;
            } else if c == b')' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            end += 1;
        }
        aux2 = substr(&aux2, 0, end as isize);
        if aux2.last() == Some(&b';') {
            aux2.pop();
        }
        if self.lang.force_define_vars && !memoria::esta_definida(&self.memoria, &aux1) {
            let mut m = lat("La variable (");
            m.extend_from_slice(&aux1);
            m.extend_from_slice(b") no est\xE1 definida.");
            return Err(self.runtime_error(m, 211));
        }
        if memoria::leer_dims(&self.memoria, &aux1).is_some() {
            if idx_of(&aux1, b"(", 0) == -1 {
                let mut m = lat("Faltan subíndices para el arreglo (");
                m.extend_from_slice(&aux1);
                m.extend_from_slice(b").");
                return Err(self.runtime_error(m, 200));
            }
            let canon = eval::check_dims(self, &aux1, &CheckDimsOpts::default())?;
            let canon = match canon {
                Some(c) => c,
                None => return Ok(()),
            };
            aux1 = canon;
        } else if idx_of(&aux1, b"(", 0) != -1 {
            let mut m = lat("La variable (");
            m.extend_from_slice(&substr(&aux1, 0, idx_of(&aux1, b"(", 0)));
            m.extend_from_slice(b") no es un arreglo.");
            return Err(self.runtime_error(m, 201));
        }
        let mut result = eval::evaluar_expr(self, &aux2, None)?;
        if !result.is_ok() {
            return Ok(());
        }
        let tipo_aux1 = memoria::leer_tipo(&self.memoria, &aux1);
        if !tv_can_be(tipo_aux1, result.tipo) {
            return Err(self.runtime_error(lat("No coinciden los tipos."), 125));
        }
        if tipo_aux1.read_only {
            let mut m = lat("No se puede modificar la variable ");
            m.extend_from_slice(&aux1);
            return Err(self.runtime_error(m, 322));
        }
        if tv_eq(tipo_aux1, VT_NUMERICA_ENTERA)
            && tipo_aux1.rounded
            && result.as_int_f64() != result.as_real()
        {
            return Err(self.runtime_error(
                lat("No coinciden los tipos, el valor a asignar debe ser un entero."),
                314,
            ));
        }
        result.tipo.rounded = false;
        memoria::definir_tipo(&self.memoria, &aux1, result.tipo, None);
        memoria::escribir_valor(&self.memoria, &aux1, &result);
        Ok(())
    }

    /* ---------- DIMENSION ---------- */
    fn exec_dimension(&mut self, node: &Linea) -> Result<(), RunError> {
        let mut cadena = node.text.clone();
        loop {
            let mut otro: Vec<u8> = Vec::new();
            cadena = substr(&cadena, 10, cadena.len() as isize); // "DIMENSION "
            let pos_par = idx_of(&cadena, b"(", 0);
            if pos_par == -1 {
                return Ok(());
            }
            let name = substr(&cadena, 0, pos_par);
            let mut aux2 = substr(&cadena, (name.len() + 1) as isize, cadena.len() as isize);
            let a2len = aux2.len() as isize;
            aux2 = substr(&aux2, 0, a2len - 2); // quita ");" final
                                               // separar este arreglo del siguiente (buscar ")" de nivel 0)
            let mut anid_parent = 0i32;
            let mut cant_dims = 0usize;
            let mut i = 0usize;
            while i < aux2.len() {
                while i < aux2.len()
                    && !(anid_parent == 0 && (aux2[i] == b',' || aux2[i] == b')'))
                {
                    if aux2[i] == b'(' {
                        anid_parent += 1;
                    } else if aux2[i] == b')' {
                        anid_parent -= 1;
                    }
                    i += 1;
                }
                if i < aux2.len() && aux2[i] == b')' {
                    let mut o = substr(&aux2, (i + 2) as isize, aux2.len() as isize);
                    let mut nuevo = lat("DIMENSION ");
                    nuevo.append(&mut o);
                    nuevo.extend_from_slice(b");");
                    otro = nuevo;
                    aux2 = substr(&aux2, 0, i as isize);
                    aux2.push(b',');
                    cant_dims += 1;
                    break;
                }
                cant_dims += 1;
                i += 1;
            }
            let mut dim: Vec<i32> = vec![0; cant_dims + 1];
            dim[0] = cant_dims as i32;
            let mut last = 0usize;
            let mut num_idx = 0usize;
            anid_parent = 0;
            let mut i = 0usize;
            while i <= aux2.len() {
                if i == aux2.len() || (anid_parent == 0 && aux2.get(i) == Some(&b',')) {
                    let expr_idx = substr(&aux2, last as isize, i as isize);
                    let index = eval::evaluar_expr(self, &expr_idx, None)?;
                    if !index.can_be_real() {
                        return Err(self.runtime_error(lat("No coinciden los tipos."), 122));
                    }
                    num_idx += 1;
                    dim[num_idx] = index.as_int();
                    if dim[num_idx] <= 0 {
                        return Err(self.runtime_error(
                            lat("Las dimensiones deben ser mayores a 0."),
                            274,
                        ));
                    }
                    last = i + 1;
                    if num_idx >= cant_dims {
                        break;
                    }
                } else if i < aux2.len() {
                    if aux2[i] == b'(' {
                        anid_parent += 1;
                    } else if aux2[i] == b')' {
                        anid_parent -= 1;
                    }
                }
                i += 1;
            }
            if memoria::ha_sido_usada(&self.memoria, &name)
                || memoria::leer_dims(&self.memoria, &name).is_some()
            {
                return Err(self.runtime_error(lat("Identificador en uso."), 123));
            }
            memoria::agregar_arreglo(&self.memoria, &name, &dim);
            cadena = otro;
            if cadena.is_empty() {
                break;
            }
        }
        Ok(())
    }

    /* ---------- DEFINIR ---------- */
    fn exec_definir(&mut self, node: &Linea) -> Result<(), RunError> {
        let mut cadena = substr(&node.text, 8, node.text.len() as isize); // "DEFINIR "
        let mut tipo = VT_DESCONOCIDO;
        let mut rounded = false;
        if right_compare(&cadena, b" COMO LOGICO;") {
            tipo = VT_LOGICA;
            cadena = substr(&cadena, 0, cadena.len() as isize - 13);
        } else if right_compare(&cadena, b" COMO REAL;") {
            tipo = VT_NUMERICA;
            cadena = substr(&cadena, 0, cadena.len() as isize - 11);
        } else if right_compare(&cadena, b" COMO ENTERO;") {
            tipo = VT_NUMERICA_ENTERA;
            rounded = true;
            cadena = substr(&cadena, 0, cadena.len() as isize - 13);
        } else if right_compare(&cadena, b" COMO CARACTER;") {
            tipo = VT_CARACTER;
            cadena = substr(&cadena, 0, cadena.len() as isize - 15);
        }
        // separar nombres por coma
        let mut tmp1 = 0i32;
        let mut tmp2 = 0usize;
        while tmp2 < cadena.len() {
            while tmp2 < cadena.len() && !(tmp1 == 0 && cadena[tmp2] == b',') {
                tmp2 += 1;
                if tmp2 < cadena.len() {
                    if cadena[tmp2] == b'(' {
                        tmp1 += 1;
                    } else if cadena[tmp2] == b')' {
                        tmp1 -= 1;
                    }
                }
            }
            let aux2 = substr(&cadena, 0, tmp2 as isize);
            cadena = substr(&cadena, (tmp2 + 1) as isize, cadena.len() as isize);
            tmp2 = 0;
            tmp1 = 0;
            if memoria::esta_definida(&self.memoria, &aux2)
                || memoria::esta_inicializada(&self.memoria, &aux2)
            {
                let mut m = lat("La variable (");
                m.extend_from_slice(&aux2);
                m.extend_from_slice(b") ya estaba definida.");
                return Err(self.runtime_error(m, 124));
            }
            if std::env::var("PSL_TRACE").is_ok() {
                eprintln!(
                    "[definir] aux2={:?} tipo_ent={} defined_antes={}",
                    String::from_utf8_lossy(&aux2),
                    tv_eq(tipo, VT_NUMERICA_ENTERA),
                    memoria::esta_definida(&self.memoria, &aux2)
                );
            }
            memoria::definir_tipo(&self.memoria, &aux2, tipo, Some(rounded));
        }
        Ok(())
    }

    /* ---------- ESPERAR ---------- */
    fn exec_esperar(&mut self, node: &Linea) -> Result<(), RunError> {
        let mut aux2 = substr(&node.text, 8, node.text.len() as isize); // "ESPERAR "
        let mut factor = 1i64;
        if right_compare(&aux2, b" SEGUNDO;") {
            factor = 1000;
            aux2 = substr(&aux2, 0, aux2.len() as isize - 9);
        } else if right_compare(&aux2, b" SEGUNDOS;") {
            factor = 1000;
            aux2 = substr(&aux2, 0, aux2.len() as isize - 10);
        } else if right_compare(&aux2, b" MILISEGUNDO;") {
            factor = 1;
            aux2 = substr(&aux2, 0, aux2.len() as isize - 13);
        } else if right_compare(&aux2, b" MILISEGUNDOS;") {
            factor = 1;
            aux2 = substr(&aux2, 0, aux2.len() as isize - 14);
        }
        let time = eval::evaluar_expr(self, &aux2, None)?;
        if !time.can_be_real() {
            return Err(self.runtime_error(
                lat("La longitud del intervalo debe ser numérica."),
                219,
            ));
        }
        let ms = time.as_int_f64() as i64 * factor;
        self.io.sleep(ms)?;
        Ok(())
    }

    /* ---------- INVOCAR ---------- */
    fn exec_invocar(&mut self, node: &Linea) -> Result<(), RunError> {
        let mut llamada = substr(&node.text, 8, node.text.len() as isize); // "INVOCAR "
        let llen = llamada.len() as isize;
        llamada = substr(&llamada, 0, llen - 1); // quitar ;
        let p = idx_of(&llamada, b"(", 0);
        let func = if p == -1 {
            self.es_funcion(&llamada)
        } else {
            self.es_funcion(&substr(&llamada, 0, p))
        };
        let func = match func {
            Some(f) => f,
            None => {
                let mut m = lat("Subproceso no encontrado (");
                let head = if p == -1 { llamada.clone() } else { substr(&llamada, 0, p) };
                m.extend_from_slice(&head);
                m.push(b')');
                return Err(self.runtime_error(m, 279));
            }
        };
        let args: Vec<u8> = if p == -1 {
            lat("()")
        } else {
            substr(&llamada, p, llamada.len() as isize)
        };
        eval::evaluar_funcion(self, &func, &args, None, false)?;
        Ok(())
    }

    /* ---------- búsqueda de límites de estructuras ---------- */
    fn find_matching(
        &self,
        line: usize,
        open_types: &[It],
        close_type: It,
        mid_types: Option<&[It]>,
    ) -> (usize, isize) {
        let mut anid = 0i32;
        let mut mid = -1isize;
        let mut l = line + 1;
        while l < self.programa.lines.len() {
            let t = self.programa.lines[l].r#type;
            if anid == 0 && t == close_type {
                return (l, mid);
            }
            if anid == 0
                && mid_types.map(|m| m.contains(&t)).unwrap_or(false)
                && mid == -1
            {
                mid = l as isize;
            }
            if open_types.contains(&t) {
                anid += 1;
            } else if t == close_type {
                anid -= 1;
            }
            l += 1;
        }
        (self.programa.lines.len().saturating_sub(1), mid)
    }

    /* ---------- SI ---------- */
    fn exec_si(&mut self, line: usize) -> Result<usize, RunError> {
        let t = self.programa.lines[line].text.clone();
        let cadena = substr(&t, 3, t.len() as isize);
        let condition = eval::evaluar_expr(self, &cadena, Some(VT_LOGICA))?.as_bool();
        let (line_finsi, line_sino) =
            self.find_matching(line, &[It::Si], It::FinSi, Some(&[It::Sino]));
        if condition {
            let limite = if line_sino == -1 { line_finsi } else { line_sino as usize };
            self.ejecutar_rango(line + 2, limite.saturating_sub(1))?; // saltar ENTONCES
        } else if line_sino != -1 {
            self.ejecutar_rango(line_sino as usize + 1, line_finsi.saturating_sub(1))?;
        }
        Ok(line_finsi + 1)
    }

    /* ---------- MIENTRAS ---------- */
    fn exec_mientras(&mut self, line: usize) -> Result<usize, RunError> {
        let t = self.programa.lines[line].text.clone();
        let mut cadena = substr(&t, 9, t.len() as isize); // "MIENTRAS "
        let clen = cadena.len() as isize;
        cadena = substr(&cadena, 0, clen - 6); // quitar _HACER
        let (line_fin, _) = self.find_matching(line, &[It::Mientras], It::FinMientras, None);
        let mut condition = eval::evaluar_expr(self, &cadena, Some(VT_LOGICA))?.as_bool();
        while condition {
            if self.halted {
                return Err(interrumpido(self.current_user_line));
            }
            self.ejecutar_rango(line + 1, line_fin.saturating_sub(1))?;
            self.mark(line)?;
            condition = eval::evaluar_expr(self, &cadena, Some(VT_LOGICA))?.as_bool();
        }
        Ok(line_fin + 1)
    }

    /* ---------- REPETIR ... HASTA QUE / MIENTRAS QUE ---------- */
    fn exec_repetir(&mut self, line: usize) -> Result<usize, RunError> {
        let mut line_hasta = line + 1;
        let mut anid = 0i32;
        while line_hasta < self.programa.lines.len() {
            let t = self.programa.lines[line_hasta].r#type;
            if anid == 0 && (t == It::HastaQue || t == It::MientrasQue) {
                break;
            }
            if t == It::Repetir {
                anid += 1;
            } else if t == It::HastaQue || t == It::MientrasQue {
                anid -= 1;
            }
            line_hasta += 1;
        }
        let hasta_node = match self.programa.lines.get(line_hasta) {
            Some(n) => n.clone(),
            None => return Err(interrumpido(self.current_user_line)),
        };
        let (cadena, valor_verdad) = if hasta_node.r#type == It::HastaQue {
            (substr(&hasta_node.text, 10, hasta_node.text.len() as isize), false)
        } else {
            (substr(&hasta_node.text, 13, hasta_node.text.len() as isize), true)
        };
        let mut continuar = true;
        while continuar {
            if self.halted {
                return Err(interrumpido(self.current_user_line));
            }
            self.ejecutar_rango(line + 1, line_hasta.saturating_sub(1))?;
            self.mark(line_hasta)?;
            continuar =
                eval::evaluar_expr(self, &cadena, Some(VT_LOGICA))?.as_bool() == valor_verdad;
        }
        Ok(line_hasta + 1)
    }

    /* ---------- PARA ---------- */
    fn exec_para(&mut self, line: usize) -> Result<usize, RunError> {
        let t = self.programa.lines[line].text.clone();
        let mut cadena = substr(&t, 5, t.len() as isize);
        let clen = cadena.len() as isize;
        cadena = substr(&cadena, 0, clen - 6); // quitar _HACER
        let tmp1 = idx_of(&cadena, b" HASTA ", 0);
        let aux1 = substr(&cadena, 0, tmp1);
        let resto = substr(&cadena, tmp1 + 7, cadena.len() as isize);
        let pos_flecha = idx_of(&aux1, b"<-", 0);
        let contador = substr(&aux1, 0, pos_flecha);
        let mut expr_ini = substr(&aux1, pos_flecha + 2, aux1.len() as isize);
        // quitar paréntesis añadidos por el parser
        if expr_ini.first() == Some(&b'(') && expr_ini.last() == Some(&b')') {
            expr_ini = substr(&expr_ini, 1, expr_ini.len() as isize - 1);
        }
        memoria::definir_tipo(&self.memoria, &contador, VT_NUMERICA, None);
        if self.lang.protect_for_counter {
            memoria::set_read_only(&self.memoria, &contador, true);
        }
        let res_ini = eval::evaluar_expr(self, &expr_ini, Some(VT_NUMERICA))?;
        if !res_ini.can_be_real() {
            return Err(self.runtime_error(lat("No coinciden los tipos."), 126));
        }
        let res_paso;
        let positivo;
        let res_fin;
        let pos_paso = idx_of(&resto, b" CON PASO ", 0);
        if pos_paso != -1 {
            let mut expr_fin = substr(&resto, 0, pos_paso);
            if right_compare(&expr_fin, b" HACER") {
                expr_fin = substr(&expr_fin, 0, expr_fin.len() as isize - 6);
            }
            res_fin = eval::evaluar_expr(self, &expr_fin, Some(VT_NUMERICA))?;
            let expr_paso = substr(&resto, pos_paso + 10, resto.len() as isize);
            res_paso = eval::evaluar_expr(self, &expr_paso, Some(VT_NUMERICA))?;
            positivo = res_paso.as_real() >= 0.0;
        } else {
            res_fin = eval::evaluar_expr(self, &resto, Some(VT_NUMERICA))?;
            if self.lang.deduce_negative_step && res_ini.as_real() > res_fin.as_real() {
                positivo = false;
                res_paso = DataValue::int_v(-1);
            } else {
                positivo = true;
                res_paso = DataValue::int_v(1);
            }
        }
        let (line_fin, _) = self.find_matching(line, &[It::Para, It::ParaCada], It::FinPara, None);
        memoria::escribir_valor(&self.memoria, &contador, &res_ini);
        loop {
            let res_cont = eval::evaluar_expr(self, &contador, Some(VT_NUMERICA))?;
            if if positivo {
                res_cont.as_real() > res_fin.as_real()
            } else {
                res_cont.as_real() < res_fin.as_real()
            } {
                break;
            }
            if self.halted {
                return Err(interrumpido(self.current_user_line));
            }
            self.ejecutar_rango(line + 1, line_fin.saturating_sub(1))?;
            self.mark(line)?;
            let res_cont2 = eval::evaluar_expr(self, &contador, Some(VT_NUMERICA))?;
            memoria::escribir_valor(
                &self.memoria,
                &contador,
                &DataValue::real(res_cont2.as_real() + res_paso.as_real()),
            );
        }
        if self.lang.protect_for_counter {
            memoria::set_read_only(&self.memoria, &contador, false);
            memoria::desinicializar(&self.memoria, &contador);
        }
        Ok(line_fin + 1)
    }

    /* ---------- PARA CADA ---------- */
    fn exec_para_cada(&mut self, line: usize) -> Result<usize, RunError> {
        let t = self.programa.lines[line].text.clone();
        let mut cadena = substr(&t, 9, t.len() as isize); // "PARACADA "
        let clen = cadena.len() as isize;
        cadena = substr(&cadena, 0, clen - 6); // _HACER
        let tmp1 = idx_of(&cadena, b" ", 0);
        let tmp2 = if tmp1 < 0 { -1 } else { idx_of(&cadena, b" ", (tmp1 as usize).saturating_add(4)) };
        let aux1 = substr(&cadena, 0, tmp1); // elemento
        let aux2 = substr(
            &cadena,
            tmp1 + 4,
            if tmp2 == -1 { cadena.len() as isize } else { tmp2 },
        ); // arreglo
        let (line_fin, _) = self.find_matching(line, &[It::Para, It::ParaCada], It::FinPara, None);
        let dims = match memoria::leer_dims(&self.memoria, &aux2) {
            Some(d) => d,
            None => {
                let mut m = lat("La variable (");
                m.extend_from_slice(&aux2);
                m.extend_from_slice(b") no es un arreglo.");
                return Err(self.runtime_error(m, 276));
            }
        };
        let mut nelems = 1i32;
        for i in 1..=dims[0] as usize {
            nelems *= dims[i];
        }
        let base = if self.lang.base_zero_arrays { 0 } else { 1 };
        for i in 0..nelems {
            if self.halted {
                return Err(interrumpido(self.current_user_line));
            }
            // JS: let elemento = ')' (engine-interp.js 495) — sin este ')' la
            // clave del elemento queda "R(1" y la lectura devuelve vacío.
            let mut elemento: Vec<u8> = b")".to_vec();
            let mut naux = 1i32;
            for j in (1..=dims[0] as usize).rev() {
                let mut nuevo = lat(",");
                nuevo.extend_from_slice((base + (i / naux) % dims[j]).to_string().as_bytes());
                nuevo.append(&mut elemento);
                elemento = nuevo;
                naux *= dims[j];
            }
            let mut nuevo = aux2.clone();
            nuevo.push(b'(');
            nuevo.extend_from_slice(&elemento[1..]);
            let elemento = nuevo;
            if !memoria::definir_tipo(&self.memoria, &aux1, memoria::leer_tipo(&self.memoria, &elemento), None)
            {
                return Err(self.runtime_error(lat("No coinciden los tipos."), 277));
            }
            memoria::escribir_valor(
                &self.memoria,
                &aux1,
                &memoria::leer_valor(&self.memoria, &elemento),
            );
            self.ejecutar_rango(line + 1, line_fin.saturating_sub(1))?;
            memoria::definir_tipo(&self.memoria, &elemento, memoria::leer_tipo(&self.memoria, &aux1), None);
            memoria::escribir_valor(
                &self.memoria,
                &elemento,
                &memoria::leer_valor(&self.memoria, &aux1),
            );
        }
        memoria::desinicializar(&self.memoria, &aux1);
        Ok(line_fin + 1)
    }

    /* ---------- SEGUN ---------- */
    fn exec_segun(&mut self, line: usize) -> Result<usize, RunError> {
        let texto = self.programa.lines[line].text.clone();
        let expr_control = substr(&texto, 6, texto.len() as isize - 6); // sacar SEGUN y _HACER
        let val_control = eval::evaluar_expr(self, &expr_control, Some(VT_CARACTER_O_NUMERICA))?;
        if !val_control.can_be_real() && !val_control.can_be_string() {
            return Err(self.runtime_error(
                lat("La expresión del SEGUN debe ser de tipo numérica o caracter."),
                205,
            ));
        }
        let (line_fin, _) = self.find_matching(line, &[It::Segun], It::FinSegun, None);
        let mut line_opcion = line;
        let mut encontrado = false;
        let mut anid = 0i32;
        while !encontrado {
            line_opcion += 1;
            if !(line_opcion < line_fin) {
                break;
            }
            let t = self.programa.lines[line_opcion].r#type;
            if t == It::Segun {
                anid += 1;
            } else if t == It::FinSegun {
                anid -= 1;
            } else if (t == It::Opcion || t == It::DeOtroModo) && anid == 0 {
                if t == It::DeOtroModo {
                    encontrado = true;
                    break;
                }
                let texto_op = self.programa.lines[line_opcion].text.clone();
                let mut posibles_valores = substr(&texto_op, 7, texto_op.len() as isize); // quitar OPCION_
                let pvlen = posibles_valores.len() as isize;
                posibles_valores = substr(&posibles_valores, 0, pvlen - 1); // ':' -> quitar
                posibles_valores.push(b',');
                let mut pos_fin = idx_of(&posibles_valores, b",", 0);
                while pos_fin != -1 {
                    let expr_opcion = substr(&posibles_valores, 0, pos_fin);
                    posibles_valores =
                        substr(&posibles_valores, pos_fin + 1, posibles_valores.len() as isize);
                    self.mark(line_opcion)?; // el original posiciona el error en la opción
                                             // verificación de tipo previa (como el original)
                    let val_opcion =
                        eval::evaluar_expr(self, &expr_opcion, Some(VT_CARACTER_O_NUMERICA))?;
                    if !val_opcion.can_be_real()
                        && (self.lang.integer_only_switch || !val_opcion.can_be_string())
                    {
                        return Err(self.runtime_error(lat("No coinciden los tipos."), 127));
                    }
                    let mut cmp_expr = b"(".to_vec();
                    cmp_expr.extend_from_slice(&expr_control);
                    cmp_expr.extend_from_slice(b")=(");
                    cmp_expr.extend_from_slice(&expr_opcion);
                    cmp_expr.push(b')');
                    let cmp = eval::evaluar_expr(self, &cmp_expr, None)?;
                    if cmp.as_bool() {
                        encontrado = true;
                        break;
                    }
                    pos_fin = idx_of(&posibles_valores, b",", 0);
                }
            }
        }
        if encontrado {
            let mut line_fin_opcion = line_opcion + 1;
            anid = 0;
            while line_fin_opcion < self.programa.lines.len() {
                let t = self.programa.lines[line_fin_opcion].r#type;
                if anid == 0
                    && (t == It::FinSegun || t == It::Opcion || t == It::DeOtroModo)
                {
                    break;
                }
                if t == It::Segun {
                    anid += 1;
                } else if t == It::FinSegun {
                    anid -= 1;
                }
                line_fin_opcion += 1;
            }
            self.ejecutar_rango(line_opcion + 1, line_fin_opcion.saturating_sub(1))?;
        }
        Ok(line_fin + 1)
    }
}

/* ---------------- funciones predefinidas (makeBuiltins) ---------------- */

impl Interpreter {
    /// siguiente número en [0,1) — PRNG xorshift64* (determinista).
    pub fn next_random(&mut self) -> f64 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        let v = x.wrapping_mul(0x2545F4914F6CDD1D);
        ((v >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }

    fn builtin_err(&self, msg: Vec<u8>, code: i32) -> Result<DataValue, RunError> {
        if self.running {
            Err(self.runtime_error(msg, code))
        } else {
            Ok(DataValue::empty(VT_NUMERICA))
        }
    }
}

pub fn call_builtin(
    inter: &mut Interpreter,
    b: Builtin,
    a: &[DataValue],
) -> Result<DataValue, RunError> {
    use Builtin::*;
    Ok(match b {
        Pi => DataValue::real(std::f64::consts::PI),
        Euler => DataValue::real(2.7182818284590452353602874713527),
        Rc => {
            let x = a[0].as_real();
            if x < 0.0 {
                inter.builtin_err(lat("Raiz cuadrada de número negativo."), 147)?
            } else {
                DataValue::real(x.sqrt())
            }
        }
        Abs => {
            let d = a[0].as_real();
            DataValue::real(if d < 0.0 { -d } else { d })
        }
        Ln => {
            let x = a[0].as_real();
            if x <= 0.0 {
                inter.builtin_err(lat("Logaritmo de 0 o negativo."), 148)?
            } else {
                DataValue::real(x.ln())
            }
        }
        Exp => DataValue::real(a[0].as_real().exp()),
        Sen => DataValue::real(a[0].as_real().sin()),
        Asen => {
            let x = a[0].as_real();
            if x < -1.0 || x > 1.0 {
                inter.builtin_err(
                    lat("Argumento inválido para la función ASEN (debe estar en [-1;+1])."),
                    312,
                )?
            } else {
                DataValue::real(x.asin())
            }
        }
        Acos => {
            let x = a[0].as_real();
            if x < -1.0 || x > 1.0 {
                inter.builtin_err(
                    lat("Argumento inválido para la función ACOS (debe estar en [-1;+1])."),
                    312,
                )?
            } else {
                DataValue::real(x.acos())
            }
        }
        Cos => DataValue::real(a[0].as_real().cos()),
        Tan => DataValue::real(a[0].as_real().tan()),
        Atan => DataValue::real(a[0].as_real().atan()),
        Azar => {
            let x = a[0].as_int();
            if x <= 0 {
                if inter.running {
                    return Err(inter.runtime_error(lat("Azar de 0 o negativo."), 306));
                }
                DataValue::empty(VT_NUMERICA_ENTERA)
            } else {
                let v = (inter.next_random() * x as f64).floor();
                DataValue::int_v(v as i32)
            }
        }
        Aleatorio => {
            let mut x = a[0].as_int_f64();
            let mut y = a[1].as_int_f64();
            if y < x {
                std::mem::swap(&mut x, &mut y);
            }
            let v = x + (inter.next_random() * (y - x + 1.0)).floor();
            DataValue::int_v(trunc_i32(v))
        }
        Trunc => {
            let dbl = a[0].as_real();
            let mut i = dbl.trunc();
            if (i + 1.0) - dbl < 1e-11 {
                i += 1.0;
            } else if (i - 1.0) - dbl > -1e-11 {
                i -= 1.0;
            }
            DataValue::int_v(trunc_i32(i))
        }
        Redon => {
            let x = a[0].as_real();
            DataValue::int_v(trunc_i32(x.trunc() + if x < 0.0 { -0.5 } else { 0.5 }))
        }
        Longitud => DataValue::int_v(a[0].as_string().len() as i32),
        Mayusculas => DataValue::str(to_upper_esp(&a[0].as_string())),
        Minusculas => DataValue::str(to_lower_esp(&a[0].as_string())),
        Subcadena => {
            let s = a[0].as_string();
            let l = s.len() as i32;
            let mut f = a[1].as_int();
            let mut t = a[2].as_int();
            if !inter.lang.base_zero_arrays {
                f -= 1;
                t -= 1;
            }
            if t > l - 1 {
                t = l - 1;
            }
            if f < 0 {
                f = 0;
            }
            if t < f {
                DataValue::empty(VT_CARACTER)
            } else {
                DataValue::str(substr(&s, f as isize, (t + 1) as isize))
            }
        }
        Concatenar => {
            let mut s = a[0].as_string();
            s.extend_from_slice(&a[1].as_string());
            DataValue::str(s)
        }
        ConvertirANumero => {
            let s = a[0].as_string();
            let mut punto = false;
            let mut j = 0usize;
            if !s.is_empty() && (s[0] == b'+' || s[0] == b'-') {
                j = 1;
            }
            for i in j..s.len() {
                if !punto && s[i] == b'.' {
                    punto = true;
                } else if s[i] < b'0' || s[i] > b'9' {
                    let mut m = lat("La cadena (\"");
                    m.extend_from_slice(&s);
                    m.extend_from_slice(b"\") no representa un n\xFAmero.");
                    return Err(inter.runtime_error(m, 311));
                }
            }
            let v = parse_float(&s);
            DataValue::real(if v.is_nan() || v == 0.0 { 0.0 } else { v })
        }
        ConvertirATexto => DataValue::str(a[0].for_user()),
    })
}
