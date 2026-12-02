//! E/S abstracta del intérprete. El motor es síncrono; cuando necesita
//! datos del usuario (o tiempo/tecla) y no los tiene, devuelve
//! `Err(RunError::Suspend(..))`. El llamante puede entonces recolectar
//! la entrada y **re-ejecutar el programa desde el inicio** (replay):
//! con las entradas precargadas el replay es determinista y reproduce
//! exactamente la misma salida hasta el punto de suspensión.

/// Señal de suspensión: el programa no puede continuar sin el entorno.
#[derive(Debug, Clone, PartialEq)]
pub enum Suspended {
    /// Necesita el valor de un `Leer` (sin entradas disponibles).
    NeedInput,
    /// Necesita una tecla (`Esperar Tecla`).
    NeedKey,
    /// Necesita esperar `ms` milisegundos (`Esperar`).
    Sleep(i64),
}

/// Error de ejecución: o un error PSeInt (con código) o una suspensión.
#[derive(Debug, Clone)]
pub enum RunError {
    PSeint(crate::types::PSeIntError),
    Suspend(Suspended),
}

impl From<crate::types::PSeIntError> for RunError {
    fn from(e: crate::types::PSeIntError) -> Self {
        RunError::PSeint(e)
    }
}

impl From<Suspended> for RunError {
    fn from(s: Suspended) -> Self {
        RunError::Suspend(s)
    }
}

/// Interfaz de E/S. `cls` es la clase CSS/estilo del texto de salida
/// ('output' | 'input-prompt'), como en el motor JS.
pub trait Io {
    fn output(&mut self, text: &[u8], cls: &str);
    /// Devuelve `Err(Suspended::NeedInput)` cuando no hay entradas.
    fn input(&mut self) -> Result<Vec<u8>, Suspended>;
    fn clear(&mut self);
    fn esperar_tecla(&mut self) -> Result<(), Suspended>;
    fn sleep(&mut self, ms: i64) -> Result<(), Suspended>;
    /// true = entorno interactivo (la web): NeedInput se propaga como
    /// suspensión; false = precargado (CLI): se convierte en error 214.
    fn interactive(&self) -> bool {
        false
    }
    /// Downcast manual (para recuperar BufferedIo tras Box<dyn Io>).
    fn as_any(&self) -> &dyn std::any::Any;
}

/// E/S de prueba / CLI: entradas precargadas (como io2 del harness JS).
pub struct BufferedIo {
    pub out: Vec<u8>,
    pub inputs: std::collections::VecDeque<Vec<u8>>,
}

impl BufferedIo {
    pub fn new(inputs: Vec<Vec<u8>>) -> Self {
        Self { out: Vec::new(), inputs: inputs.into() }
    }
    pub fn text(&self) -> Vec<u8> {
        self.out.clone()
    }
}

impl Io for BufferedIo {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn output(&mut self, text: &[u8], _cls: &str) {
        self.out.extend_from_slice(text);
    }
    fn input(&mut self) -> Result<Vec<u8>, Suspended> {
        match self.inputs.pop_front() {
            Some(v) => {
                self.out.extend_from_slice(&v);
                self.out.push(b'\n');
                Ok(v)
            }
            None => Err(Suspended::NeedInput),
        }
    }
    fn clear(&mut self) {
        self.out.extend_from_slice(b"***LimpiarPantalla***\n");
    }
    fn esperar_tecla(&mut self) -> Result<(), Suspended> {
        self.out.extend_from_slice(b"***EsperarTecla***\n");
        Ok(())
    }
    fn sleep(&mut self, ms: i64) -> Result<(), Suspended> {
        self.out
            .extend_from_slice(format!("***Esperar{}***\n", ms).as_bytes());
        Ok(())
    }
}
