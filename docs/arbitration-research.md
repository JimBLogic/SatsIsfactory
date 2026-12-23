# CypherLab — arbitraje resistente y comparación experimental
Fecha: 2026-12-22. Estado: diseño de investigación y simulador económico offline verificado ([programa y resultados](economics.md)); no implementación de arbitraje ni prueba Docker E2E todavía. Solo Regtest; sin BTC reales, sin Actions ni servicios de pago.

## Pregunta e hipótesis

¿Puede un mercado con pagos BTC/LN, garantías en BTC y árbitros independientes reducir las pérdidas esperadas del comerciante y la contraparte frente a un árbitro único sin que se disparen las comisiones, la inmovilización ni la indisponibilidad? No prometer que el consenso verifica hechos físicos ni que el diseño es infalible.

## Alternativas reproducibles

| A | Árbitro único + facturas retenidas LN (referencia funcional Mostro/RoboSats) | Bajo coste, requiere confiar en el operador receptor; riesgo de tiempo de expiración y liquidez. |
|---|---|---|
| B | Escrow on-chain 2-de-3: comprador, vendedor, mediador | Cooperación sin tercero; un tercero y una contraparte pueden coludirse; medir coste cadena. |
| C | Escrow on-chain con PSBT/Miniscript; rama cooperativa y rama de quórum de árbitros independientes | Menos control individual, mayor coste y riesgo de bloqueo; evaluar 2/3, 4/5, 5/7, 7/10. |
| D | DLC multi-oráculo, con outcomes y cantidades preacordados y devolución temporizada | Limita autorizaciones a transacciones contempladas; mayor complejidad criptográfica y combinatoria. Fase posterior, no implementación certificada. |

Recomendación inicial: C para prueba principal, A y B como controles. Lightning para pagos rápidos y comisiones; escrow on-chain cuando se requiera no depender de una sola clave de retención. No afirmar atomicidad entre ambos: cualquier puente entre LN y escrow se debe diseñar y verificar por separado. D únicamente después de probar C. FROST no imprescindible para la primera prueba: no asumir compatibilidad de una implementación RFC 9591 con BIP340, ni implementar criptografía propia.

## Capas y reglas necesarias

- Nostr: listado NIP-99, eventos firmados NIP-01, mensajes cifrados NIP-44/17, PoW NIP-13 como fricción, no identidad. Relays locales independientes de los signers.
- El contrato acuerda antes de fondear: importe en sats, claves participantes, comisiones, resultados (100% vendedor, 100% comprador, reparto parcial concreto), plazos en altura y ruta de recuperación. Identificador único de caso, red, UTXO, ronda y hash de términos/evidencia.
- PSBT: cada firmante independiente comprueba entradas, destinos comprometidos, cantidades, comisión, red y locktime. El quórum debe estar impuesto por el script o por un protocolo criptográfico revisado, no solo por una API. Un multisig de árbitros por sí solo puede autorizar destinos arbitrarios; para garantizar resultados preacordados evaluar transacciones prefirmadas/adaptor signatures y probar que no hay vía alternativa de gasto. No afirmar que Bitcoin conoce el motivo del veredicto.
- Liquidación cooperativa rápida; disputa: veredicto firmado, apelación antes de la liquidación irreversible con jurado diferente; no permitir resolver fuera de plazo ni prometer revertir un pago confirmado. Sin quórum: ruta de salida pactada antes de bloquear fondos, sin adjudicar culpabilidad automáticamente. Una devolución automática al comprador puede ser explotable si las mercancías se han entregado.
- Fianza BTC y honorarios fijos: no confiscar por discrepar. Doble firma incompatible y ausencia contractual demostrable son casos para estudiar, no slashing automático nativo de Bitcoin; se necesita un mecanismo de ejecución y verificación separado, sin confiar unilateralmente en un operador. Una firma no demuestra sobornos ni veracidad de pruebas externas. Evitar recompensas por coincidir con mayoría.
- Selección transparente, claves y operadores diversos, conflictos de interés y límites de concentración. Un sorteo con identidades Sybil no garantiza independencia; PoW/bonds elevan costes, no eliminan Sybil. Modelar correlaciones entre operadores.

## Cálculo exacto preliminar (no datos empíricos)

n = jurados, q = firmas. n-q+1 ausencias bloquean; dos conjuntos de q firmas tienen al menos max(0, 2q-n) firmantes comunes. Se enumeraron todos los subconjuntos de tamaño q en cada configuración y la intersección mínima coincidió con esa fórmula. Bajo hipótesis de independencia y 10% de probabilidad individual de ser malicioso, la probabilidad de reunir al menos q maliciosos es la cola binomial sum(C(n,k) p^k (1-p)^(n-k), k=q..n). Bajo una hipótesis separada de 10% de quedar offline, aplicar la cola desde n-q+1. No sumar las probabilidades, no interpretarlas como fraude real; la corrupción correlacionada, la evidencia ambigua y una implementación defectuosa invalidan la independencia. El tamaño mínimo para certificados contradictorios no prueba que puedan ejecutarse dos gastos confirmados del mismo UTXO ni sustituye un protocolo BFT.

