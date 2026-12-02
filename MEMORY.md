# MEMORY.md — memoria del proyecto PseudoLab

## Qué es

Intérprete de pseudocódigo compatible con PSeInt (extensión `.psc`), escrito en
JS puro: app web (`app/`) + app de escritorio portable con Electron
(`electron/`). Referencia: repo oficial de PSeInt clonado en `pseint-src/`.

- Repo GitHub: `https://github.com/jzgapps/pseudolab` (público, rama `main`).
- GitHub Pages: `https://jzgapps.github.io/pseudolab/`
- Release: `electron/dist/PseudoLab-Portable-1.0.1.exe` (+ instalador NSIS).

## Estructura

```
PseudoLab/
  app/            index.html, css/style.css, favicon.png, js/{app,engine-core,
                  engine-parser,engine-eval,engine-interp}.js
  electron/       main.js, preload.js, package.json (electron-builder), icon.ico,
                  make-icon.py, dist/ (builds, ignorados en git)
  examples/       hola_mundo.psc, promedio.psc, factorial.psc (probados)
  test/           harness: run-all.js, run-one.js, diff-one.js, verify-bundle.js
  pseint-src/     fuentes oficiales PSeInt (solo lectura, .gitignore)
  AGENTS.md       reglas del proyecto
  MEMORY.md       este archivo
  README.md       documentación pública
```

## Historial de cambios

- **2026-10-16** — Motor completo portado desde C++ de PSeInt (parser, evaluator,
  executor, builtins). Suite oficial: 179/180.
- **2026-10-16** — App web (editor con resaltado, consola interactiva, panel de
  variables, ejemplos, ayuda, abrir/guardar `.psc`, puente Electron).
- **2026-10-16** — Empaquetado Electron portable; icono generado con
  `electron/make-icon.py` (PNG/ICO puro Python, 6 tamaños 16→256).
- **2026-10-16** — Fix: `files` de electron-builder con mapeo `from/to` para
  incluir `../app` y `../examples` (con `../app/**/*` NO se empaquetaba).
- **2026-10-16** — v1.0.1: (1) números de línea en vertical → `white-space: pre`
  en `#gutter`; (2) F9/Ctrl+S/O/N pasaron a listener global `document`;
  (3) `stopExecution()` resuelve `inputResolve`/`keyResolve` para desbloquear el
  menú al detener durante `Leer`.
- **2026-11-30** — Migración completa de `Desktop\PseudoLab` a
  `Desktop\Apps REA\PseudoLab` (copia sincronizada 9585 archivos, carpeta de
  origen vaciada); creados `AGENTS.md` y `MEMORY.md`.
- **2026-11-30** — Repo GitHub `jzgapps/pseudolab` reescrito: `git init` nuevo,
  eliminado el repo anidado residual `app/.git` (remoto viejo `pseudolab-jz`),
  push forzado a `main` (46 archivos). `.gitignore` excluye `pseint-src/`,
  `electron/node_modules/`, `electron/dist/`, `__pycache__/`.
- **2026-11-30** — GitHub Pages migrado de *legacy (Jekyll)* a **workflow
  Actions**: `.github/workflows/pages.yml` publica `app/`; Pages API
  `PATCH`/`PUT build_type=workflow` (usar **PUT**, el PATCH devuelve 404).
  Sitio: https://jzgapps.github.io/pseudolab/ (favicon 64 px regenerado).
- **2026-11-30** — Favicon regenerado a 64 px desde `electron/make-icon.py`
  (`png_bytes(64)`); `app/favicon.png` = 305 bytes.
- **2026-11-30** — Build con **NSIS** añadido: `npm run dist` genera
  `PseudoLab-Portable-1.0.1.exe` (70,9 MB) y `PseudoLab-Setup-1.0.1.exe`
  (71,1 MB, asistente, oneClick=false). Instalador probado en silencio
  (`/S`): exit 0, app instalada y respondiendo.
- **2026-11-30** — Release **v1.0.1** publicada (Latest) con ambos binarios:
  https://github.com/jzgapps/pseudolab/releases/tag/v1.0.1
  (el primer intento falló por DNS transitorio y dejó un draft; se re-subieron
  los assets y se publicó con `gh release edit --draft=false`).

## Decisiones y trampas

- **Desviación conocida**: test `20120202-2b` (`--integer_only_switch=1`) espera
  solo 4 `SynError 203`; PseudoLab añade `SynError 100` en líneas 15/21. El
  código fuente de PSeInt (master 2022 y rama pseint2 2025) emite ese error; el
  `.out` no se regenera desde 2012. Se mantiene fidelidad al código fuente.
