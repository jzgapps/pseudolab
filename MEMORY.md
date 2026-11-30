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
  origen eliminada); creados `AGENTS.md` y `MEMORY.md`; repositorio GitHub
  actualizado, GitHub Pages y Release.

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

- [ ] Verificar/limpiar el directorio vacío `Desktop\PseudoLab` (bloqueado por
      un proceso; borrar cuando se libere).
- [ ] Confirmar despliegue de GitHub Pages tras el cambio de fuente a Actions
      (workflow desde `app/`).
- [ ] Revisar favicon (PNG de 32 px / 179 bytes es pequeño; considerar 48–64 px).
- [ ] Posible port a Rust (ver informe de viabilidad en la conversación).
