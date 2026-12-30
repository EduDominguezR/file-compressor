# Cierre funcional: registro de trabajo

## Preparación

- Proyecto extraído una sola vez del ZIP proporcionado.
- Espacio libre inicial en C: 42 437 558 272 bytes.
- Un único target: `%LOCALAPPDATA%\Temp\opencode\megacompress-target`.
- Compilación con `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`.
- `tests/stress.rs` no se ejecutará. Fixtures temporales y pruebas secuenciales.
- `Cargo.lock` es parte del código reproducible, no un lock temporal que deba borrarse.

## Hallazgos confirmados por lectura

H1/H2: el plan usa tamaño descomprimido como umbral de aviso y la mitad del ZIP
como mínimo. H3: muestra inicial por índice. H4: solo preselección de Rápido al
superar 70 % precomprimido. H5: se descartan archivos adicionales del drop.
H6: factor de hilos 0,7 heurístico. H7: comprobación entre bloques y aviso de
cancelación ya existen; falta latencia medida. H8: no se encontraron `unwrap()`
de producción en src; sí mensajes de E/S poco accionables. H9: pendientes
confirmados en AUDIT.md, no equivalen a pruebas ejecutadas aquí.

## Cambios previstos, antes de implementar

| Problema real | Causa | Solución | Riesgo | Pruebas |
|---|---|---|---|---|
| Muestra sesgada y recomendación incompleta | Primeras entradas y umbral único | Repartir muestra, separar precomprimidos y decidir con estimaciones/coste | Muestra no representa todo el contenido | Distribución, límite de bytes, casos de recomendación |
| Avisos de espacio poco útiles | Cota teórica y mínimo arbitrario | Estimación por modo con margen y reconsulta antes de escribir | Resultado puede superar estimación | Muy comprimido, resultado pequeño, desconocido, casi lleno |
| Drop silencioso | `find_map` | Validar cantidad y archivo, reutilizar errores | Rechazo de selección legítima | Múltiples, carpeta, vacío, ilegible y ZIP |
| Estado de cancelación ambiguo | Progreso sigue actualizándose | Priorizar texto de cancelación y registrar duración | Cancelación durante cierre no inmediata | Ambos modos y limpieza |
| Recursos según RAM total | Presupuesto fijo | Considerar memoria disponible y metadatos | Configuración demasiado conservadora | Presupuesto y ejecución pequeña |
| Acciones de resultado incompletas | Solo carpeta y reinicio | Reutilizar control existente para menú de acciones | Descubribilidad y teclado | Compilación y comprobación manual pendiente |

No se considerará listo para publicar sin evidencias de las comprobaciones finales.

## A. Estado general

**REQUIERE VALIDACIÓN ADICIONAL.** Código compilado y comprobado en Windows con
Rust/Cargo 1.100.0 MSVC. La validación automatizada pasó; falta el recorrido manual
completo de la GUI y los casos grandes que exceden este presupuesto.

## B. Mejoras implementadas

- `src/engine/orchestrator.rs`: muestra de hasta 10 MiB distribuida en 40 regiones
  del índice, estratificada por método original. El mayor archivo elegible de cada
  grupo representa sus bytes; los prefijos reciben cuota proporcional al tamaño
  del grupo. Los formatos precomprimidos se estiman aparte. Recomendación pura,
  análisis anterior reutilizado para espacio cuando coinciden sus metadatos y
  captura de pánico del hilo de análisis.
- `src/fs/space.rs`: estimación por modo con sobrecoste y margen. Bloqueo por
  estimación más margen; zona de aviso hasta estimación +20 % +64 MiB. Sin muestra,
  solo bloquea metadatos +1 MiB y usa `compressed_total` como orientación.
  La referencia teórica descomprimida se conserva, pero no dispara avisos.
- `src/engine/mode.rs`: consulta RAM disponible, presupuesto de hasta la mitad de
  esa RAM menos una reserva de 1024 bytes/entrada, limitado a 1 GiB. Reducción
  de hilos/bloque/nivel hasta el mínimo del motor. Ese mínimo puede superar un
  presupuesto extremadamente pequeño; no se garantiza evitar paginación.
- `src/app_state.rs`, `src/engine/reader_zip.rs`, `src/error.rs`: validación del
  drop y mensajes específicos, detalles de E/S en el log.
- `src/ui/app.rs`: textos pedidos, recomendación, estadísticas aproximadas,
  nombres de original/resultado, acciones en el control existente y estado de
  cancelación prioritario con registro del tiempo de espera.
