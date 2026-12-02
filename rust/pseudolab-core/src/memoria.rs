//! Memoria (ámbito de variables) — port de la clase Memoria de engine-core.js.
//!
//! Los alias (pasaje por referencia a subprocesos) apuntan a otras
//! instancias de Memoria; se usa `Rc<RefCell<..>>` para compartir.
//! Las operaciones son funciones libres que reciben `this: &MemRc` para
//! poder resolver alias sin retener préstamos de `RefCell`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::builtins::BUILTINS_NAMES;
use crate::types::{tv_clone, tv_set, DataValue, Tipo, VT_DESCONOCIDO};

/// Información de una variable.
#[derive(Debug, Clone)]
pub struct VarInfo {
    pub tipo: Tipo,
    pub dims: Option<Vec<i32>>, // dims[0] = cantidad de dimensiones
    pub defined: bool,
    pub read_only: bool,
    pub used: bool,
    pub enabled: bool,
}

impl Default for VarInfo {
    fn default() -> Self {
        VarInfo {
            tipo: tv_clone(VT_DESCONOCIDO),
            dims: None,
            defined: false,
            read_only: false,
            used: false,
            enabled: false,
        }
    }
}

pub type MemRc = Rc<RefCell<Memoria>>;

#[derive(Debug)]
pub struct Memoria {
    pub func_nombres: Option<Vec<Vec<u8>>>, // Some => subproceso; nombres[0]=retorno
    pub info: HashMap<Vec<u8>, VarInfo>,
    pub values: HashMap<Vec<u8>, DataValue>,
    /// nombre -> (memoria destino, referencia)
    pub aliases: HashMap<Vec<u8>, (MemRc, Vec<u8>)>,
    pub base_zero_arrays: bool, // lang.baseZeroArrays (para snapshot)
}

pub fn new_memoria(base_zero: bool) -> MemRc {
    Rc::new(RefCell::new(Memoria {
        func_nombres: None,
        info: HashMap::new(),
        values: HashMap::new(),
        aliases: HashMap::new(),
        base_zero_arrays: base_zero,
    }))
}

pub fn memoria_subproceso(base_zero: bool, nombres: Vec<Vec<u8>>) -> MemRc {
    Rc::new(RefCell::new(Memoria {
        func_nombres: Some(nombres),
        info: HashMap::new(),
        values: HashMap::new(),
        aliases: HashMap::new(),
        base_zero_arrays: base_zero,
    }))
}

pub fn quitar_indices(n: &[u8]) -> Vec<u8> {
    match n.iter().position(|&c| c == b'(') {
        Some(p) => n[..p].to_vec(),
        None => n.to_vec(),
    }
}

/// Resuelve alias recursivamente (como el `_resolve` original).
/// Devuelve (memoria destino, nombre).
pub fn resolve(this: &MemRc, nombre: &[u8]) -> (MemRc, Vec<u8>) {
    let mut mem = this.clone();
    let mut nom = nombre.to_vec();
    // El ciclo se detecta por (puntero a memoria, nombre): la misma cadena
    // puede aparecer legítitamente en memorias distintas (subproceso-16:
    // A(x1) -> A(x2) -> A(principal)), y solo cortar por nombre rompía eso.
    let mut seen: Vec<(*const std::cell::RefCell<Memoria>, Vec<u8>)> = Vec::new();
    loop {
        let base = quitar_indices(&nom);
        let al = { mem.borrow().aliases.get(&base).cloned() };
        match al {
            None => return (mem, nom),
            Some((target, ref_name)) => {
                let ptr = std::rc::Rc::as_ptr(&mem);
                if seen.iter().any(|(p, b)| *p == ptr && *b == base) {
                    return (mem, nom); // ciclo real: no seguir
                }
                seen.push((ptr, base.clone()));
                let new_nom = if nom != base {
                    // acceso con índices a través de alias
                    let mut r = quitar_indices(&ref_name);
                    r.extend_from_slice(&nom[base.len()..]);
                    r
                } else {
                    ref_name.clone()
                };
                mem = target;
                nom = new_nom;
            }
        }
    }
}

