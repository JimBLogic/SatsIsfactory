# CypherLab v2 · red team, falsación y siguientes experimentos

## Dictamen del equipo

Objetivo: un protocolo abierto de protección de acuerdos P2P en sats, aplicable a más de un marketplace. No se plantea como servicio operativo ni como alternativa a la regulación. Está en laboratorio con fondos ficticios.

El diseño combina las mejores propiedades de otros proyectos sin copiar sus implementaciones: competencia entre coordinadores de [RoboSats](https://github.com/RoboSats/robosats/blob/main/federation.md), identidad Nostr de [Mostro](https://github.com/MostroP2P/mostro-cli), exploración de escrow on-chain de [TapTrade](https://github.com/RoboSats/taptrade-core), resolución escalonada de [Bisq](https://docs.bisq.network/trading-rules.html) y evaluación por panel de [BitResolve](https://github.com/BitResolve/Bounty-Adjudication-System). No se afirma que el mercado haya aceptado el producto.

## Hallazgos exactos, todos condicionados

- Con 100 claves elegibles, 10 maliciosas, asistencia honesta 90 %, caída común 0,1 % y evidencia engañosa común 1 %, el escenario base da error condicional a disputa del 0,9861 % y no-cuórum 12,7514 % para 5/7; 0,9903 % y 9,8750 % para 7/10. El dossier y los jurados reales no fueron medidos. No existe una probabilidad empírica en este modelo.
- Sin error común de evidencia y con asistencia honesta perfecta, diez maliciosos de cien aún producen 2,167537 % de no-cuórum 5/7 y 0,921583 % en 7/10, cuando el fallo común es 0,1 %. Umbral exacto en rejilla de 1 bp para no-cuórum ≤1 %: 5/7 con 0/5/7/10 malos requiere 93,19/97,52/99,37 %/imposible; 7/10 con 0/5/7/10 malos requiere 90,95/95,17/96,97/99,79 %. Con veinte malos ninguno alcanza esa meta. La disponibilidad previa no equivale a disponibilidad en la ventana de voto.
- A 90 % de asistencia independiente y una caída común del 0,1 %, invitar a 11 para 7 o a 15 para 10 supera el 99 % de preparación. Si la caída común es ≥1 %, con asistencia individual inferior a 100 % ningún tamaño finito alcanza el objetivo. Reservas solamente antes de fijar las claves y financiar.
- 100 candidatos y siete plazas por disputa: 29 disputas/mes dan 2,03 asignaciones esperadas por clave. Probabilidad de cero ≈12,19 %. Para que cada clave tenga ≤10 % de probabilidad de cero necesitaríamos 32 disputas/mes; para ≥90 % de probabilidad de al menos dos, 55. Con diez plazas, 22 y 38 respectivamente. Aumentar transacciones legítimas, no las disputas artificialmente.
- Pago regular: 50M sats, operador 2 bp, on-chain 3k/2k, remuneración 7×10k, routing asumido 70 sats: 13k cooperativo, 85.070 si se disputa, 13.720,7 esperado al 1 % de disputa. No financiar solo la expectativa. La comisión de operador 1 bp sería 5k sobre 50M, no una tarifa demostrada sostenible.
- La selección por clave no impide Sybil; bajo el supuesto de veinte o treinta claves coordinadas, el riesgo aumenta; una fianza devuelta sin sanción objetiva puede permitir farming de honorarios. No premiar a la mayoría por detectar una supuesta ausencia. Fallo de relay no demuestra mala fe. Mantener el fondo para honorarios legítimos aportado por participantes y no una subvención explotable.

## Gates para una beta productiva (NO superados)

| Severidad | Riesgo | Qué tendría que demostrarse |
|---|---|---|
| P0 | Bot/operador cae y bloquea fondos | Exportación firmada por ambos antes del depósito, restauración limpia, prueba de liquidación cooperativa y recuperación sin operador. |
| P0 | Claves Sybil, colusión y sorteo manipulado | Roster comprometido antes de azar verificable independiente; no reroll; votos conflictivos/repetidos excluidos; test adversarial de coaliciones y caída común. |
| P0 | Verdadero historial contractual posentrega | Separar fases de preselección, financiación confirmada, recepción, evidencia y votación; la versión actual usa relojes, votos y outpoints de fixture. |
| P0 | Jurados coleccionan datos personales | Claves comprador por contrato, dossier redactado antes de transmisión, ningún dato logístico en Telegram o relay público, cifrado y acceso limitado a jurados; pruebas de canario y análisis de metadatos de red/chain. |
| P0 | Prueba física o bancaria manipulada | Verificación de emisor independiente donde exista, nonce/serie/sello y evidencia contextual. Captura o hash no prueban el contenido. Si no se puede acreditar, INCONCLUSIVE. |
| P0 | Liquidez real/pagos posteriores al settlement | Outpoint/payout verificado, firmas de jurado vinculadas, factura individual, doble pago impedido, reorgs y caídas; siete facturas en un LND no son siete participantes independientes. |
| P1 | Recuperación 50/50 injusta o carrera de gastos | Fallback aceptado deliberadamente antes del depósito, prueba de concurrencia y estrategia de fees. No tratar no-cuórum como culpa. |
| P1 | Comisiones y bloqueo erosionan rentabilidad bilateral | Observar comparables reales y coste de oportunidad de ambas partes; rechazar caso si solo conviene a una. |

## Nicho prioritario para validar

**Un entregable digital objetivo** (artefacto/versionado y prueba de aceptación determinista) reduce exposición de datos y ambigüedad. A continuación bien físico con serial y un medio independiente de recepción. Compraventa BTC con contrapartida bancaria es otra clase contractual: fondos BTC verificables, pero el abono externo y reversibilidad deben autenticarse independientemente. No automatizar una liberación por captura.

No hay un resultado de producción demostrado. Las pruebas de falsación deben ser reproducibles: asegurar exactamente la distribución pactada, impedir terceros destinatarios, recuperación sin operador, fallo honesto cuando no hay certeza, logs de las rutas y fees, y privacidad minimizada. Si no mejora el coste total y riesgo **a ambas partes** comparado con acuerdo directo o arbitraje sencillo, detener esa clase de operación.
