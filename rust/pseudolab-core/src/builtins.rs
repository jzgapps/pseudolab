//! Funciones predefinidas (makeBuiltins) y estructura Funcion.
//!
//! En el JS original `makeBuiltins(inter)` devuelve un objeto con claves
//! mayúsculas; aquí hay un enum + lookup. La implementación (que necesita
//! `runtimeError`/`lang`) vive en `interp.rs`.

use crate::memoria::MemRc;
use crate::types::{Tipo, VT_ERROR};

/// Identificadores de las funciones predefinidas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    Pi,
    Euler,
    Rc, // alias de RAIZ
    Abs,
    Ln,
    Exp,
    Sen,
    Asen,
    Acos,
    Cos,
    Tan,
    Atan,
    Azar,
    Aleatorio,
    Trunc,
    Redon,
    Longitud,
    Mayusculas, // también MAYÚSCULAS
    Minusculas, // también MINÚSCULAS
    Subcadena,
    Concatenar,
    ConvertirANumero, // también CONVERTIRANÚMERO
    ConvertirATexto,
}

/// Claves del objeto `builtins` original (para `Memoria.leerDims` y afines).
pub const BUILTINS_NAMES: &[&[u8]] = &[
    b"PI",
    b"EULER",
    b"RC",
    b"RAIZ",
    b"ABS",
    b"LN",
    b"EXP",
    b"SEN",
    b"ASEN",
    b"ACOS",
    b"COS",
    b"TAN",
    b"ATAN",
    b"AZAR",
    b"ALEATORIO",
    b"TRUNC",
    b"REDON",
    b"LONGITUD",
    b"MAYUSCULAS",
    b"MAY\xDASCULAS",
    b"MINUSCULAS",
    b"MIN\xDASCULAS",
    b"SUBCADENA",
    b"CONCATENAR",
    b"CONVERTIRANUMERO",
    b"CONVERTIRAN\xDAMERO",
    b"CONVERTIRATEXTO",
];

pub fn lookup_builtin(nombre: &[u8]) -> Option<Builtin> {
    Some(match nombre {
        b"PI" => Builtin::Pi,
        b"EULER" => Builtin::Euler,
        b"RC" | b"RAIZ" => Builtin::Rc,
        b"ABS" => Builtin::Abs,
        b"LN" => Builtin::Ln,
        b"EXP" => Builtin::Exp,
        b"SEN" => Builtin::Sen,
        b"ASEN" => Builtin::Asen,
        b"ACOS" => Builtin::Acos,
        b"COS" => Builtin::Cos,
        b"TAN" => Builtin::Tan,
        b"ATAN" => Builtin::Atan,
        b"AZAR" => Builtin::Azar,
        b"ALEATORIO" => Builtin::Aleatorio,
        b"TRUNC" => Builtin::Trunc,
        b"REDON" => Builtin::Redon,
        b"LONGITUD" => Builtin::Longitud,
        b"MAYUSCULAS" | b"MAY\xDASCULAS" => Builtin::Mayusculas,
        b"MINUSCULAS" | b"MIN\xDASCULAS" => Builtin::Minusculas,
        b"SUBCADENA" => Builtin::Subcadena,
        b"CONCATENAR" => Builtin::Concatenar,
        b"CONVERTIRANUMERO" | b"CONVERTIRAN\xDAMERO" => Builtin::ConvertirANumero,
        b"CONVERTIRATEXTO" => Builtin::ConvertirATexto,
        _ => return None,
    })
}

/// Pasaje de argumentos de un subproceso del usuario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pasaje {
    Desconocido,
    Referencia,
    Valor,
}

/// Función: predefinida (`builtin = Some`) o subproceso del usuario.
#[derive(Debug, Clone)]
pub struct Funcion {
    pub tipos: Vec<Tipo>,        // [retorno, arg1..argN]
    pub cant_arg: usize,
    pub builtin: Option<Builtin>, // null => subproceso del usuario (JS `func`)
    pub pasajes: Vec<Pasaje>,
    pub nombres: Vec<Vec<u8>>,   // ['' o retorno, nombres de args...]
    pub line_start: i32,
    pub line_end: i32,
    pub id: Vec<u8>,
    pub memoria: Option<MemRc>,  // memoria del subproceso (reset en load)
}

impl Funcion {
    /// new Funcion(tipoRetorno, impl, ...tiposArg) del original.
    pub fn nueva(tipo_retorno: Tipo, builtin: Option<Builtin>, tipos_arg: &[Tipo]) -> Self {
        let mut tipos = vec![tipo_retorno];
        tipos.extend_from_slice(tipos_arg);
        let cant_arg = tipos_arg.len();
        Funcion {
            tipos,
            cant_arg,
            builtin,
            pasajes: vec![Pasaje::Desconocido; cant_arg + 1],
            nombres: {
                let mut n = vec![Vec::new()];
                n.resize(cant_arg + 1, Vec::new());
                n
            },
            line_start: -1,
            line_end: -1,
            id: Vec::new(),
            memoria: None,
        }
    }

    /// getTipo(i): tipos[i] || VT_ERROR.
    pub fn get_tipo(&self, i: usize) -> Tipo {
        self.tipos.get(i).copied().unwrap_or(VT_ERROR)
    }

    /// pasajes[i] (fuera de rango => Desconocido).
    pub fn get_pasaje(&self, i: usize) -> Pasaje {
        self.pasajes.get(i).copied().unwrap_or(Pasaje::Desconocido)
    }
}

/// Firma de una función predefinida (tipos de makeBuiltins original).
pub fn builtin_funcion(b: Builtin) -> Funcion {
    use crate::types::{VT_CARACTER, VT_NUMERICA, VT_NUMERICA_ENTERA};
    use Builtin::*;
    let (ret, args): (Tipo, Vec<Tipo>) = match b {
        Pi | Euler => (VT_NUMERICA, vec![]),
        Rc | Abs | Ln | Exp | Sen | Asen | Acos | Cos | Tan | Atan | Trunc | Redon => {
            (VT_NUMERICA, vec![VT_NUMERICA])
        }
        Azar => (VT_NUMERICA, vec![VT_NUMERICA_ENTERA]),
        Aleatorio => (VT_NUMERICA, vec![VT_NUMERICA_ENTERA, VT_NUMERICA_ENTERA]),
        Longitud => (VT_NUMERICA, vec![VT_CARACTER]),
        Mayusculas | Minusculas => (VT_CARACTER, vec![VT_CARACTER]),
        Subcadena => (
            VT_CARACTER,
            vec![VT_CARACTER, VT_NUMERICA_ENTERA, VT_NUMERICA_ENTERA],
        ),
        Concatenar => (VT_CARACTER, vec![VT_CARACTER, VT_CARACTER]),
        ConvertirANumero => (VT_NUMERICA, vec![VT_CARACTER]),
        ConvertirATexto => (VT_CARACTER, vec![VT_NUMERICA]),
    };
    Funcion::nueva(ret, Some(b), &args)
}
