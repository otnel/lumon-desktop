# Informe de rendimiento, capacidad e inyección de fallos — LUMON Desktop 0.3.0

**Fecha: 27 de diciembre de 2026**

Este informe reúne todo lo investigado y medido sobre LUMON Desktop 0.3.0 y su
Fleet Node local: arranque, RAM, CPU, instaladores, capacidad de couriers,
límites de pedidos concurrentes, benchmarks añadidos e inyección de fallos con
invariantes verificadas.

Todo lo que aparece como medido se ejecutó sobre el binario release de la
versión 0.3.0 en el equipo de abajo. Los puntos que no se pudieron medir con
este repositorio se marcan explícitamente como fuera de alcance o como gap.

## 1. Equipo, build y artefactos

| | |
|---|---|
| Equipo | AMD Ryzen 7 5700X (8 núcleos / 16 hilos), 16 GB RAM, SSD, 1920×1080 |
| GPU | NVIDIA GeForce RTX 3060, driver 32.0.16.1088 |
| Sistema | Windows 11 Pro 10.0.26300 (build 26300) |
| Build | LUMON Desktop `0.3.0`, commit `d23f956`, release `--locked --features bundled-sidecar` |
| Cliente de benchmark | Node.js 24.22.1 |
| `lumon-desktop.exe` | 79.926.784 B (76,22 MiB), SHA-256 `fa27252ab947e16e497b57990404fc3c5677e9f605b0a39e3f488f9f8b9a87e0` |
| `fleet-node.exe` | 12.669.440 B (12,08 MiB), SHA-256 `680269ab0fc238b044dc0307219d80b35b5de06597c9340ab960afc32c640dd3` |
| `lumon-runtime.exe` | 61.953.536 B (59,08 MiB) |
| `lumon-shell.exe` | 45.377.536 B (43,27 MiB) |

Para las pruebas de CPU/RAM del escritorio se usó una copia del binario release
renombrada a `lumon-perf.exe`, con SHA-256 idéntico al binario publicado, para
evitar colisiones con la instancia de depuración del entorno de trabajo.

El equipo estaba compartido con otras aplicaciones de escritorio durante las
mediciones, por lo que los valores de CPU se reportan como rango observado y no
como una cifra aislada de laboratorio.

## 2. Rendimiento del escritorio

### 2.1 Arranque

Tiempo desde la creación del proceso hasta que Rune marca la ventana como lista
(primer cuadro completado y `on_ready`), leído de la señal de disponibilidad
interna de Rune (`RUNE_READY_DIR`). La ventana se lleva a primer plano al
aparecer, como en un lanzamiento normal desde Inicio.

| Escenario | Mediana | Rango | Muestras |
|---|---:|---:|---:|
| Primer arranque, perfil nuevo (sin preferencias ni caché) | 0,32 s | 0,30–0,37 s | 8 |
| Arranque posterior, con sesión y catálogo en caché | 0,32 s | 0,31–0,33 s | 8 |
| Primera ejecución en frío tras compilar (sin caché de disco) | 1,04 s | — | 1 |

El arranque es estable en torno a **0,32 s**. La pantalla inicial no bloquea el
primer cuadro esperando la red: catálogo y medios se revalidan en segundo
plano. El arranque en caliente del perfil nuevo y del perfil con caché es
prácticamente el mismo.

### 2.2 Memoria y CPU en reposo

Perfil de usuario con sesión guardada, catálogo y medios en caché; 20 s de
estabilización y muestreo cada 250 ms. Memoria = *working set* del proceso.

| Estado | Memoria residente | CPU |
|---|---:|---|
| Pantalla de bienvenida visible (animaciones ambientales) | ≈ 215 MiB | ≈ 6–11 % de un núcleo lógico (≈ 0,4–0,7 % del total de 16 hilos) |
| Inicio de Cliente en primer plano (estático) | ≈ 207–216 MiB | ≈ 0 % (sin cuadros que dibujar; 0,0–1,3 % de un núcleo en muestras aisladas) |
| Pico durante la sesión (carga inicial de medios y catálogo) | 275–290 MiB | — |
| Memoria privada (commit) en uso activo | 218–228 MiB | — |
| Fondo / sin foco (tope de 15 fps de Rune) | ≈ 160 MiB tras liberar cachés | ≈ 2 % de un núcleo lógico (≈ 0,13 % del total) |

Notas:

