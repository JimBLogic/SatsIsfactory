# SatsIsfactory: guía visual

[English (principal)](visual-overview.md) · **Español**

[Inicio](../README.es.md) · [Mapa de evidencias (EN)](evidence-map.md) · [Pruebas seguras (EN)](start-here.md) · [Historial (EN)](history/README.md)

**Guía de investigación — 26 de diciembre de 2026.** Todos los fondos y roles son sintéticos. Esta guía se presenta en Markdown adaptable a cada pantalla, con ilustraciones SVG ampliables. La [presentación B1 anterior (EN)](presentation/B1-gallery.md) es una captura histórica fechada.

Las cuatro ilustraciones localizadas mantienen las cifras, la fecha, los estados y las limitaciones de las originales (incluida su notación numérica). Los enlaces marcados **(EN)** conducen a documentación técnica o histórica disponible actualmente en inglés.

## 1. ¿Qué estamos investigando?

[![Flujo propuesto de comprador, vendedor y revisores; capas separadas de información, principal y recompensas.](../assets/diagrams/overview-three-layers-2026-12-26.es.svg)](../assets/diagrams/overview-three-layers-2026-12-26.es.svg)

Alice compra a Bob. Ambos firman las condiciones y acuerdan una vía de recuperación. El importe principal en Bitcoin y el presupuesto de revisión mediante Lightning son independientes; la firma de un evento no demuestra que se haya entregado un paquete ni que un votante sea honrado. El diagrama es un **diseño**, no la afirmación de que exista un mercado desplegado.

- Comprador y vendedor pueden cooperar o solicitar una revisión en las condiciones acordadas.
- Los eventos firmados de Nostr pueden vincular información a un caso.
- Las condiciones de gasto de Bitcoin rigen el principal. Lightning puede compensar a los revisores que cumplan los requisitos.
- El sistema no tiene arbitrajes del mundo real verificados de forma independiente, participantes humanos ni autoridad de producción.

[Comercio abierto y confianza (EN)](open-commerce-and-trust.md) · [Arquitectura de pagos (EN)](bitcoin-payment-architecture-comparison.md) · [Diseño de privacidad (EN)](privacy-v2.md).

## 2. ¿Qué ocurrió en un caso medido?

[![N01: principal de 50 millones de sats sintéticos, presupuesto de 50,000, siete pagos de 7,142 sats y 6 sin usar.](../assets/diagrams/overview-n01-2026-12-26.es.svg)](../assets/diagrams/overview-n01-2026-12-26.es.svg)

**REGTEST LOCAL REAL — un caso fijo en Linux (N01).** Un acuerdo sintético de 50,000,000 sats con un umbral 5/7 vinculó las condiciones firmadas y la revisión cerrada del caso a un pago de Core confirmado y siete recibos independientes de recompensas LND. El presupuesto de 50,000 sats era el **total**, no una cantidad por revisor. El coste directo incluido medido fue del **0.104662098%** en este único caso; quedan excluidos los costes de apertura y cierre de canales, liquidez, trabajo y alojamiento. No constituye una tarifa general de mercado ni una afirmación de entrega física.

[Consulta la evidencia exacta de N01 (EN)](satsisquorum-n01.md). Los casos anteriores con presupuestos porcentuales de 50m/100m sats, incluidos los casos sin cuórum, son **experimentos históricos distintos**, no resultados nuevos de N01. [Sigue el recorrido de los sats (EN)](visual-walkthrough.md).

## 3. ¿Qué hemos verificado realmente?

[![Árbol de evidencias con Regtest local real, pruebas firmadas locales, simulaciones y objetivos de investigación no probados.](../assets/diagrams/overview-evidence-tree-2026-12-26.es.svg)](../assets/diagrams/overview-evidence-tree-2026-12-26.es.svg)

Las cuatro ramas de evidencia tienen significados distintos. Sus recuentos no pueden combinarse en una puntuación de seguridad.

- **Regtest real:** operaciones Core/LND en una cadena privada de pruebas. No es la red principal.
- **Pruebas locales de mensajería y criptografía:** mensajes reales por la interfaz de bucle local, firmas sintéticas y comprobaciones multimedia. No son personas independientes ni relays públicos.
- **Modelos sin conexión:** escenarios económicos deterministas y comprobaciones del registro en un mismo equipo. No demuestran adopción en el mercado ni consenso distribuido.
- **Pendiente:** casos integrados inconclusos/nuevos casos 7/10, recuperación local B6 tras una interrupción, recuperación en Docker de un estado financiado, 500 canales reales simultáneos y validación humana o del mundo real.

[Mapa detallado de evidencias (EN)](evidence-map.md) · [Estado de la investigación (EN)](history/README.md#current-frontier).

## 4. ¿Hasta dónde llegó la prueba de escala?

[![Pruebas WSL2 separadas con 20 y 30 actores, 500 coinbases en una cartera, 500 claves Nostr sintéticas y recuentos de canales modelados.](../assets/diagrams/overview-scale-2026-12-26.es.svg)](../assets/diagrams/overview-scale-2026-12-26.es.svg)

Dos ejecuciones reales de WSL2 Regtest utilizaron **21 y 31 nodos LND distintos, respectivamente**, incluido un router en cada una. Se verificaron 20 y 30 pagos, con picos de memoria RSS en los procesos propios de 2.52 y 3.54 GiB. Las ejecuciones no fueron simultáneas. Las 500 coinbases maduras se produjeron en **una sola** cartera y se asociaron después a 500 pares de claves Nostr sintéticas; se verificaron 1,000 eventos firmados distintos y se rechazaron 500 asignaciones manipuladas. La división entre reserva y liquidez es contable, no financiación de 500 canales.

[Transporte nativo (EN)](../experiments/satsisquorum-native/README.md#ubuntu-wsl2-reproduction--26-december-2026) · [Minería e identidades (EN)](satsisquorum-500.md) · [Detención y reanudación Docker20 (EN)](../experiments/satsisquorum-docker/README.md#windows-docker-desktop-20-actor-continuity--26-december). La prueba Docker20 inició y reanudó una red separada **vacía**, con las 21 identidades coincidentes y 22 volúmenes conservados, cero canales.

## 5. ¿Dónde puedo continuar?

- **Desarrollo:** [Guía de inicio sin conexión (EN)](start-here.md).
- **Investigación:** [Mapa de evidencias y reproducción (EN)](evidence-map.md).
- **Revisión:** [Historial e hipótesis pendientes (EN)](history/README.md#current-frontier).
- **Colaboración:** [Guía de contribución (EN)](../CONTRIBUTING.md).
- **Archivo visual:** [Presentación B1 y diapositivas anteriores (EN)](presentation/README.md).

[Volver al inicio](../README.es.md).
