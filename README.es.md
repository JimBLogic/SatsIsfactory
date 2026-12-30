# SatsIsfactory

[English (principal)](README.md) · **Español**

**¿Pueden dos desconocidos comerciar en bitcoin con una vía creíble y económica para resolver disputas?**

SatsIsfactory es un laboratorio de investigación de código abierto que explora cómo compradores y vendedores podrían firmar sus condiciones, proteger el importe principal mediante condiciones de gasto de Bitcoin y compensar en sats a los revisores cuando se discuten las pruebas. No se presupone la creación de un nuevo token ni el uso obligatorio de una plataforma como objetivo de diseño.

> [!WARNING]
> **Solo investigación. Regtest y pruebas sintéticas.** Esto no es un mercado, una cartera, un servicio de intercambio, una custodia en producción, un servicio de arbitraje ni un producto financiero. La criptografía puede verificar firmas y condiciones de gasto, no la entrega, la calidad ni la honradez del juicio humano.

**[Entiende la idea](docs/visual-overview.es.md)** · **[Consulta las pruebas (EN)](docs/evidence-map.md)** · **[Realiza pruebas con seguridad (EN)](docs/start-here.md)** · **[Colabora (EN)](CONTRIBUTING.md)** · **[Glosario (EN)](GLOSSARY.md)**

Los enlaces marcados **(EN)** siguen disponibles únicamente en inglés. Esta traducción conserva la notación numérica de los informes y diagramas originales para facilitar el contraste de la evidencia; no representa resultados nuevos.