- `src/verify/archive_check.rs`: cancelación también al visitar entradas sin datos.
- Pruebas en esos módulos, `tests/integration_corrupt.rs` e
  `tests/integration_measurements.rs`.
- Documentación actualizada: `README.md`, `README.en.md`, `AUDIT.md` y este registro.

H8 descartado respecto a `unwrap()` de producción: los encontrados pertenecían
a pruebas. H7 no requería cambiar el codificador: ya comprobaba cancelación entre
bloques; se midió su espera y se mejoró el estado visible.

## C. Usabilidad

Rápido para contenido precomprimido, muestra insuficiente o diferencia pequeña.
Máxima cuando la diferencia estimada supera 10 % y 1 MiB; se favorece Rápido si
Máxima supera dos horas estimadas con un solo hilo. Son criterios de decisión,
no porcentajes prometidos. El usuario puede cambiar el modo.

Se rechazan explícitamente varios archivos y drops durante una operación activa.
Carpeta, archivo vacío, inexistente, bloqueado o no-ZIP tienen mensajes diferentes.
Un ZIP válido vacío no se confunde con un archivo de 0 bytes.

«Abrir carpeta» conserva su clic habitual. Su menú contextual permite abrir el
resultado y copiar la ruta. Atajos: Ctrl+Mayús+O y Ctrl+Mayús+C. Las acciones nuevas
requieren comprobación manual de asociaciones, portapapeles y teclado en el equipo.

## D. Pruebas

### Automatizadas ejecutadas

Línea base: `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`,
56 pruebas de biblioteca, 2 del binario y 40 de integración: **98 aprobadas**.

Final: formato y Clippy correctos; **111 aprobadas, 0 fallidas, 3 ignoradas**:

| Grupo | Aprobadas |
|---|---:|
| Biblioteca | 65 |
| Binario UI | 2 |
| Cancelación | 2 |
| Corrupción/selección | 8 |
| Roundtrip | 2 |
| Integridad | 8 |
| Mediciones: cancelación | 2 |
| Seguridad | 10 |
| ZIP pequeños/muchas entradas | 7 |
| Estabilidad | 4 |
| ZIP64 sintético | 1 |

Ignoradas por defecto: helper de estabilidad y dos mediciones. El helper lo
invoca la prueba de muerte del proceso. Las dos mediciones se ejecutaron aparte
en release y pasaron. Las cancelaciones también se midieron en release.

Comando de integración utilizado, junto a `--lib --bin megacompress`:

```powershell
cargo test --locked --lib --bin megacompress `
  --test integration_cancel --test integration_corrupt `
  --test integration_fast_roundtrip --test integration_integrity `
  --test integration_security --test integration_small `
  --test integration_stability --test integration_zip64 `
  --test integration_measurements -- --test-threads=1