- La pantalla de bienvenida anima partículas y fondos de forma continua; en
  condiciones limpias se estabilizó en ≈ 10,8 % de un núcleo lógico (≈ 0,68 %
  del total). En muestras con foco intermitente bajó hasta ≈ 5,5–6,4 %; el
  rango refleja esa variabilidad del entorno compartido.
- El Inicio de Cliente es estático y no repinta cuadros cuando no hay cambios:
  el consumo dominante medido es 0 %.
- Rune devuelve cachés de pintura y texturas no visibles cuando la ventana no
  se muestra o pasa a segundo plano; de ahí la caída de ~215 MiB a ~160 MiB.
- El pico de 275–290 MiB ocurre durante la carga inicial de imágenes y medios,
  no en régimen estable.

### 2.3 Instaladores

Compilados desde los binarios 0.3.0 con **Inno Setup 6.4.3** (edición personal)
e **WiX 5.0.2** (MSI administrado).

| Instalador | Tamaño | SHA-256 |
|---|---:|---|
| `Lumon-Setup-x64.exe` (personal, Inno Setup) | 27.748.571 B (26,46 MiB) | `f7ecc7db72c641b24f8d72636fbf064466dfc6fc6cf6413baf7f02c9d0f34f22` |
| `Lumon-x64.msi` (administrado, WiX) | 31.055.872 B (29,62 MiB) | `91cc8276dbba2494ae2c7176d08b138dc77dd7f29e5015434be65e86ab213e62` |

| Concepto | Valor |
|---|---:|
| Carga útil instalada (escritorio + sidecar + legales) | 92,69 MB |
| Compresión de `Lumon-Setup-x64.exe` | 70,1 % |
| Compresión de `Lumon-x64.msi` | 66,5 % |
| Huella en disco, edición personal\* | ≈ 172,6 MB |
| Huella en disco, edición administrada | ≈ 92,7 MB |
| Tiempo de compilación (Inno Setup / WiX) | 12,5 s / 17,7 s |

\* La edición personal copia `lumon-desktop.exe` en la raíz de instalación y en
`versions\0.3.0` para el actualizador, además de `fleet-node.exe` y los
documentos legales. El Setup no empaqueta `lumon-runtime.exe` ni
`lumon-shell.exe`; son artefactos separados de la release.

> **Aviso de build:** `resources/windows/setup.iss` usa
> `WizardStyle=modern dynamic`, que Inno Setup 6.4.3 rechaza
> (`Value of [Setup] section directive "WizardStyle" is invalid`). Para esta
> medición se compiló con una copia del script usando `WizardStyle=modern`.
> Antes de publicar el instalador en CI hay que corregir esa directiva o subir
> la versión fijada de Inno Setup.

## 3. Capacidad del Fleet Node: couriers y escrituras

### 3.1 Qué se midió y qué significa

LUMON Desktop es un cliente: no tiene un límite fijo de couriers. El límite
práctico está en el `fleet-node` local (Axum + SQLite en WAL + WebSocket admin)
y después en el renderizado del mapa y roster del escritorio.

Se arrancó el `fleet-node.exe` real con una base SQLite temporal en loopback,
transporte `direct` (sin OpenTunnel/TLS), y se simularon couriers reales con
credenciales ES256 firmadas y DPoP por petición. Para cada N se midió:

- registro completo (invitación → join → sesión → turno activo);
- `GET /fleet/v1/admin/couriers` (roster);
- snapshot inicial y latencia de deltas del WebSocket `/fleet/v1/admin/live`;
- ráfaga de 3 rondas donde **todos** los N couriers envían un lote de
  ubicación por ronda (cadencia realista de 5 s);
- saturación en lazo cerrado con 64 clientes concurrentes durante 5 s;
- RSS del proceso `fleet-node`.

### 3.2 Resultados

Todos los escenarios terminaron con **0 errores HTTP**.

| Couriers activos | Registro | Roster p50 / tamaño | Snapshot WS / tamaño | Delta WS p95 | Ráfaga (3 rondas) | Saturación 64 clientes | RSS nodo |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 100 | 0,28 s | 4,9 ms / 72 KB | 6,0 ms / 72 KB | 1,1 ms | 300 req en 0,21 s (0,07 s/ronda); p95 60 ms | 1499 req/s; p95 82 ms | 17,5 MB |
| 500 | 0,88 s | 23,8 ms / 381 KB | 26,1 ms / 381 KB | 1,3 ms | 1500 req en 1,43 s (0,48 s/ronda); p95 458 ms | 1292 req/s; p95 93 ms | 25,1 MB |
| 1000 | 1,19 s | 52,5 ms / 825 KB | 52,6 ms / 825 KB | 1,7 ms | 3000 req en 3,40 s (1,13 s/ronda); p95 1280 ms | 1219 req/s; p95 95 ms | 27,1 MB |
| 2000 | 4,79 s | 92,5 ms / 1,44 MB | 117 ms / 1,44 MB | 12,2 ms | 6000 req en 5,65 s (1,88 s/ronda); p95 1749 ms | 1296 req/s; p95 90 ms | 23,9 MB |
| 3000 | 2,70 s\* | 150 ms / 2,58 MB | 171 ms / 2,58 MB | 16,1 ms | 9000 req en 9,96 s (3,32 s/ronda); p95 3344 ms | 1169 req/s; p95 98 ms | 30,7 MB |

