# Sonovia: mejoras de la GUI (especificación para el agente de código)

Base: `docs/GUI.md` (v0.8.0). Esta especificación se escribió leyendo solo ese manual, sin ver el código: **verifica cada supuesto en el código antes de implementar** y avisa si algo no coincide.

## Reglas

- Frontend en TypeScript sin framework (`apps/desktop/src`), shell Tauri 2.
- La lógica de negocio se queda en las crates `sonovia-*`. La GUI solo invoca comandos.
- Texto con `textContent`, controles nativos, foco visible y `aria-*` como hasta ahora.
- Cada cambio lleva pruebas: Vitest (lógica pura) y Playwright (`?mock=1`). Amplía `dev-mock.ts` para simular demoras, fallos y cancelación del selector.
- Sin código duplicado: un solo lugar decide qué botones están bloqueados y qué texto muestra cada estado.
- Una rama y un PR por fase. No avances a la siguiente con pruebas en rojo. Actualiza `docs/GUI.md` en cada PR.

---

## Fase 1: bloqueo de botones, estados y avance (prioridad máxima)

### 1.1 Una sola fuente de verdad

Reemplaza el `busy` actual por un estado de operación, por ejemplo:

```ts
type Operation =
  | { kind: "idle" }
  | { kind: "importing" }
  | { kind: "rendering"; bookId: string; chapterIndex: number }
  | { kind: "assembling"; bookId: string };
```

- Cambia a ocupado **de forma síncrona, antes del primer `await`** (incluido el selector de archivo), para que un doble clic no lance dos operaciones.
- Vuelve a `idle` en un `finally`: éxito, error o cancelación.
- El estado `disabled` se calcula al pintar. Los botones que se vuelven a crear (cambiar de libro, recargar la biblioteca) deben nacer bloqueados si hay una operación en curso.

### 1.2 Qué se bloquea

| Control | Con operación en curso |
| --- | --- |
| `Importar libro` / `Elegir archivo` | Bloqueado |
| `Renderizar` (índice y panel del libro) | Bloqueado, **todos** los capítulos |
| `Ensamblar audiolibro` | Bloqueado |
| Botón que inició la operación | Bloqueado, con spinner y texto `Preparando…` o `Ensamblando…` |
| Biblioteca, `Cerrar`, reproductor | Activos |

- Usa el atributo `disabled` y un estilo visible (opacidad y `cursor: not-allowed`).
- Marca con `aria-busy="true"` la fila o el panel que está trabajando.
- El spinner respeta `prefers-reduced-motion`.
- `Reproducir` / `Reanudar`: bloquea **ese botón** mientras carga el audio, hasta `playing` o `error`, para evitar cargas dobles.

### 1.3 Estados de capítulo

| Condición | Texto | Acción |
| --- | --- | --- |
| `empty`, sin pista | Sin preparar | `Renderizar` |
| `partial`, sin pista | Incompleto · n/m | `Reintentar` |
| `partial`, con pista | Incompleto · n/m | `Reproducir` y `Reintentar` |
| `ready`, sin pista | Falta ensamblar | Indicar que se use `Ensamblar audiolibro` |
| Renderizándose | Preparando… | Botón bloqueado |
| Con pista | Listo para escuchar · duración | `Reproducir` / `Reanudar` |
| Pista actual sonando | Sonando | `Pausar` |
| Pista actual pausada | En pausa | `Reanudar` |
| Archivo ausente | Archivo no encontrado | Sin reproducción |

El estado en curso y el de reproducción deben sobrevivir al cambiar de libro y volver.

### 1.4 Arreglos pequeños

- Importar un libro y luego elegir otro en la biblioteca no debe dejar dos paneles visibles.
- Al cancelar el selector, borrar `Esperando el archivo…`.
- El rótulo del reproductor debe decir `Reproduciendo`, `En pausa` o `Terminado`.

### 1.5 Estados de carga y avance aproximado

| Momento | Qué mostrar |
| --- | --- |
| Leyendo el PDF/EPUB | Barra indeterminada y `Leyendo el libro…` |
| Preparando fragmentos (aún sin total) | Barra indeterminada |
| Sintetizando | Barra real: `7 de 12 fragmentos · 58 % · faltan aprox. 2 min` |
| Ensamblando | `Ensamblando…` indeterminado; si el backend lo informa, `capítulo n de m` |
| Cargando el audio | Spinner en el botón `Reproducir` y `Cargando audio…` |
| Reproduciendo | Tiempo actual, total y restante |