- El parser/evaluador son `async` (análisis estático tipo `EvaluarSC` en parseo).
- Errores multi-error en `inter.parseErrors[] = {linea, code}` → `=== Line N: SynError CODE`.
- Suite leída como **latin1**; app como **utf8**.
- Comparaciones numéricas con tolerancia ε=1e-11 y salida `%.10f` recortada (como PSeInt).
- `Definir` dentro de un bucle falla en la 2ª iteración en PSeInt real (error 124):
  no usarlo en ejemplos.
- electron-builder: `signAndEditExecutable: false` obligatorio (sin privilegio
  de symlink no firma); portable de ~71 MB.
- PowerShell en este entorno redirige stdout como UTF-16: al difuminar archivos
  decodificar como UTF-16, no como UTF-8.
- La carpeta origen en el escritorio quedó bloqueada por un proceso al borrarla
  (estaba vacía al momento del intento).

## Pendientes

- [x] Borrar `Desktop\PseudoLab` (eliminada por el usuario; ya no es pendiente).
- [x] Acciones de Pages migradas a `checkout@v5`, `configure-pages@v6`,
      `upload-pages-artifact@v4`, `deploy-pages@v5` (ver Fase B abajo).
- [x] Port a Rust: motor completado en la rama `rust` (suite 179/180).
- [x] Fases restantes completadas (WASM, web `/rust`, Tauri, Release) — ver
      entrada **2026-12-02** al final de este archivo.


## 2026-11-30 - Port a Rust (rama ``rust``)

- Workspace Cargo en ``rust/``: ``pseudolab-core`` (motor) + ``pseudolab-cli``
  (CLI). Aislado en worktree ``..\PseudoLab-Rust`` sobre la rama ``rust``;
  el repo principal sigue intacto en ``main``.
- Port 1:1 desde ``app/js/engine-*.js``: parser (SynCheck), eval, memoria,
  builtins, interpretador. Cadenas ``Vec<u8>`` (latin1), mismo contrato de
  errores (``is_syntax``) y mismo formato de salida que ``test/run-one.js``.
- **Suite oficial: 179/180** - identico al motor JS; unico fallo aceptado
  ``20120202-2b``.
- Bugs del port corregidos (los mas relevantes):
  1. ``to_upper_esp``/``to_lower_esp`` no convertian a-z/A-Z (SynError 68 masivos).
  2. ``syn_check_aux2`` corrompia strings con comillas de cierre.
  3. El runner strippeaba las comillas de ``--input="..."`` (el harness JS las
     conserva literales).
  4. DEFINIR: el JS *reemplaza* el espacio por ``,`` al cortar el tipo; el port
     lo *insertaba`` (variables definidas como ``"A "``) -> resolvio 9 tests.
  5. ``Step::Next``: el bucle principal necesita ``x = nx + 1`` (JS hace ``x++``
     al final de cada iteracion, engine-parser.js 1312); sin ese ``+1`` el parser
     no avanzaba (cuelgue) y con ``x += 1`` simple se reprocesaba ``FINSI``
     (SynError 110 falsos).
  6. ``exec_para_cada``: faltaba el ``')'`` inicial de ``elemento`` (JS 495) ->
     clave ``"R(1"`` en vez de ``"R(1)"`` y lecturas vacias.
  7. ``resolve`` (alias por referencia): el guard antciclo comparaba solo el
     nombre base y cortaba cadenas legitimas ``A(x1)->A(x2)->A(principal)``
     (subproceso-16). Ahora se detecta ciclo por (puntero a memoria, nombre).
  8. ``current_func`` no se establecia en la cabecera PROCESO/SUBPROCESO
     (tipos de retorno en FINFUNCION).
- CLI: ``pseudolab-cli <archivo.psc> [--clave=valor ...]`` - flags ``.arg`` con
  comillas literales, salida byte-cruda, ``=== Line N: SynError|ExeError CODE``.
- Trazas opt-in de depuracion: ``PSL_TRACE=1`` (parser: pass/line/catch) y
  ``--debug-line`` (CLI). No afectan al comportamiento por defecto.
- ``test-eval.js`` (scratch): ``2 ^ 10`` con espacios da 1 porque se llama a
  ``evaluarExpr`` sin normalizar la expresion; el JS de referencia se comporta
  igual y en programas reales ambos motores dan 1024.

## 2026-12-02 - Fases A-D: WASM, web /rust, Tauri y Release rust-v1.0.0