pub fn existe(this: &MemRc, nombre: &[u8]) -> bool {
    let (m, n) = resolve(this, &quitar_indices(nombre));
    let g = m.borrow();
    g.info.contains_key(&quitar_indices(&n))
}

/// leerDims: None si es función predefinida, alias a posición, o no es arreglo.
pub fn leer_dims(this: &MemRc, nombre: &[u8]) -> Option<Vec<i32>> {
    let mut mem = this.clone();
    let mut nom = nombre.to_vec();
    loop {
        if BUILTINS_NAMES.contains(&quitar_indices(&nom).as_slice()) {
            return None;
        }
        let base = quitar_indices(&nom);
        let al = { mem.borrow().aliases.get(&base).cloned() };
        if let Some((target, ref_name)) = al {
            if ref_name.iter().any(|&c| c == b'(') {
                return None; // alias a una POSICIÓN: no es un arreglo
            }
            mem = target;
            nom = ref_name;
            continue;
        }
        let g = mem.borrow();
        let inf = g.info.get(&base)?;
        return inf.dims.clone();
    }
}

pub fn leer_tipo(this: &MemRc, nombre: &[u8]) -> Tipo {
    let (m, n) = resolve(this, nombre);
    let g = m.borrow();
    match g.info.get(&quitar_indices(&n)) {
        Some(inf) => {
            let mut t = tv_clone(inf.tipo);
            t.read_only = inf.read_only;
            t
        }
        None => tv_clone(VT_DESCONOCIDO),
    }
}

/// definirTipo(nombre, tipo, rounded: Option<bool>)
pub fn definir_tipo(this: &MemRc, nombre: &[u8], tipo: Tipo, rounded: Option<bool>) -> bool {
    let nom = quitar_indices(nombre);
    let (m, n) = resolve(this, &nom);
    let key = quitar_indices(&n);
    let mut g = m.borrow_mut();
    let inf = g.info.entry(key).or_default();
    let ok = match rounded {
        Some(r) => {
            inf.tipo = tv_clone(tipo);
            inf.tipo.rounded = r;
            inf.defined = true;
            true
        }
        None => tv_set(&mut inf.tipo, tipo),
    };
    inf.enabled = true;
    ok
}

pub fn esta_definida(this: &MemRc, nombre: &[u8]) -> bool {
    let (m, n) = resolve(this, nombre);
    let g = m.borrow();
    g.info.get(&quitar_indices(&n)).map(|i| i.defined).unwrap_or(false)
}

pub fn esta_inicializada(this: &MemRc, nombre: &[u8]) -> bool {
    let (m, n) = resolve(this, nombre);
    let g = m.borrow();
    g.values.contains_key(&n)
}

pub fn es_argumento(this: &MemRc, nombre: &[u8]) -> bool {
    let nom = quitar_indices(nombre);
    let g = this.borrow();
    match &g.func_nombres {
        Some(nombres) => nombres.iter().skip(1).any(|n| *n == nom),
        None => false,
    }
}

pub fn ha_sido_usada(this: &MemRc, nombre: &[u8]) -> bool {
    let (m, n) = resolve(this, nombre);
    let g = m.borrow();
    g.info.get(&quitar_indices(&n)).map(|i| i.used).unwrap_or(false)
}

pub fn set_read_only(this: &MemRc, nombre: &[u8], v: bool) {
    let (m, n) = resolve(this, nombre);
    let mut g = m.borrow_mut();
    if let Some(inf) = g.info.get_mut(&quitar_indices(&n)) {
        inf.read_only = v;
    }
}

pub fn desinicializar(this: &MemRc, nombre: &[u8]) {
    let (m, n) = resolve(this, nombre);
    m.borrow_mut().values.remove(&n);
}

pub fn agregar_alias(this: &MemRc, nombre: &[u8], ref_: &[u8], mem_ref: MemRc) {
    this.borrow_mut()
        .aliases
        .insert(quitar_indices(nombre), (mem_ref, ref_.to_vec()));
}

pub fn agregar_arreglo(this: &MemRc, nombre: &[u8], dims: &[i32]) {
    let (m, n) = resolve(this, nombre);
    let key = quitar_indices(&n);
    let mut g = m.borrow_mut();
    let inf = g.info.entry(key).or_default();
    inf.dims = Some(dims.to_vec());
}

