# PseudoLab

Intérprete de pseudocódigo en español, compatible con la sintaxis de **PSeInt**.
Gramática y semántica derivadas del código fuente oficial de PSeInt
(`https://sourceforge.net/p/pseint/code`, rama `master`).

- **App web**: abrir `app/index.html` en cualquier navegador moderno, o visitar
  **https://jzgapps.github.io/pseudolab/** (GitHub Pages).
- **App de escritorio (Windows x64)** — descargar desde
  [Releases](https://github.com/jzgapps/pseudolab/releases):
  - `PseudoLab-Setup-1.0.1.exe` — instalador (asistente, elige carpeta, crea accesos directos).
  - `PseudoLab-Portable-1.0.1.exe` — portable (no requiere instalación).
  Ambos abren y guardan archivos `.psc`.
- **Extensión de archivos**: `.psc` (la misma que PSeInt; los archivos son
  intercambiables).

## Estructura

```
PseudoLab/
  app/                    App web (también empaquetada en Electron)
    index.html            Interfaz: editor, consola, variables, ayuda
    css/style.css         Tema oscuro
    favicon.png           Icono
    js/
      engine-core.js      Valores, tipos, memoria, funciones predefinidas, utilidades
      engine-parser.js    Preprocesador + parser (SynCheck de PSeInt)
      engine-eval.js      Evaluador de expresiones (new_evaluar de PSeInt)
      engine-interp.js    Ejecutor de instrucciones (Ejecutar de PSeInt)
      app.js              Lógica de la interfaz
  electron/               Empaquetado Electron
    main.js               Proceso principal (ventana, diálogos .psc)
    preload.js            Puente seguro (window.pseudolab)
    package.json          Configuración + electron-builder (target portable)
    icon.ico              Icono de la aplicación
    dist/                 Salida del build (portable .exe)
  examples/               Ejemplos .psc (probados con el motor)
  test/                   Harness de compatibilidad (suite oficial .psc/.out)
  pseint-src/             Fuentes oficiales de PSeInt (referencia, solo lectura)
```

## Sintaxis soportada (perfil por defecto de PSeInt)

- `Proceso/Algoritmo … FinProceso/FinAlgoritmo`, `Funcion/SubProceso/SubAlgoritmo … FinFuncion/FinSubProceso`
- `Definir x Como Entero/Real/Caracter/Logico` (y alias: `Numero/Numerico/Texto/Cadena`, `x Es Entero`)
- `Dimension v[n,m]`, arreglos base 1, `Para Cada e De v Hacer`
- `Leer`, `Escribir` (+`Imprimir/Mostrar`, `Sin Saltar/Sin Bajar`), `Borrar/Limpiar Pantalla`
- `Esperar N Segundos/Milisegundos`, `Esperar Tecla`
- `Si … Entonces … Sino … FinSi`, `Mientras … Hacer … FinMientras`
- `Repetir … Hasta Que …` y `Repetir … Mientras Que …`
- `Para i<-ini Hasta fin [Con Paso p] Hacer … FinPara` (paso ±1 deducido, `Desde`)
- `Segun … Hacer / opciones / De Otro Modo … FinSegun`
- Asignación `<-` (y `:=`), `//` comentarios, `;` opcional
- Operadores `+ - * / ^ % MOD`, `= <> < > <= >=`, `Y O NO` (`&& || ~`), `!`/`!=`
- Comparaciones numéricas con tolerancia (ε=1e-11) y salida `%.10f` recortada, como PSeInt
- Condiciones coloquiales: `Es Par/Impar/Cero/Positivo/Negativo/Entero/Divisible Por/Multiplo De/Mayor/Menor/Igual/Distinto A/De/Que…`, `No Es …`
- Funciones: `RC/RAIZ ABS LN EXP SEN ASEN COS ACOS TAN ATAN AZAR ALEATORIO TRUNC REDON PI EULER LONGITUD SUBCADENA MAYUSCULAS MINUSCULAS CONCATENAR CONVERTIRANUMERO CONVERTIRATEXTO`
- Subprocesos con `Por Valor/Referencia/Copia` (arreglos siempre por referencia)
- Perfiles de lenguaje (`--base_zero_arrays`, `--force_define_vars`, `--overload_equal`, etc.)

## Compatibilidad verificada

`test/run-all.js` ejecuta la suite oficial de PSeInt (`pseint-src/test/*.psc`,
180 casos con salidas esperadas `.out`):

```
node test/run-all.js
```

Resultado: **179/180**. El único caso divergente es `20120202-2b`
(`--integer_only_switch=1`): además de los cuatro `SynError 203` esperados,
PseudoLab reporta `SynError 100` en las líneas de control `Segun b` (variable
de tipo cadena conocida estáticamente). El código fuente de PSeInt (rama
`master` 2022 y rama `pseint2` 2025) contiene ese chequeo con esa condición;
el `.out` de referencia no se regenera desde 2012 para ese caso. Se mantiene
el comportamiento fiel al código fuente.

## Desarrollo

```bash
# probar el motor contra la suite oficial
node test/run-all.js         # suite completa (un proceso por test)
node test/run-one.js <nombre>   # un solo test
node test/diff-one.js <nombre>  # diff detallado esperado/obtenido

# app de escritorio
cd electron
npm install
npm start          # ejecutar en desarrollo
npm run dist       # genera portable + instalador NSIS en dist/
```

## Notas

- Sin dependencias en tiempo de ejecución para el motor (JS puro, funciona en
  navegador, Electron y Node).
- El intérprete es asíncrono para `Leer`/`Esperar` sin bloquear la interfaz.
- Licencia del código de referencia: ver `pseint-src/license.txt` (GPL).