```

No se ejecutó `tests/stress.rs`. Las pruebas se ejecutaron secuencialmente con
fixtures en `tempfile::tempdir()`, por debajo de 300 MB simultáneos.

### Manual / pendiente

- Ejecutado por automatización de Windows: lanzamiento del `.exe`, ventana
  titulada MegaCompress, respuesta del proceso, dimensiones 1014×718 y cierre.
- No se presenta la captura de esta sesión como evidencia: el primer intento
  no capturó una ventana renderizada y el segundo capturó la ventana superpuesta.
  Ambos archivos temporales se eliminaron con el target.
- Pendientes: recorrido humano completo, drag/drop real, menú de resultado,
  portapapeles, asociaciones de archivos, teclado y múltiples anchos/DPI.
- Permiso denegado: clasificación sintética ejecutada; ACL Windows real pendiente.
  Archivo bloqueado: handle exclusivo Windows real, prueba aprobada.
- ZIP64: cabeceras sintéticas comprobadas; >4 GiB real pendiente.
- Disco lleno: clasificación por código y espacio insuficiente simulado comprobados;
  volumen lleno real no probado.

## E. Rendimiento medido

Fixture sintético: 16 entradas, CSV y ruido con extensión JPG; ZIP Stored de
16 301 382 bytes, 16 299 728 bytes descomprimidos. Se valida extracción e igualdad
de bytes y se comprueba el original intacto.

| Medida | Rápido | Máxima |
|---|---:|---:|
| Análisis | 4,157880 s | 4,122074 s |
| Operación, incluida verificación/publicación | 0,066268 s | 5,705993 s |
| Salida | 8 477 802 B | 8 425 866 B |
| Estimación de datos antes del sobrecoste | 8 472 337 B | 8 421 567 B |
| PeakWorkingSet observado | 126 488 576 B | 189 202 432 B |
| CPU acumulada en última muestra | 4,28125 s | 9,875 s |
| Tiempo total del proceso | 4,562991 s | 9,994974 s |

Medición externa con `System.Diagnostics.Process`, consulta cada 20 ms del
contador Windows `PeakWorkingSet64`. Incluye preparación de fixture, análisis,
operación y comprobación; no es RSS aislado del motor ni de la GUI. La CPU es
la última muestra anterior a la salida, no el consumo final exacto.

Cancelación release: **0,001108 s Rápido**, **3,366066 s Máxima**. Para Máxima
se solicitaron 20 ms después del aviso de último bloque, con 12 MiB de ruido.
La prueba confirma cancelación, original intacto y ausencia de temporales.
No son límites máximos; un bloque mayor puede tardar más.

No hay medición anterior del análisis con el mismo fixture. No se atribuye
mejora de rendimiento al cambio de muestreo. La estimación temporal conserva
el factor heurístico 0,7, expresamente no calibrado.

Binario anterior: 8 526 104 bytes. Actual: **6 955 520 bytes**, diferencia
−1 570 584 bytes. Cambió el toolchain GNU a MSVC, por lo que no se atribuye toda
la diferencia al código. SHA-256:

`A303DE8FFB8C75646FB8D65177A974CA2BBE2D653EFF14D2670A47309847858A`

Firma comprobada con `Get-AuthenticodeSignature`: **NotSigned**.

## F. Seguridad y fiabilidad

Pruebas aprobadas para integridad completa en ambos formatos, original intacto,
rutas peligrosas, duplicados/colisiones/NFC, symlinks omitidos, cifrado y métodos
no compatibles, límites anti-bomba, ausencia de sobrescritura y recuperación
de lock tras matar un proceso. Se preservaron los motores y la publicación.
No se cambió ni se intentó descifrar contenido protegido.

Limitaciones: nombres muy largos y cientos de miles de entradas reales no se
midieron; las estimaciones de RAM no cubren todas las asignaciones. Una muestra
de prefijos no garantiza la distribución interna de un archivo grande. Los
metadatos coincidentes del análisis no son una identificación criptográfica
del origen; solo permiten reutilizar una orientación de espacio. La compresión
vuelve a inspeccionar y verificar el ZIP.

## G. Diseño

Se mantuvieron paneles, controles existentes, colores, estilos, márgenes y
tipografía. `theme.rs` y `widgets.rs` son idénticos por SHA-256 al adjunto.
La excepción funcional explícita es el menú contextual del control existente
«Abrir carpeta», con dos acciones solicitadas. Se cambiaron textos y datos,
que pueden ocupar más líneas; su ajuste a todos los anchos/DPI está pendiente.

Comprobación de entrega UI: compilación y arranque aprobados; implementación de
acciones revisada por código; recorrido interactivo y validación visual completa
pendientes. No se declara aprobación visual ni aptitud para publicación.

## H. Almacenamiento

- Inicial: **42 437 558 272 bytes libres** (39,52 GiB).
- Antes de limpiar: 39 975 776 256 bytes libres.
- `cargo clean`: **5789 archivos, 2,1 GiB** reportados por Cargo.
- Target lógico antes de limpiar: 2 215 524 046 bytes.
- Aumento observado de espacio libre por limpieza: **2 181 169 152 bytes** (2,03 GiB).
- Después: **42 156 945 408 bytes libres** (39,26 GiB).
- Directorio target ausente, comprobado. No `.tmp`, logs, ZIP ni locks operativos
  sueltos en el proyecto. Se conservó `Cargo.lock` para reproducibilidad.
- Las dependencias descargadas permanecen en la caché compartida de Cargo; no se
  borraron cachés de otros proyectos. El espacio libre inicial/final también
  refleja esa caché, OneDrive y otras actividades del sistema.

## I. Decisión

**REQUIERE VALIDACIÓN ADICIONAL**, por los pendientes manuales y de escala
enumerados arriba. No se detectaron fallos en las pruebas automatizadas ejecutadas.
El código, ejecutable actualizado y documentación quedan en la carpeta MegaCompress.
