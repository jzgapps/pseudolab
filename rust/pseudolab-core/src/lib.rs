//! PseudoLab — motor de pseudocódigo compatible con PSeInt.
//!
//! Port a Rust de los módulos JS: engine-core, engine-parser,
//! engine-eval, engine-interp. Contratos 1:1 con el original.
//!
//! Representación de cadenas: `Vec<u8>` / `&[u8]` con semántica latin1
//! (1 byte = 1 unidad de código JS), para que `len`, indexado y
//! `substring` coincidan exactamente con el JS original.

pub mod io;
pub mod util;
pub mod types;
pub mod memoria;
pub mod builtins;
pub mod program;
pub mod eval;
pub mod parser;
pub mod interp;

pub use builtins::Funcion;
pub use io::{Io, RunError, Suspended};
pub use types::{DataValue, PSeIntError, Tipo, Val, VT_CARACTER, VT_DESCONOCIDO, VT_ERROR, VT_LOGICA, VT_NUMERICA, VT_NUMERICA_ENTERA, VT_CARACTER_O_NUMERICA};
pub use interp::Interpreter;
pub use program::{It, Programa};