| n/q | Maliciosos para controlar quórum | Ausencias para bloquear | Mínimo común entre certificados | P(control total) | P(sin quórum, offline) | Coste hipotético a 0,10 USD/jurado |
|---|---:|---:|---:|---:|---:|---:|
| 1/1 | 1 | 1 | 1 | 10% | 10% | 0,10 USD |
| 3/2 | 2 | 2 | 1 | 2,8% | 2,8% | 0,30 USD |
| 5/4 | 4 | 2 | 3 | 0,046% | 8,146% | 0,50 USD |
| 7/5 | 5 | 3 | 3 | 0,01765% | 2,56915% | 0,70 USD |
| 10/7 | 7 | 4 | 4 | 0,00091216% | 1,27952% | 1 USD |

No confundir P(control total) con probabilidad de una sentencia injusta: una coalición menor puede persuadir a árbitros honestos; p depende de los incentivos. Con q=2 de 3 un firmante común puede equivocar; con q=4 de 5, q=5 de 7 y q=7 de 10 la intersección mínima es 3, 3 y 4. En un verdadero protocolo BFT, seguridad y disponibilidad requieren hipótesis adicionales (para estas configuraciones tolerancia simultánea clásica 0, 1, 2 y 3 respectivamente). El ejemplo de honorarios es una variable de sensibilidad, no una tarifa real.

## Matriz de laboratorio

Probar todos los tamaños, no solo los rangos tentativos: 5, 10, 25, 50, 100, 250, 500 USD equivalentes, convertidos una vez mediante un tipo de cambio ficticio común; registrar sats enteros. Separar simulación económica de transacciones Docker. Conservar el ledger persistente para ejecución longitudinal; redes fresh para comparaciones. No restaurar instantáneas aisladas de nodos LN. Cada celda comienza con la misma distribución de fondos, evidencias y semillas del modelo, no con la misma clave secreta en producción. Variar fees, disponibilidad, colusión correlacionada y tamaño de fianza. La comisión on-chain, los honorarios y la liquidez son costes separados.

Escenarios:
1. Cooperación sin disputa; pago y devolución de fianzas.
2. Fraude comprador con prueba inequívoca; fallo seguro para vendedor.
3. Fraude vendedor con prueba inequívoca; restitución.
4. Resolución parcial (70/30 pactada); suma de salidas exacta.
5. Firmas insuficientes, repetidas, de otro caso o red, importe/destino alterado: rechazar.
6. Coalición de 1, 2, 3, 4 y q árbitros; medir control y bloqueo; reconocer al quórum corrupto como fallo de confianza.
7. Doble firma, mensajes retrasados, partición y árbitros offline: impedir certificar resultados incompatibles bajo hipótesis válidas; verificar salida al vencimiento.
8. Evidencia ambigua / honesto equivocado / soborno no observable: medir falsos positivos, no inventar prueba de verdad.
9. Apelación independiente antes de liquidar; intento de liquidación anticipada.
10. Agotamiento de canal, expiración HTLC y pago duplicado; sin pérdidas inesperadas, gastos y timeouts registrados.

Evidencia: expected vs actual, versión/digest, descriptor y script públicos de prueba, identificador y firmas públicas de caso, TXID/vout/confirmaciones, prueba de rechazo mempool, importes y tasas, ruta Lightning, saldos antes/después, coste de capital (sats × tiempo), desviación contra verdad sintética, apelaciones, red/seed del simulador. Nunca semillas de wallets ni claves privadas en informes. No afirmar que funciona en mainnet por pasar Regtest.

Primera prueba de protocolo real (después del modelo económico offline): validar los comandos up/setup/status/pay existentes y su evidencia; después B (2-de-3) y C (quórums 2/3, 4/5, 5/7, 7/10), luego hold invoice y Nostr; DLC solo si aporta valor medible. No modificar main/master ni añadir workflows.

## Referencias primarias

- Bitcoin escrow: https://developer.bitcoin.org/devguide/contracts.html
- Miniscript: https://github.com/bitcoin/bips/blob/master/bip-0379.md ; soporte en Bitcoin Core: https://github.com/bitcoin/bitcoin/blob/master/doc/bips.md
- Descriptor multi_a: https://github.com/bitcoin/bips/blob/master/bip-0387.mediawiki
- PSBT, pruebas oficiales: https://github.com/bitcoin/bitcoin/blob/master/test/functional/rpc_psbt.py
- LN y HTLC: https://docs.lightning.engineering/the-lightning-network/multihop-payments/hash-time-lock-contract-htlc ; https://docs.lightning.engineering/lightning-network-tools/lnd/lnd.conf
- Mostro: https://mostro.network/protocol/other_events.html ; RoboSats: https://learn.robosats.org/docs/escrow/
- Bisq propuesta (no implementación confirmada): https://github.com/bisq-network/proposals/issues/416
- Fedimint federaciones: https://fedimint.org/guardians/how-federations-work
- Nostr: https://github.com/nostr-protocol/nips
- DLC multi-oráculo: https://github.com/discreetlogcontracts/dlcspecs/blob/master/MultiOracle.md
- PBFT: https://systems.cs.columbia.edu/ds2-class/papers/castro-pbft.pdf
- FROST: https://datatracker.ietf.org/doc/rfc9591/
