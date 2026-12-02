//! Programa normalizado (líneas con tipo IT) — port de Programa/IT del parser.

/// Tipos de línea (IT del original).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum It {
    Null = 0,
    Error,
    Proceso,
    FinProceso,
    Subproceso,
    FinSubproceso,
    Si,
    Entonces,
    Sino,
    FinSi,
    Mientras,
    FinMientras,
    Repetir,
    HastaQue,
    MientrasQue,
    Para,
    ParaCada,
    FinPara,
    Segun,
    Opcion,
    DeOtroModo,
    FinSegun,
    Escribir,
    EscribirNl,
    Leer,
    Asignar,
    Dimension,
    Definir,
    BorrarPantalla,
    EsperarTecla,
    Esperar,
    Invocar,
}

impl It {
    /// isSequential del original.
    pub fn is_sequential(self) -> bool {
        matches!(
            self,
            It::Escribir
                | It::EscribirNl
                | It::Leer
                | It::Asignar
                | It::Dimension
                | It::Definir
                | It::BorrarPantalla
                | It::EsperarTecla
                | It::Esperar
                | It::Invocar
        )
    }
}

/// Línea del programa: {type, text, userLine, inst}.
#[derive(Debug, Clone)]
pub struct Linea {
    pub r#type: It,
    pub text: Vec<u8>,
    pub user_line: i32,
    pub inst: i32,
}

#[derive(Debug, Clone, Default)]
pub struct Programa {
    pub lines: Vec<Linea>,
}

impl Programa {
    pub fn new() -> Self {
        Programa { lines: Vec::new() }
    }

    pub fn insert(&mut self, idx: usize, text: Vec<u8>, user_line: i32) {
        self.lines.insert(
            idx,
            Linea { r#type: It::Null, text, user_line, inst: 0 },
        );
    }

    pub fn erase(&mut self, idx: usize) {
        self.lines.remove(idx);
    }
}