- El avance se ve en la fila del capítulo y en la línea de estado, y se conserva al cambiar de libro y volver.
- **Fuente del avance:** hoy no hay progreso en la interfaz. Revisa primero si la base marca cada fragmento como validado mientras se sintetiza y si se puede consultar durante el render; en ese caso, consulta el libro cada 1 a 2 s. Si no, emite un evento de Tauri por fragmento (`hechos`, `total`) desde el comando de render. Propón cuál antes de implementar.
- **Tiempo restante:** promedio por fragmento nuevo × fragmentos pendientes. No contar los reutilizados. Mostrar `Calculando…` hasta completar al menos 3, y siempre como "aprox.".
- Nunca simular porcentajes. Sin datos reales, barra indeterminada.
- La barra usa `<progress>` nativo con etiqueta accesible. No anunciar cada fragmento al lector de pantalla.
- Al terminar o fallar, detener la consulta o dejar de escuchar el evento.
- Pruebas: cálculo de porcentaje y tiempo restante (Vitest) y avance simulado en `dev-mock.ts` (Playwright).

### Criterios de aceptación

- Doble clic rápido en `Renderizar` invoca el comando una sola vez.
- Durante un render no se puede iniciar otro render, importación ni ensamblado, aunque se cambie de libro.
- Si la operación falla, los botones se habilitan y se muestra `CÓDIGO: mensaje`.
- Cancelar el selector deja todo habilitado y la línea de estado vacía.
- La reproducción sigue funcionando durante un render.

---

## Fase 2: experiencia (en principio solo frontend)

### 2.1 Botón "Preparar" (renderizar y ensamblar)

- Sustituye a `Renderizar`: ejecuta el render y, si no hay fragmentos fallidos, el ensamblado, como **una sola operación bloqueada**.
- Con fragmentos fallidos: no ensamblar; mostrar el aviso actual y `Reintentar`.
- Si falla el ensamblado: conservar lo renderizado y dejar disponible `Ensamblar audiolibro`.
- **Verificar antes:** el ensamblado es por libro y reescribe los MP3 completos. Comprueba que no rompa la reproducción del capítulo que esté sonando (en Windows el archivo puede estar bloqueado). Si lo rompe, detente y propón la solución.

### 2.2 Reproductor

- Botones `−15 s` y `+30 s`, acotados a la duración, que guardan la posición.
- Velocidad: 0.8×, 1×, 1.25×, 1.5×, 2×. Se recuerda en `localStorage` y se vuelve a aplicar al cargar cada pista.
- Al terminar un capítulo: borrar la marca y reproducir el siguiente que tenga pista. Si no hay, detenerse.

---

## Fase 3: requiere cambios en Rust (proponer diseño antes de implementar)

- Cancelar un render, conservando los fragmentos ya validados.
- Mostrar en el índice los capítulos ya preparados.
- Elegir varios capítulos con casillas y prepararlos en cola (uno a la vez, ensamblar al final, bloqueo durante toda la cola).
- Arrastrar y soltar EPUB/PDF, con el mismo bloqueo que `Importar libro`.

---

## Diseño visual (aplicar junto con la fase 2)

| Uso | Color (tema claro) |
| --- | --- |
| Fondo | `#F6F0E6` |
| Tarjetas | `#FFFDF8` |
| Texto / texto secundario | `#2B211B` / `#6B5D52` |
| Acento | `#9A4024` |
| Capítulo activo | fondo `#F4E1D6`, borde acento |
| Barra del reproductor | fondo `#2B211B`, botón `#E08A66` |

- Cabecera con `Sonovia` e `Importar libro`.
- Biblioteca (260 px): portada de color con inicial, título, `n de m listos` y barra de avance.
- Capítulos en tarjetas de unos 64 px, con número, título, estado y un botón principal de ancho fijo.
- Reproductor fijo abajo: barra de posición arriba; debajo título, controles centrados y velocidad.
- Biblioteca vacía: zona central con icono, `Elegir archivo` y los pasos `Importa · Elige capítulos · Escucha`. El texto de arrastrar se añade en la fase 3.
- Antes del primer render, avisar que el texto se envía a Edge TTS.
- Tipografías: Literata (títulos) e Inter (resto), **incluidas en la app**, sin cargarlas de internet.
- Conservar el tema oscuro, la adaptación por debajo de 800 px y la ventana mínima de 720 × 520 (revisar que el reproductor no tape la lista).
- Botones de al menos 44 px de alto y contraste mínimo 4.5:1.

## Fuera de alcance por ahora

Buscador, temporizador, marca de "Escuchado" y duración estimada antes de renderizar.