\* En la corrida de 2000→3000, los 3000 couriers totales se registraron en dos
tramos: 2000 en 4,79 s y los 1000 restantes en 2,70 s.

Interpretación:

- **1000 couriers activos por Fleet Node local: cómodo.** Snapshot de 825 KB en
  52,6 ms, delta p95 de 1,7 ms y amplio margen de escritura para cadencia de
  5 s (200 req/s necesarios frente a ~1200–1500 req/s de saturación).
- **3000 couriers: validado en estrés en loopback.** 0 errores, una ronda
  completa de los 3000 couriers tarda 3,32 s (< 5 s), saturación estable de
  ~1169 req/s. Pero el snapshot ya pesa 2,58 MB y tarda 171 ms, y el roster
  2,58 MB / 150 ms.
- La saturación de escritura ronda **1170–1500 req/s** en este equipo. En
  teoría, a 5 s por courier eso daría ~5850–7500 couriers suaves por nodo,
  pero **no se debe tomar como capacidad soportada** sin probar antes el
  renderizado del escritorio y el túnel real.
- El cuello de botella visible no es SQLite a estos niveles: el nodo usó
  ~31 MB de RSS con 3000 couriers. El coste grande está en el tamaño del
  roster/snapshot y en el render del escritorio (ver §5).

### 3.3 Pedidos concurrentes: sin cifra honesta en este repositorio

**No hay una medición válida de pedidos concurrentes con este repositorio** y no
se debe inventar una:

- `fleet-node` no tiene endpoints de pedidos, ofertas, entregas, ETA ni
  matching; solo couriers, sesiones, turnos, ubicaciones, incidentes, perfiles,
  auditoría y outbox de reportes hacia Core.
- El escritorio no persiste pedidos en servidor: el checkout/pedidos local es
  de sesión hasta que se conecten las APIs de Core.
- LUMON Core, D1 y push no están en este repo. D1 es SQLite de un solo
  escritor; su throughput y latencia bajo concurrencia alta requieren una
  prueba de carga propia contra Core/D1.
- La latencia de push (~60 s p90) y la efectividad de ofertas son del plano
  Core/móvil, no del Fleet Node local.

Para obtener ese número hace falta un benchmark de Core/D1 con: creación
concurrente de pedidos con clave de idempotencia, reclamación atómica de oferta
(una sola vez), reintentos de red, lecturas de ETA con datos históricos y
medición de conflictos/duplicados. Ese trabajo queda fuera de este repo y de
este informe.

## 4. Benchmarks y pruebas añadidos al repositorio

### 4.1 Script de capacidad

`scripts/fleet_capacity_bench.mjs` (Node 24, sin dependencias npm) arranca el
`fleet-node` real con SQLite temporal, genera claves efímeras, crea couriers
con credenciales ES256/DPoP y mide registro, roster, snapshot WS, delta WS,
ráfagas y saturación. Guarda un JSON con percentiles, tasas, errores, tamaño de
snapshot, RSS, tamaño de BD y métricas del servidor.

```powershell
node scripts/fleet_capacity_bench.mjs `
  --bin target/release/fleet-node.exe `
  --couriers 100,500,1000 --rounds 3 --concurrency 64 --seconds 5 `
  --out fleet-bench.json
