# Licencias de Sonovia

## Licencia del proyecto

Sonovia se distribuye bajo la **GNU General Public License, versión 3 o
posterior** (`GPL-3.0-or-later`). El texto completo está en el archivo
[`LICENSE`](../LICENSE) de la raíz.

Esto significa que puedes usar, estudiar, modificar y redistribuir Sonovia, y
que si redistribuyes una versión modificada debes hacerlo bajo la misma licencia
y ofrecer el código fuente. No hay ninguna restricción de uso comercial añadida
por el proyecto.

## Por qué GPL-3.0 y no MIT

El motor de voz sin conexión usa `sherpa-onnx`, que enlaza `espeak-ng` de forma
estática. `espeak-ng` es GPL-3.0-or-later. Para distribuir un binario que lo
incluya sin incumplir su licencia, el conjunto debe distribuirse bajo GPL-3.0.
Como Sonovia se publica como software libre y gratuito en GitHub, la opción
coherente es licenciar todo el proyecto bajo GPL-3.0-or-later e incluir el motor
local en la build normal.

La alternativa de mantener el núcleo en MIT y distribuir el motor local como un
programa separado no encaja con el objetivo de una sola aplicación libre. La de
sustituir `espeak-ng` por un fonemizador permisivo queda abierta para el futuro,
pero hoy cambiaría la calidad de las voces y no es necesaria.

## Qué cambia respecto a versiones anteriores

Las versiones publicadas hasta la 0.9.0 se distribuyeron bajo MIT. La 0.10.0 y
las siguientes se distribuyen bajo GPL-3.0-or-later. Una versión ya publicada
bajo MIT sigue siendo MIT para quien la recibió; el cambio aplica a las
versiones nuevas.

Todos los commits del repositorio pertenecen al titular del proyecto, sin
contribuciones externas, así que el cambio de licencia no requiere permiso de
terceros.

## Componentes de terceros

El detalle completo, con la tabla de dependencias y las atribuciones de las
voces, está en [`THIRD_PARTY_LICENSES.md`](../THIRD_PARTY_LICENSES.md). Los
puntos que más afectan a la distribución son:

| Componente | Licencia | Obligación principal |
| --- | --- | --- |
| `espeak-ng` | GPL-3.0-or-later | Ofrecer el código fuente de Sonovia bajo GPL-3.0. |
| `sherpa-onnx` y ONNX Runtime | Apache-2.0 / MIT | Conservar avisos y el texto de la licencia. |
| LAME (`mp3lame-encoder`) | LGPL-3.0 (wrapper) / LGPL-2.0 (LAME 4.0) | Poder recompilar y reenlazar con una versión modificada de LAME. |
| `es_MX-claude-high` | Apache-2.0 | Atribuir el modelo y conservar la licencia. |
| `en_US-libritts_r-medium` | CC BY 4.0 | Atribuir LibriTTS-R y enlazar la licencia CC BY 4.0. |
| Edge TTS | Servicio de Microsoft | La GPL cubre el código, no el servicio; requiere internet. |

Los textos de Apache-2.0, LGPL-3.0, LGPL-2.0 y CC BY 4.0 están en
[`licenses/`](../licenses/). La GPL-3.0 está en [`LICENSE`](../LICENSE).

## Cómo cumplir al redistribuir

Si publicas un binario o un instalador de Sonovia:

1. Incluye `LICENSE`, `THIRD_PARTY_LICENSES.md` y el directorio `licenses/`.
2. Ofrece el código fuente correspondiente a ese binario, con las instrucciones
   de [`docs/BUILDING.md`](BUILDING.md).
3. No retires los avisos de copyright de las dependencias.
4. Si modificas Sonovia, distribuye la versión modificada bajo GPL-3.0-or-later.
5. Para LAME, conserva la posibilidad de reenlazar: el código y las
   instrucciones de compilación publicados son el mecanismo previsto.

La app muestra un resumen de estas licencias en el pie de página («Licencias de
terceros»), para que la atribución también sea visible sin abrir el repositorio.

## Contribuciones

Al enviar una contribución al repositorio se entiende que se licencia bajo
GPL-3.0-or-later, igual que el resto del proyecto.