pub fn leer_valor(this: &MemRc, nombre: &[u8]) -> DataValue {
    let (m, n) = resolve(this, nombre);
    let mut g = m.borrow_mut();
    if let Some(v) = g.values.get(&n) {
        return v.clone();
    }
    let nom = quitar_indices(&n);
    let inf = g.info.get(&nom).cloned();
    let v = DataValue::empty(match &inf {
        Some(i) => tv_clone(i.tipo),
        None => tv_clone(VT_DESCONOCIDO),
    });
    if inf.is_some() {
        if let Some(i) = g.info.get_mut(&nom) {
            i.used = true;
        }
    }
    g.values.insert(n.clone(), v.clone()); // operator[] crea la entrada
    v
}

/// leer: valor con tipo resuelto (como el JS `leer`).
pub fn leer(this: &MemRc, nombre: &[u8]) -> DataValue {
    let mut c = leer_valor(this, nombre);
    c.tipo = leer_tipo(this, nombre);
    c
}

pub fn escribir_valor(this: &MemRc, nombre: &[u8], valor: &DataValue) {
    let (m, n) = resolve(this, nombre);
    let nom = quitar_indices(&n);
    let mut g = m.borrow_mut();
    let inf = g.info.entry(nom).or_default();
    inf.used = true;
    g.values.insert(
        n,
        DataValue { tipo: tv_clone(valor.tipo), val: valor.val.clone() },
    );
}

/// reset: limpia flags/dims/valores, CONSERVA tipos inferidos.
pub fn reset(mem: &mut Memoria) {
    for inf in mem.info.values_mut() {
        inf.read_only = false;
        inf.defined = false;
        inf.used = false;
        inf.enabled = false;
        inf.dims = None;
    }
    mem.values.clear();
}

#[derive(Debug, Clone)]
pub struct VarSnapshot {
    pub name: Vec<u8>,
    pub value: Option<Vec<u8>>,
    pub array: bool,
    pub tipo: Tipo,
    pub elements: Vec<VarSnapshot>,
}

impl Memoria {
    /// snapshot de variables para el panel (árbol de scopes).
    pub fn snapshot(&self) -> Vec<VarSnapshot> {
        let mut out = Vec::new();
        for (nom, inf) in &self.info {
            if nom.is_empty() {
                continue;
            }
            if let Some(dims) = &inf.dims {
                let elems_total: i32 = dims[1..].iter().product();
                let base: i32 = if self.base_zero_arrays { 0 } else { 1 };
                let mut elems = Vec::new();
                for i in 0..elems_total {
                    let mut idx: Vec<i32> = Vec::new();
                    let mut naux = 1i32;
                    for j in (1..=dims[0] as usize).rev() {
                        idx.insert(0, base + (i / naux) % dims[j]);
                        naux *= dims[j];
                    }
                    let mut key = nom.clone();
                    key.push(b'(');
                    for (k, v) in idx.iter().enumerate() {
                        if k > 0 {
                            key.push(b',');
                        }
                        key.extend_from_slice(v.to_string().as_bytes());
                    }
                    key.push(b')');
                    let v = self.values.get(&key);
                    elems.push(VarSnapshot {
                        name: key,
                        value: v.filter(|v| !v.is_empty()).map(|v| v.for_user()),
                        array: false,
                        tipo: v.map(|v| v.tipo).unwrap_or(inf.tipo),
                        elements: Vec::new(),
                    });
                }
                let mut name = nom.clone();
                name.push(b'[');
                for (k, d) in dims[1..].iter().enumerate() {
                    if k > 0 {
                        name.push(b',');
                    }
                    name.extend_from_slice(d.to_string().as_bytes());
                }
                name.push(b']');
                out.push(VarSnapshot {
                    name,
                    value: None,
                    array: true,
                    tipo: elems[0].tipo,
                    elements: elems,
                });
            } else {
                let v = self.values.get(nom);
                out.push(VarSnapshot {
                    name: nom.clone(),
                    value: v.filter(|v| !v.is_empty()).map(|v| v.for_user()),
                    array: false,
                    tipo: v.map(|v| v.tipo).unwrap_or(inf.tipo),
                    elements: Vec::new(),
                });
            }
        }
        out
    }
}