```

Documentado en `scripts/README.md`.

### 4.2 Pruebas de inyección de fallos

Añadidas en `fleet/crates/fleet-node/tests/fault_injection.rs` y en
`fleet/crates/fleet-node/src/server.rs` (módulo `tests`). La suite completa
`cargo test --locked -p fleet-node` pasa: **35 pruebas, 0 fallos**.

| Fallo inyectado | Prueba / cobertura | Invariante verificada | Estado |
|---|---|---|---|
| **Core 5xx** | Nueva `server::tests::core_5xx_retries_same_outbox_event_ids_until_acknowledged` | Un 5xx no borra filas del outbox; el reintento reenvía los mismos IDs estables; solo el 200 hace acknowledge y limpia; sin pérdida ni IDs nuevos | ✅ |
| **Túnel caído** | Sin prueba E2E de OpenTunnel (requiere túnel/proxy externo). Sí hay pruebas de estados honestos del escritorio y `DirectTransport` sigue sirviendo en local | El desktop marca Reconectando/Sin señal y nunca presenta GPS viejo como vivo; el nodo no depende del túnel para servir en local | ⚠️ Gap: falta proxy/transporte inyectable |
| **Push caído** | Fuera de este repo (Core/móvil). El p90 ~60 s no se puede medir aquí | Debe probarse en Core/push; el Fleet Node no envía push | ❌ Fuera de alcance |
| **PC dormida** | Existente `sqlite_persistence_schema_and_restart` + pruebas de reconexión/estado del desktop + nueva prueba de reintento offline | WAL preserva sesiones, turno activo, última ubicación, incidentes y outbox; BD de otro tenant falla cerrado; tras despertar el móvil reintenta sin duplicar | ✅ (falta E2E WS tras reinicio) |
| **Oferta reclamada dos veces** | No hay endpoints de ofertas/pedidos en este repo. Primitivas análogas cubiertas: invite de un solo uso, join idempotente, `dpop_replay`, `idempotency_conflict` 409 y lote duplicado con ACK duplicado | Una sola aplicación; reintento idempotente; conflicto si cambia el payload | ⚠️ Gap real en Core/D1 |
| **Reloj desfasado** | Nueva `clock_skew_boundary_accepts_within_60s_and_rejects_beyond_without_consuming_invite` | ±60 s aceptado; >60 s rechazado (`invalid_iat`, `token_not_yet_valid`, `token_expired`, `dpop_iat_invalid`); un intento rechazado no consume la invitación | ✅ |
| **Reintento offline del móvil** | Nueva `offline_mobile_retry_after_session_renewal_is_idempotent` | Tras renovar sesión y reenviar el mismo lote: ACK duplicado, sin duplicar última ubicación, trail ni eventos `location.updated` | ✅ |

Cobertura existente relevante que ya estaba en el repo y se ejecutó en verde:
join idempotente e invitación de un solo uso, replay DPoP, conflictos de
idempotencia, límites y validación de lotes de ubicación, trayectoria de 10
minutos, revocación de courier, persistencia SQLite tras reinicio, límite de
conexiones WS, origen en WS y rechazo de tokens en URL.

### 4.3 Gaps de inyección de fallos

- **Túnel caído:** falta prueba de integración con un proxy/transporte falso
  que corte la conexión y verifique reconexión, `resync` por snapshot y que el
  listener local sigue respondiendo.
- **PC dormida / E2E WS:** las mitades están cubiertas por separado
  (persistencia SQLite y snapshot WS), pero falta un test que reinicie el nodo
  con un cliente WS conectado y verifique reconexión + snapshot consistente.
- **Push caído:** fuera de este repo; debe probarse en Core/móvil.
- **Oferta reclamada dos veces:** fuera de este repo; requiere una restricción
  única/transacción en Core/D1 y un test de doble reclamación concurrente.

## 5. Hallazgos y mejoras recomendadas

1. **Mapa del escritorio O(N) por cuadro:** `src/agency.rs::node_fleet_map()`
   crea un marcador/etiqueta por cada courier de `s.fleet.couriers`; con miles
   de couriers esto será el primer cuello de botella de UI. Añadir clustering,
   culling por viewport y limite de etiquetas; medir frame time con 1000–3000
   couriers.
2. **Selector de couriers O(N):** `node_courier_picker()` construye opciones
   para todos los couriers en cada render. Virtualizar o filtrar bajo demanda.
3. **Roster/snapshot pesados:** `GET /fleet/v1/admin/couriers` devuelve
   `CourierSummary` completo (devices, sessions, etc.). A 3000 couriers son
   2,58 MB y 150 ms en HTTP; el WS manda un snapshot igual de grande. Separar
   detalles (devices/sesiones) y paginar/compactar el roster inicial.
4. **Outbox sin Core:** con Core caído, el benchmark sin relay acumuló 8000
   filas pendientes a 1000 couriers y 24000 a 3000 en menos de un minuto; el
   recorte a 2000 solo ocurre cuando se encola el snapshot de métricas cada
   60 s. Imponer cota también en cada inserción (o bajar el intervalo de poda)
   para proteger SQLite local y la memoria.
5. **Escritura SQLite:** ~1170–1500 escrituras/s de saturación en este equipo.
   Para muchos couriers conviene agrupar ubicaciones (la API admite hasta 20
   eventos por lote) y evitar reconexiones/consultas redundantes del desktop.
6. **Instalador:** corregir `WizardStyle=modern dynamic` en `setup.iss` o subir
   Inno Setup fijado; actualmente 6.4.3 no compila el script tal como está.
7. **Pedidos concurrentes:** crear el benchmark de Core/D1 mencionado en §3.3;
   el Fleet Node no puede darlo y el escritorio no tiene límite local
   significativo para pedidos en sesión.

## 6. Cómo reproducir las mediciones

- **Arranque/RAM/CPU del escritorio:** build release 0.3.0 (`cargo build
  --release --locked --features bundled-sidecar` con Fleet Node fijado) y
  ejecución con `APPDATA` temporal aislado y `RUNE_READY_DIR` para leer
  `ready_ms`; muestreo de proceso con `TotalProcessorTime`,
  `WorkingSet64` y `PrivateMemorySize64`. Los scripts de muestreo de escritorio
  se ejecutaron localmente fuera del repo; los resultados crudos quedaron en
  `L:\temp\opencode\perf-report\`.
- **Instaladores:** `scripts/build_installers.ps1` con Inno Setup 6.4.3 y WiX
  5.0.2 (ver aviso de `WizardStyle`).
- **Capacidad Fleet Node:**
  `node scripts/fleet_capacity_bench.mjs --help`/comando de §4.1. Resultados
  crudos en `L:\temp\opencode\fleet-bench-100-500-1000.json` y
  `L:\temp\opencode\fleet-bench-2000-3000.json`.
- **Pruebas de fallos:** `cargo test --locked -p fleet-node`.

## 7. Archivos añadidos o modificados para este trabajo

- `docs/RENDIMIENTO-0.3.0-2026-12-27.md` — este informe.
- `scripts/fleet_capacity_bench.mjs` — benchmark de capacidad reutilizable.
- `scripts/README.md` — documentación del benchmark.
- `fleet/crates/fleet-node/tests/fault_injection.rs` — pruebas de reloj/DPoP y
  reintento offline idempotente.
- `fleet/crates/fleet-node/src/server.rs` — prueba de reintento de outbox ante
  Core 5xx (solo módulo `#[cfg(test)]`; sin cambio de comportamiento).