Todas las fases del port completadas y verificadas. Los cambios se hicieron en
el worktree ``..\PseudoLab-Rust`` (rama ``rust``) y se fusionaron a ``main``
(fast-forward); Pages redesplegado y Release publicada.

### Fase A - Motor WASM (``rust/pseudolab-wasm``)

- Crate ``cdylib`` + ``wasm-bindgen 0.2.130`` (CLI exacta del Cargo.lock) con
  API: ``parse(src, utf8, flags)`` y ``run(src, utf8, flags, tokens)`` ->
  JSON (``events/vars/stack/main/line/status/error``).
- Replay determinista: PRNG con semilla fija en el core; el motor se detiene
  en ``need_input|need_key|sleep`` y re-ejecuta desde el inicio con los
  tokens precargados; el adaptador solo emite los eventos NUEVOS (delta
  ``delivered``).
- ``WebIo`` (Io con ``interactive()=true``), sin eco de input; ``Lang::
  aplicar_flag`` movido a ``pseudolab-core`` (compartido con el CLI).
- Salida byte-cruda: latin1 (byte=code unit); si hay unidades >255 se codifica
  UTF-8 completo con flag ``utf8`` que gobierna tambien la decodificacion.
- Verificado: ``node test/run-wasm.js`` -> **179/180** (mismo unico fallo
  aceptado).

### Fase B - Web ``/rust`` en Pages

- ``web-rust/``: ``index.html`` (clona el de ``app/``), ``js/engine-wasm.js``
  (adaptador que expone ``window.PseudoInterpreter`` con la MISMA interfaz que
  ``engine-interp.js``, asi ``app.js`` no cambia), ``js/tauri-bridge.js`` y el
  glue versionado ``pseudolab_wasm.js`` + ``pseudolab_wasm_bg.wasm`` (447 KB).
- ``scripts/build-site.js`` compone ``site/``: raiz = version JS (index/css/js/
  favicon) + ``rust/`` autocontenido (copia de web-rust + css, favicon y
  ``js/app.js`` de la version JS). Tauri usa ``frontendDist=site/rust``.
- ``pages.yml``: compone con ``node scripts/build-site.js`` y sube ``site``;
  acciones migradas a ``checkout@v5``, ``configure-pages@v6``,
  ``upload-pages-artifact@v4``, ``deploy-pages@v5``.
- Verificado en vivo: ``https://jzgapps.github.io/pseudolab/`` (JS) y
  ``https://jzgapps.github.io/pseudolab/rust/`` (WASM) -> E2E en navegador
  real: Escribir+Leer+variables OK, sin errores de consola. Despues hubo que
  recomponer el sitio porque la raiz quedo en 404 (site/ sin index.html).

### Fase C - Escritorio Tauri 2 (``rust/pseudolab-tauri``)

- Frontend = ``site/rust`` (mismo UI + motor WASM); comandos ``open_psc``/
  ``save_psc`` con ``rfd`` (dialogos nativos); ``tauri-bridge.js`` expone
  ``window.pseudolab`` con la API del preload de Electron, y ``app.js``
  gana ``hasNative()`` (Electron o Tauri) sin romper la version JS.
- Iconos con ``tauri icon app/favicon.png``. Targets: NSIS unicamente
  (Tauri v2 ya no tiene target ``portable``; el exe con assets embebidos
  cumple esa funcion).
- Build OK: ``pseudolab.exe`` (6,8 MB) + ``PseudoLab_1.0.0_x64-setup.exe``
  (1,7 MB); exe lanzado y respondiendo con ventana correcta.
- Trampas: ``frontendDist`` relativo a ``src-tauri/`` (tres niveles ``../../../``);
  ``rust/.gitignore`` debe ignorar ``pseudolab-tauri/src-tauri/target/``;
  ``pseudolab-tauri`` va en ``exclude`` del workspace (tiene su propio
  Cargo.lock y perfiles).

### Fase D - Merge, Pages y Release

- Commits en ``rust``: ``039e374`` (port), ``672658a`` (WASM+web+Tauri),
  ``bb04bfa`` (site autocontenido); fusion fast-forward a ``main`` + push.
- Tag ``rust-v1.0.0`` + Release con instalador NSIS y portable:
  https://github.com/jzgapps/pseudolab/releases/tag/rust-v1.0.0
- Verificacion final: ``node test/run-rust.js`` 179/180,
  ``node test/run-wasm.js`` 179/180, Pages 200 en todas las rutas,
  E2E navegador en la URL publica.