> **Última propuesta de investigación — 29 de diciembre (borrador, sin fusionar).** Este README de la rama principal describe la versión base fusionada el 26 de diciembre. La [cronología visual de recuperación y evidencia experimental (EN)](docs/history/2026-12-29-candidate.md) separa cuatro pruebas independientes de Linux Regtest (dos resultados STOP conservadores y dos resultados positivos acotados tras el drenaje de operaciones) de la verificación pendiente en Windows.
>
> [Cola de pruebas de Windows de la propuesta exacta (EN)](https://github.com/JimBLogic/SatsIsfactory/blob/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b/docs/windows-next-session-2026-12-29.md) · [ZIP del código en ese commit](https://github.com/JimBLogic/SatsIsfactory/archive/246ba4775232aaf4dd7de9402d3eeb85e0fe6f1b.zip) · [PR #48 en borrador](https://github.com/JimBLogic/SatsIsfactory/pull/48). No se deben repetir pagos históricos ni inciertos.

## La pregunta de investigación

[![Flujo conceptual: condiciones acordadas, principal protegido por separado, revisión de pruebas firmadas y recompensas acotadas por Lightning.](assets/diagrams/overview-three-layers-2026-12-26.es.svg)](docs/visual-overview.es.md)

*Selecciona la ilustración para explorar la guía visual actual. Es un flujo propuesto, no un servicio desplegado.*

1. **Acordar:** comprador y vendedor firman las condiciones en sats, los requisitos de pruebas, los límites y las reglas de recuperación.
2. **Proteger:** la custodia experimental de Bitcoin aplica las condiciones de gasto acordadas. Un recibo no supone aceptar la calidad del producto.
3. **Revisar:** las declaraciones firmadas de tipo Nostr transmiten la información del caso; los revisores pueden ser compensados mediante Lightning por una participación elegible, no por votar a favor de una parte concreta.

[Arquitectura y supuestos (EN)](docs/arbitration-research.md) · [Comercio abierto y confianza (EN)](docs/open-commerce-and-trust.md) · [Comparativa de arquitecturas de pago (EN)](docs/bitcoin-payment-architecture-comparison.md).

## Evidencia actual y limitaciones

**Actualizado el 26 de diciembre de 2026.** Las filas siguientes describen experimentos separados, no un servicio comercial integral.

| Qué se ha ejecutado | Qué demuestra (y qué no) |
|---|---|
| **Liquidación real en Regtest** | Un caso enlazado de Linux de 50m sats y umbral 5/7: pago de Core confirmado y siete recibos distintos de recompensas LND. Los casos anteriores de Windows/Docker de fase 5 se verificaron por separado. [N01 (EN)](docs/satsisquorum-n01.md) · [Evidencia Windows (EN)](docs/windows-verification-2026-12-25.md) |
| **Evidencia e identidades locales** | 48/48 fotogramas sintéticos; 45/45 comprobaciones de continuidad y envoltorios; 200 participantes en la mensajería local. Sin prueba de entrega física ni de identidad humana. [Evidencia (EN)](docs/evidence-map.md#local-evidence-and-coordination) |
| **Política y economía sin conexión** | 657,600 filas sintéticas B1–B5 declaradas; 32 condiciones de carrera del registro en un mismo equipo en B5. No demuestra demanda real de revisores ni garantías de reserva distribuida. [Modelos (EN)](docs/evidence-map.md#portable-agreements-and-economic-models) |
| **Escala local real** | Dos redes WSL2 separadas con 20 y 30 actores, 50 pagos de prueba en total; 500 coinbases maduras en una cartera y 500 asociaciones locales Nostr. No son 500 canales reales financiados. [Escala (EN)](docs/satsisquorum-500.md) |
| **Infraestructura Docker** | 21/21 identidades LND y 22 volúmenes conservados tras detener y reanudar ordenadamente; cadena en génesis, cero canales. Sin recuperación del estado financiado. [Continuidad (EN)](experiments/satsisquorum-docker/README.md#windows-docker-desktop-20-actor-continuity--26-december) |

[Árbol de evidencias, recibos exactos y límites (EN)](docs/evidence-map.md) · [Historial cronológico (EN)](docs/history/README.md).

### ¿Qué viene después?

- **B6 (propuesta):** conciliación segura de una reserva local tras interrumpir una escritura del coordinador. Sin pagos ni reintentos automáticos.
- **N02/N03:** caso integrado inconcluso o 7/10, con recuperación pactada de antemano, suplentes independientes y contabilidad exacta.
- **N04/N05:** adaptación de N01 para Windows/Docker, recuperación de estado financiado y escala por etapas con límites de recursos.
- **N06:** revisión humana consentida, evidencia auténtica, privacidad y viabilidad de mercado. Sin uso de la red principal.

[Estado completo de la investigación (EN)](docs/history/README.md#current-frontier).

## Reproducir la investigación

Descarga el [ZIP del código fuente](https://github.com/JimBLogic/SatsIsfactory/archive/refs/heads/main.zip) o clona `https://github.com/JimBLogic/SatsIsfactory.git` en una ruta corta. Para un resultado histórico, utiliza su revisión registrada exacta, no la rama principal cambiante.

Empieza con el conjunto guiado de pruebas de Rust **sin conexión**. No inicia Docker ni realiza pagos. Prepara expresamente la caché de dependencias fijadas; consulta la [guía de primera ejecución (EN)](experiments/satsisquorum-offline-runner/README.md).

| Terminal | Solo comprobar requisitos previos |
|---|---|
| Windows PowerShell | `& .\Run-SatsIsquorum-AllOffline.cmd --check` |
| Windows CMD | `Run-SatsIsquorum-AllOffline.cmd --check` |
| Linux / WSL2 Bash | `./Run-SatsIsquorum-AllOffline.sh --check` |

A continuación, sigue el [procedimiento guiado sin conexión (EN)](docs/start-here.md). Windows y Linux superaron el conjunto de 42 pasos. La [cola de verificación (EN)](docs/verification-queue.md) distingue entre pasos completados, de solo lectura y pendientes.

**No reproduzcas pagos de Regtest ya completados o inciertos, no borres volúmenes ni reutilices datos de carteras reales.** Las pruebas reales de Regtest tienen proyectos y diarios independientes. Comparte únicamente informes saneados.

## Dónde está el código

| Ruta | Finalidad |
|---|---|
| [`rust-core/`](rust-core/) | Política en Rust, verificación de firmas y constructor experimental de transacciones |
| [`experiments/`](experiments/) | Pruebas aisladas en Rust, transporte nativo y perfiles Docker |
| [`scripts/`](scripts/) · [`tests/`](tests/) | Orquestación histórica en Python y referencia de regresión |
| [`docs/` (EN)](docs/README.md) | Documentación navegable, historial y recibos |

## Colaborar

Puedes ayudar sin ejecutar nodos: revisa un diagrama, comprueba de forma independiente la aritmética de un informe o reproduce una prueba sin conexión. Los resultados negativos son bienvenidos. [Elige una aportación (EN)](CONTRIBUTING.md#choose-a-first-contribution) o [abre una incidencia](https://github.com/JimBLogic/SatsIsfactory/issues/new/choose). Informa de los problemas de seguridad sensibles de forma privada, siguiendo la política de seguridad.

Para los cambios en la investigación, registra revisión, entorno, resultados previstos y reales, alcance y limitaciones. Conserva la evidencia histórica; editar la documentación no equivale a realizar un experimento nuevo.

[Contribuir (EN)](CONTRIBUTING.md) · [Alcance de seguridad (EN)](SECURITY.md) · [Fuentes de los proyectos originales (EN)](docs/upstreams.md).

## Archivo de presentaciones y licencia

[**Guía visual actual (26 de diciembre)**](docs/visual-overview.es.md) · [Presentación histórica B1 (24 de diciembre, EN)](docs/presentation/B1-gallery.md) · [PowerPoint editable (EN)](docs/presentation/SatsIsfactory-research-B1.pptx) · [Archivo de presentaciones (EN)](docs/presentation/README.md).

[MIT (texto original)](LICENSE) · [Avisos de terceros (EN)](THIRD_PARTY_NOTICES.md).

CypherLab es el nombre histórico. Algunos identificadores locales del esquema, los comandos y Compose lo conservan deliberadamente para garantizar la reproducibilidad. Este proyecto utiliza las implementaciones existentes de Bitcoin y Lightning; no es una bifurcación de sus protocolos.