## 8. Optimizaciones aplicadas después de las mediciones

Se aplicaron mejoras incrementales sin cambiar la interfaz ni los contratos
públicos:

- **Fleet Node sin N+1:** `list_couriers()` y `snapshot()` cargan miembros,
  perfiles, dispositivos, turnos activos, última ubicación y sesiones activas
  con un número constante de consultas agrupadas. El JSON resultante es
  idéntico (verificado contra el binario anterior a N=5, 100 y en pruebas de
  integración).
  - 1000 couriers: roster p50 **52,5 → 8,8 ms**; snapshot WS **52,6 → 10,7 ms**.
  - 3000 couriers: roster p50 **150,3 → 30,4 ms**; snapshot WS **170,9 → 39,5 ms**.
- **Outbox acotado al insertar:** el outbox mantiene como máximo 2000 filas
  aunque Core no esté disponible (antes podía crecer hasta la poda de métricas
  cada 60 s). Prueba unitaria nueva de la cota.
- **Endurecimiento SQLite:** `PRAGMA secure_delete = ON` (borrado de páginas
  con datos eliminados) y `PRAGMA trusted_schema = OFF`; sigue en WAL,
  `foreign_keys=ON` y `busy_timeout=5s`.
- **Mapa del escritorio:** se omiten marcadores fuera del viewport (no se
  construyen elementos invisibles), se eliminó el ordenamiento O(N log N) de
  marcadores que ya se pintaban por separado y se difieren las asignaciones de
  etiquetas hasta que el marcador es visible. Sin cambios visuales, de claves
  ni de textos.
- **Roster:** el orden/filtrado de couriers activos precalcula etiqueta y
  estado vivo una vez por courier en lugar de repetirlo dentro del comparador
  de orden.

Pruebas tras los cambios: `cargo test --locked -p fleet-node` → **36 pruebas,
0 fallos**; `cargo test --locked --workspace --exclude lumon-desktop` → verde;
`cargo check --locked --release --features bundled-sidecar` → compila.
