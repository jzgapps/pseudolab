# AGENTS.md — PseudoLab

> Lee `MEMORY.md` completo antes de actuar. Actualízalo después de cada cambio.
> Responde siempre en español.

## Qué es este proyecto

**PseudoLab**: intérprete de pseudocódigo en español 100% compatible con la
sintaxis de **PSeInt**, con la misma extensión de archivo `.psc`.

- **Web**: `app/index.html` (JS puro, sin dependencias) — sirve como sitio GitHub Pages.
- **Escritorio**: `electron/` (Electron 33 + electron-builder, target portable y NSIS).
- **Referencia canónica**: `pseint-src/` (clone del repo oficial de PSeInt,
  SourceForge). Es código de solo lectura; NO modificar ni commitear.

## Reglas de trabajo

1. **Compatibilidad primero**: cualquier cambio de sintaxis/semántica debe
   validarse con la suite oficial (`node test/run-all.js` → esperado 179/180).
   El caso `20120202-2b` es una desviación conocida y aceptada (ver README).
2. **Motor en 4 módulos** (`app/js/`): `engine-core.js` (valores/memoria/builtins),
   `engine-parser.js` (SynCheck), `engine-eval.js` (new_evaluar), `engine-interp.js`
   (Ejecutar). Mantener el mapeo 1:1 con el C++ original de PSeInt.
3. **No romper la interfaz**: tras tocar UI, ejecutar las verificaciones
   (ver sección Verificación) y regenerar el portable.
4. **Encoding**: los `.psc` de la suite son Latin-1 (el harness los lee así);
   la app lee/escribe UTF-8.
5. **Build**: `signAndEditExecutable: false` es obligatorio (firma falla sin
   privilegio de symlink). No subir `electron/node_modules/` ni `electron/dist/`
   al repo (van en `.gitignore`; los binarios se publican como Release).
6. `pseint-src/` está en `.gitignore` (contiene su propio `.git`).

## Comandos clave

```bash
node test/run-all.js            # suite completa (180 casos, 1 proceso por test)
node test/run-one.js <nombre>   # un test
node test/diff-one.js <nombre>  # diff esperado/obtenido
node test/verify-bundle.js      # verifica que el asar empaquetado tenga los fixes

cd electron
npm start                        # dev
npm run dist                     # portable + instalador en electron/dist/
```

## Verificación obligatoria tras cambios de UI

1. `node --check app/js/app.js`
2. `node test/run-all.js` → 179 OK / 1 fallo (20120202-2b)
3. `npm run dist` en `electron/` y lanzar el `.exe` para confirmar que responde
4. `node test/verify-bundle.js` (md5 del `app.js` empaquetado vs fuente)

## Estructura de la interfaz (puntos frágiles conocidos)

- `#gutter` necesita `white-space: pre` o los números de línea se colapsan en 1 línea.
- Los atajos (F9, Ctrl+S/O/N) van en un listener global de `document`, no en el textarea.
- Al detener con Detener durante `Leer`/`Esperar Tecla` hay que resolver las
  promesas pendientes (`inputResolve`/`keyResolve`); si no, `running` queda en
  true y el menú se bloquea para siempre.

## Port a Rust (rama ``rust``)

- Workspace Cargo en ``rust/``: ``pseudolab-core`` (motor, port 1:1 de
  ``app/js/engine-*.js``) + ``pseudolab-cli`` (CLI con el mismo contrato de
  ``test/run-one.js``).
- Verificacion obligatoria tras cambios en el motor:

```powershell
$env:PATH = "C:\Users\<usuario>\.cargo\bin;" + $env:PATH   # cargo en el PATH
cd rust; cargo build                                        # compila el CLI
cd ..; node test/run-rust.js                                # suite (180 casos)
node test/run-rust.js <dirTests> <exe> <filtro>             # argumentos opcionales
```

- Esperado: **179/180** (unico fallo aceptado ``20120202-2b``).
- Trazas opt-in: ``PSL_TRACE=1`` (parser) y ``--debug-line`` (CLI).

## Port a Rust - entregado (ver MEMORY.md 2026-12-02)

- Motor, CLI, WASM (``rust/pseudolab-wasm``), web ``/rust`` en Pages
  (``web-rust/`` + ``scripts/build-site.js``) y escritorio Tauri
  (``rust/pseudolab-tauri``) completados. Release ``rust-v1.0.0``.
- Verificacion de la capa web/WASM:

```powershell
node test/run-wasm.js        # suite sobre el wasm (179/180)
node scripts/build-site.js   # recomponer site/ tras tocar app/ o web-rust/
```

- El glue WASM esta versionado en ``web-rust/js/``; para regenerarlo:

```powershell
cd rust
cargo build -p pseudolab-wasm --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir ..\web-rust\js --out-name pseudolab_wasm `
  target\wasm32-unknown-unknown\release\pseudolab_wasm.wasm
```