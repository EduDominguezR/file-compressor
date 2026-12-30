# MegaCompress

**Español** | [English](README.en.md)

![Rust](https://img.shields.io/badge/rust-1.89%2B-orange)
![License](https://img.shields.io/badge/license-MIT-blue)

Reempaqueta un ZIP grande en un contenedor más eficiente. Una pantalla, modo oscuro:
**seleccionar ZIP → elegir modo → COMPRIMIR**.

| Modo | Algoritmo | Salida |
|---|---|---|
| **Rápido** | Zstandard multihilo (`zstdmt`, checksum por frame) | `.tar.zst` |
| **Máxima** | LZMA2 sólido (`sevenz-rust2`, Rust puro) | `.7z` |

El resultado **no es un `.zip`**. El ZIP original se abre en solo lectura y **nunca se modifica
ni se elimina**. **No se garantiza reducción**. La muestra repartida por tamaño y método original
orienta la recomendación: Rápido si predominan formatos ya comprimidos o la ventaja es pequeña;
Máxima si la muestra indica una diferencia clara. Siempre puedes cambiar el modo.

![Interfaz de MegaCompress](docs/ui-window.png)

## Índice

- [Estado](#estado)
- [Descargar y compilar](#descargar-y-compilar)
- [Requisitos](#requisitos)
- [Cómo funciona](#cómo-funciona)
- [Seguridad](#seguridad)
- [Pruebas](#pruebas)
- [Limitaciones conocidas](#limitaciones-conocidas)
- [Estructura del proyecto](#estructura-del-proyecto)
- [Mediciones manuales](#mediciones-manuales)
- [Licencia](#licencia)

## Estado

Compilado y probado en **Windows 11** con `rustc`/`cargo` **1.100.0** (`x86_64-pc-windows-msvc`).
Estado: **REQUIERE VALIDACIÓN ADICIONAL**, principalmente interacción visual/DPI y casos grandes.

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| Unitarias y 9 suites de integración explícitas, secuenciales | **111 pasan, 0 fallan, 3 ignoradas** |
| Dos mediciones release explícitas | **2 pasan** |
| `cargo clippy --locked --all-targets -- -D warnings` | OK |
| `cargo build --locked --release` | OK |

El ejecutable está en `dist/MegaCompress.exe`. Se comprobó su arranque y respuesta en una ventana
de 1014×718. `docs/ui-window.png` es la captura histórica, no evidencia visual de este cierre.
No se completó el recorrido manual de controles.

Lo que **no** está probado: ZIPs reales de decenas de GB, disco lleno real, ZIP64 >4 GiB,
Linux/macOS. Se midió PeakWorkingSet de procesos de prueba con un ZIP sintético moderado;
no es una medición aislada de la GUI. Los números de RAM de `mode.rs` y los tamaños/tiempos
«estimados» de la UI siguen siendo estimaciones. El detalle honesto está en [`AUDIT.md`](AUDIT.md).

## Descargar y compilar

Binario incluido en el repositorio:

- [`dist/MegaCompress.exe`](dist/MegaCompress.exe): 6 955 520 bytes
- SHA-256: `A303DE8FFB8C75646FB8D65177A974CA2BBE2D653EFF14D2670A47309847858A`
- Compilación MSVC; no se auditó la lista de DLLs en este cierre.
- **No está firmado digitalmente**: Windows SmartScreen puede mostrar un aviso.

Para compilarlo tú mismo:

```powershell
$env:CARGO_INCREMENTAL = "0"
$env:CARGO_PROFILE_DEV_DEBUG = "0"
cargo fmt --check
cargo test --locked --lib -- --test-threads=1
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
# Copiar primero el ejecutable a dist; después: cargo clean
```

Para todas las suites concretas y mediciones, consulta `docs/CLOSING.md`.
No ejecutes estrés en equipos con poco almacenamiento.

El binario queda en `target/release/` (`megacompress.exe` en Windows).

## Requisitos

- **Rust ≥ 1.89** (`rustup`): se usa `std::fs::File::try_lock` para el bloqueo de temporales.
- **Windows:** toolchain MSVC (Visual Studio Build Tools, carga «Desarrollo para el escritorio
  con C++») o GNU. Esta entrega se compiló con `x86_64-pc-windows-msvc`. `zstd` y `bzip2`
  compilan C; `sevenz-rust2` no necesita C.
- **Linux:** compilador C, `pkg-config` y, para el diálogo de archivos, GTK3
  (`libgtk-3-dev` en Debian/Ubuntu), más las librerías habituales de eframe (X11/Wayland, OpenGL).
  **No probado en esta entrega.**
- **macOS:** Xcode Command Line Tools. **No probado en esta entrega.**
- Tipografía: se carga una fuente del sistema (Segoe UI en Windows) al arrancar; si no existe,
  se usa la de egui.

## Cómo funciona

```text
lector ZIP (1 hilo) → CheckedReader (CRC32, tamaño, cancelación, progreso)
                    → Sink → cierre → verificación integral → publicación
```

- **Interfaz:** barra lateral (origen, destino, modo, COMPRIMIR/CANCELAR) y área principal
  (estadísticas, progreso en tres etapas, consola). Arrastrar y soltar un ZIP funciona en toda
  la ventana. Varios archivos, una carpeta, archivo vacío o inaccesible producen avisos específicos.
- **Resultado:** clic derecho sobre «Abrir carpeta» permite abrir el resultado o copiar su ruta.
  También funcionan `Ctrl+Mayús+O` y `Ctrl+Mayús+C` cuando hay un resultado.
- **Rápido:** TAR en streaming → `zstd::Encoder` (nivel y workers según RAM/núcleos).
- **Máxima:** las entradas pequeñas se agrupan en bloques sólidos LZMA2 (64/128/256 MB según RAM);
  una entrada mayor que el bloque se transmite en streaming como bloque propio.
- **Archivos de 0 bytes:** se registran sin stream en 7z (`has_stream = false`, `size = 0`) y se
  verifican aparte. Probado con dos archivos vacíos rodeando a uno con contenido.
- **Verificación (ambos modos, siempre, antes de publicar):** se descomprime todo el resultado y se
  compara el CRC32 y el tamaño de cada archivo con los del **ZIP original**. Si hay una discrepancia,
  no se publica nada.
- **Progreso:** 0–80 % compresión (bytes descomprimidos entregados al Sink); durante la finalización
  la barra queda en 80 % y se muestra el paso real (sin porcentaje inventado); 90–99,5 % verificación;
  el 100 % solo aparece cuando el resultado ya está publicado.
- **Espacio:** estimación por modalidad más metadatos y margen, sin contar dos veces el temporal.
  Sin muestra, el tamaño comprimido original orienta y solo bloquea el mínimo de metadatos.
  Se vuelve a consultar al comenzar; un disco lleno a mitad de proceso se detecta por **código de
  error del sistema** (no por texto), se detiene todo y se borra el temporal (original intacto).
- **Temporales:** cada operación crea `*.megacompress.lock` (bloqueado por el SO) y
  `*.megacompress.tmp`. Dos instancias no se pisan; la limpieza nunca borra un temporal activo y
  recupera los de procesos muertos.
- **Publicación:** nombre final reservado con `create_new`; nunca sobrescribe. Si el nombre existe,
  se usa `archivo (1).ext`, `archivo (2).ext`, etc.
- **Pánico del motor:** se captura y se convierte en un error visible en la UI; la interfaz no se
  queda esperando.
- **Log técnico:** `%APPDATA%\MegaCompress\logs\megacompress.log` en Windows;
  `~/.local/share/MegaCompress/logs/` en Linux/macOS.

## Seguridad

- Rechaza `..`, rutas absolutas/UNC, unidades, `:` (ADS), nombres terminados en `.` o espacio,
  caracteres inválidos (`<>"|?*` y controles) y nombres reservados de Windows (`CON`, `NUL`,
  `COM1`…, `LPT9`, `CONIN$`, `CONOUT$`) con o sin extensión.
- Rechaza **duplicados reales**, incluidos los que el crate `zip` colapsaría: se lee el directorio
  central en bruto antes de abrir el ZIP con el crate.
- Rechaza colisiones de mayúsculas/minúsculas, `a//b` frente a `a/b` y colisiones tras normalizar
  a **NFC**.
- **Symlinks:** se detectan por el modo Unix `0o120000`, **no se reproducen** (su destino podría
  escapar del árbol), se cuentan y la UI avisa antes y después. No se rechaza el ZIP completo para
  no bloquear archivos legítimos.
- Rechaza cifrado, multivolumen y métodos Deflate64/LZMA/PPMd/XZ.
- **Anti ZIP bomb:** por defecto 100 GiB descomprimidos, ratio 1000:1 y 1 000 000 de entradas.
  Ajustable con `MEGACOMPRESS_MAX_UNCOMPRESSED_GB`, `MEGACOMPRESS_MAX_RATIO`,
  `MEGACOMPRESS_MAX_ENTRIES` y `MEGACOMPRESS_RATIO_MIN_MB`.
- El ZIP original se abre con `File::open` (solo lectura) y nunca se borra.

## Pruebas

Suites explícitas de este cierre: **111 pasan, 0 fallan, 3 ignoradas** (helper de estabilidad
y dos mediciones). Las dos mediciones se ejecutaron aparte en release y pasaron.
Las seis pruebas de estrés no se ejecutaron.

| Grupo | Dónde | Cómo |
|---|---|---|
| Unitarias | `src/**` (`#[cfg(test)]`) | `cargo test --lib` |
| Integración | `tests/integration_*.rs` (seguridad, integridad, estabilidad, cancelación, corrupción, ida y vuelta rápida, Zip64 forzado) | `cargo test` |
| Estrés | `tests/stress.rs` (`#[ignore]`: ZIP de 1/5/10/20 GB, 1 fichero enorme, 900 000 entradas, Zip64 real >4 GiB, disco lleno real) | `cargo test --release --test stress -- --ignored --nocapture --test-threads=1` (ver cabecera del archivo) |
| Manuales | tabla siguiente, con ZIP reales | a mano |

`cargo test` normal **no** genera decenas de GB. Las pruebas de estrés solo imprimen tiempos; no
afirman rendimiento.

Notas:

- Las «imágenes» de los fixtures son ruido sintético.
- Zip64 en `integration_zip64.rs` solo fuerza cabeceras Zip64 en archivos pequeños; lo real >4 GiB
  es `stress_real_zip64_over_4gib`.
- La prueba de cierre inesperado lanza un proceso hijo real y lo mata.
- La prueba de ida y vuelta rápida comprime un ZIP pequeño, extrae el `.tar.zst`, compara bytes y
  CRC32, y comprueba que el ZIP original no cambió y que no quedan temporales.

## Limitaciones conocidas

- Los enlaces simbólicos del ZIP **se omiten** (y se avisa).
- La verificación integral añade una pasada de descompresión del resultado (en 7z, lenta como LZMA2;
  sin medir).
- ZIP legítimos con `:`, `?`, `*`… o nombres con punto final se rechazan por seguridad.
- Archivos enormes casi vacíos (≈1000:1) chocan con el límite anti-bomba por defecto (configurable).
- La hora DOS del ZIP se interpreta como UTC.
- En **Máxima**, la compresión sólida es **por bloque** (hasta `block_bytes`); una entrada mayor que
  el bloque se transmite como su propio bloque. `sevenz-rust2` no ofrece sólido de archivo completo
  en streaming. La alternativa para eso sería `.tar.xz` con un codificador xz en streaming (no
  implementada).
- En **Máxima**, un bloque ya enviado al codificador no se puede interrumpir: cancelar puede tardar
  hasta lo que tarde ese bloque.
- Un ZIP con millones de entradas guarda en RAM el mapa de CRCs esperados para verificar.
- El log no rota.
- La estimación de tiempo de Máxima es una muestra de ~10 MB × factor de hilos **heurístico**.
- PeakWorkingSet medido: 120,63 MiB Rápido y 180,44 MiB Máxima, incluyendo fixture, análisis
  y comprobación del resultado en procesos de prueba. No representa el pico con ZIPs grandes.
- El presupuesto usa RAM disponible y una reserva orientativa por entradas; no garantiza memoria
  suficiente si otros procesos la consumen ni acota nombres arbitrariamente largos.
- La muestra usa prefijos de entradas repartidas, no el interior completo de archivos gigantes.
  Si no alcanza 512 KiB, se omite la extrapolación. El análisis anterior no se cronometró con
  el mismo fixture; no se afirma una mejora de velocidad.
- El `.exe` no está firmado digitalmente.

## Estructura del proyecto

```text
src/
  engine/      pipeline, lector ZIP, sinks .tar.zst/.7z, orquestador, progreso
  fs/          rutas seguras, publicación atómica, espacio libre
  ui/          interfaz eframe/egui
  verify/      CRC32, verificación de .tar.zst y .7z
  app_state.rs, error.rs, logging.rs, main.rs
tests/         integration_*.rs y stress.rs
docs/          captura de la interfaz
dist/          MegaCompress.exe
```

## Mediciones manuales

**Sin datos todavía**; rellenar al medir con ZIPs reales:

| Tamaño ZIP | Modo | Tiempo | RAM máx. | Resultado | Reducción |
|---|---|---|---|---|---|
| 1 GB | Rápido | — | — | — | — |
| 1 GB | Máxima | — | — | — | — |
| 5 GB | Rápido | — | — | — | — |
| 5 GB | Máxima | — | — | — | — |
| 10 GB | Rápido | — | — | — | — |
| 10 GB | Máxima | — | — | — | — |
| 20 GB | Rápido | — | — | — | — |
| 20 GB | Máxima | — | — | — | — |

## Licencia

MIT. Consulta el archivo de licencia del repositorio.
