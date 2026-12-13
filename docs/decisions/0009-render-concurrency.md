# ADR 0009 — Concurrencia del render

- Estado: aceptado
- Fecha: 2026-12-12
- Etapa: 9

## Contexto

`RenderConfig::concurrency` limita cuántos fragmentos se sintetizan a la vez
con un `JoinSet`. El valor por defecto era 2 y el rango permitido es 1 – 32.
La especificación `Sonovia-optimizacion-render.md` pide medir antes de cambiar
nada: con un mismo capítulo, base de datos limpia en cada corrida y el motor
Edge real.

La medición usó un capítulo de 29.007 caracteres que la segmentación parte en
26 fragmentos, sin cambiar `max_segment_chars` ni la configuración de voz. Cada
concurrencia se ejecutó tres veces con un arnés externo al repositorio, que
registró la latencia de cada llamada a Edge y el tiempo empleado en SQLite. El
texto del libro no se registró en ningún log.

## Medición

Tiempo total del render (`elapsed_ms`), en segundos:

| Concurrencia | r1 | r2 | r3 | Mediana |
| --- | --- | --- | --- | --- |
| 2 | 416,6 | 141,5 | 407,6 | 407,6 |
| 4 | 166,6 | 129,9 | 99,0 | 129,9 |
| 6 | 138,6 | 158,8 | 272,6 | 158,8 |
| 8 | 163,5 | 137,4 | 101,8 | 137,4 |

Detalle por concurrencia (tres corridas):

| Concurrencia | p50 por fragmento | p95 por fragmento | Máximo | Llamadas a Edge | Reintentos | Fragmentos fallidos |
| --- | --- | --- | --- | --- | --- | --- |
| 2 | 8,9 – 23,2 s | 19,9 – 90,6 s | 102,8 s | 84 | 6 | 0 |
| 4 | 9,3 – 18,4 s | 28,5 – 40,8 s | 120,0 s | 83 | 5 | 0 |
| 6 | 20,1 – 31,2 s | 53,6 – 120,0 s | 120,0 s | 89 | 11 | 0 |
| 8 | 19,5 – 28,8 s | 71,6 – 81,5 s | 93,7 s | 87 | 10 | 1 |

Fuera de la red el coste es despreciable: la extracción tardó 0 – 8 ms y SQLite
125 – 338 ms en total por corrida (58 operaciones, 2 – 6 ms cada una), menos del
0,5 % del tiempo. No hubo fallbacks de inglés a español porque el capítulo es
íntegramente español.

La reanudación sigue intacta: repetir el render sobre la misma base tardó 57 ms,
hizo 0 llamadas a Edge y no volvió a sintetizar ninguno de los 26 fragmentos
`validated`.

## Decisión

El valor por defecto de `RenderConfig::concurrency` pasa de 2 a **4**.

Cuatro workers fueron la opción más rápida (mediana 129,9 s frente a 407,6 s con
2) sin aumentar reintentos ni fragmentos fallidos, y con el p95 más bajo de
todas las concurrencias. Se descartaron 6 y 8 porque no mejoraron la mediana,
subieron el p50 por fragmento a 20 – 31 s y duplicaron los reintentos; con 8 un
fragmento quedó `failed`. No se probó ningún valor superior a 8, como pide la
especificación.

## Consecuencias

- La CLI y la GUI usan el nuevo valor porque ambas parten de
  `RenderConfig::default()`.
- El rango 1 – 32 y la validación no cambian; un usuario puede seguir fijando
  otra concurrencia explícitamente.
- Quedan pendientes de la misma especificación: comprobar el paralelismo real
  (paso 3), el coste del WebSocket por fragmento (paso 4), ajustar
  `request_timeout` —se alcanzaron los 120 s dos veces— (paso 5), permitir
  reintentar fragmentos agotados (paso 6) y diseñar la reproducción mientras se
  renderiza (paso 7).

### Alternativas descartadas

- **Mantener 2**: es el valor más lento de la medición.
- **Subir a 6 u 8**: más reintentos, peor p50 y, con 8, un fragmento sin
  validar.
- **Probar más de 8**: fuera del alcance acordado sin consultar antes.
