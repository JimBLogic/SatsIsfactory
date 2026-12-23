# CypherLab — mapa económico y experimentos reproducibles

**Modo 100 % sintético y offline.** El simulador cuantifica hipótesis, no ejecuta transacciones ni verifica que las personas digan la verdad. Arquitectura completa, pagos retenidos, firmas, slashing, Nostr y selección real siguen pendientes de prueba. No se conecta a Bitcoin ni a Lightning, no usa cuentas, no necesita instalar librerías.

## Mapa mental

```mermaid
flowchart TD
    G["BTC + Lightning: ¿cuándo sale a cuenta ser honesto?"]
    G --> R["Capas propuestas"]
    R --> BTC["BTC Regtest · principal escrow · garantías duraderas"]
    R --> LN["Lightning · liquidez previa · honorarios · hold invoices breves"]
    R --> N["Nostr · eventos firmados · reputación · PoW"]
    G --> M["Matriz offline"]
    M --> V["1k–1M sats · 8 importes"]
    M --> Q["1 árbitro control · 3/5/7/10 · quórums 2/4/5/7"]
    M --> I["Fianza · fee · detección · esfuerzo · disponibilidad · capital"]
    G --> T["Amenazas"]
    T --> F["Fraude comprador/vendedor"]
    T --> S["Sybil · colusión · soborno"]
    T --> P["Disputas ficticias · votos sin investigar"]
    G --> O["Resultados esperados"]
    O --> O1["Vendedor 100%"]
    O --> O2["Comprador 100%"]
    O --> O3["Parcial 70/30"]
    O --> O4["Sin cuórum · apelación/salida pactada"]
    G --> E["Evidencia"]
    E --> K["Beneficio atacante · pérdida · esfuerzo · fees · liquidez · errores"]
    E --> PR["Después: TXID · firma · balances · pago LN · rechazo"]
```

## Ejecuta en la carpeta del repo (Windows)

```powershell
py -3 scripts/economics.py --out results/economics-01
py -3 -m unittest discover -s tests -v
```

Linux: sustituye `py -3` por `python3`. La carpeta indicada puede existir, pero el script rechaza sobreescribir cualquier informe del mismo conjunto. Elige otra ruta para repetir. Las tablas son CSV UTF-8 y se pueden abrir con Excel importando por comas. No se necesitan credenciales ni un tipo de cambio del mercado.

| CSV | Qué calcula | Qué NO demuestra |
|---|---|---|
| fraud | EV incremental, pérdida bruta esperada de la contraparte (sin restitución de fianza) y mínima fianza disuasoria | Probabilidad de detección real |
| jury | Captura y bloqueo independientes vs correlación común extrema, intersección de certificados | BFT implementado o sentencia veraz |
| selection | Sorteo proporcional al capital con reemplazo vs plazas únicas vs conjunto aprobado hipotético | Un voto por ser humano; la mejora de conjunto aprobado se introduce como supuesto |
| fees | Coste relativo de honorarios y beneficio por esfuerzo del jurado | Precios reales ni calidad |
| collusion | Coste hipotético de conseguir firmas adicionales | Precio real de un soborno ni que se pueda comprar una firma |
| fee_farming | Recaudación propia, patrocinio externo, coste de crear caso ficticio | Fraude real, reclamos verificables ni duelos |
| liquidity | Coste de oportunidad simple por sat/día de principal y garantías | Liquidez saliente, HTLC, fees reales |
| evidence | Voto binario independiente vs todos comparten señal, precisión hipotética | Colusión, tres opciones con probabilidades calibradas o evidencia real |
| outcomes | Repartos del principal y conservación contable (incluye pendiente por ausencia de cuórum) | Transacciones firmadas o distribución efectiva |

Las fianzas y honorarios son variables, no recomendaciones de producción. Una garantía bloqueada no equivale a dinero gastado; su coste económico de oportunidad es diferente. No contabilizamos como pérdida principal una transferencia legítima. Las filas buyer/seller usan el mismo beneficio ilícito supuesto para permitir comparar esa sensibilidad; diferencias de coste, entrega de bienes, comisiones reales, falsos positivos y correlación no extrema exigen calibración posterior.

## Ejemplo y criterio de éxito

Bajo dos resultados mutuamente excluyentes, con G=100.000 sats de ganancia incremental ilícita si no hay penalización, D=5.000 de fianza, C=500 de coste incremental y p=probabilidad conjunta de detección y ejecución:

    EV = (1-p)*G - p*D - C

| p | EV |
|--:|--:|
| 50% | +47.000 sats |
| 80% | +15.500 sats |
| 95% | −250 sats |

A p=80%, 24.375 sats dan EV=0; se necesitan 24.376 para EV estrictamente negativo. Esta hipótesis no vale si el atacante conserva el botín además de ser penalizado. El script calcula con fracciones exactas y exporta decimales legibles. Si p=0, ninguna garantía es disuasoria salvo que el coste ya supere la ganancia. No usar estos números para depósitos reales.

Un modelo sin subvención externa no deja beneficios por fabricar una disputa puramente propia y pagar todos sus honorarios, salvo que existan ingresos externos u otros efectos no modelados. Este resultado es contable, no inmunidad contra fraude a terceros. Pagar solo por votar puede incentivar trabajo mínimo, aunque se exija fianza. La identidad pseudónima no demuestra independencia. Las decisiones requieren evidencia, criterios y recursos definidos.

## Qué se comprobó

En Linux con Python 3.12.16: ejecución offline completa, compilación y 18 pruebas unitarias (10 económicas, 8 del runner original). Los nueve CSV se generan localmente. El resumen de referencia está en [economics-baseline.json](economics-baseline.json); repetir con los mismos parámetros devuelve las mismas filas. Los casos con entidades honestas, pruebas objetivas y reparto entero son fixtures, no datos de mercado. El modelo no envía votos ni controla nodos.

## Siguiente fase (Regtest, no mainnet)

1. Verificar entorno aislado con `scripts/lab.py up/setup/status/pay` y comprobar TXID, ruta y saldos reales del lab.
2. Probar escrow 2-de-3 como referencia; crear y ejecutar PSBT con claves de prueba independientes y comparar con 2/3, 4/5, 5/7, 7/10 jurados.
3. Probar LN prefinanciado y hold invoice breve. Registrar cancelación, settlement y expiración. No usar saldos LN como garantía de confiscación automática.
4. Vincular el veredicto acordado a destinos/importes y plazos, evaluar intentos de firma incompatible y apelación previa a la liquidación. No confundir firma de una afirmación con verdad ni imponer una falsa penalización automática.
5. Contrastar economía con evidencia sintética de fraude, coste real de ejecución Regtest y, más adelante, hipótesis de coste externas. Para comparación longitudinal conservar estado de red; para experimentos comparativos usar redes aisladas nuevas.

## Investigación externa (referencias, no dependencias ejecutadas)

- [Outsourcing Adjudication to Strategic Jurors](https://ijcai.org/proceedings/2023/283), simulaciones con esfuerzo y compensación; sus hipótesis excluyen coordinación directa entre jurados.
- [Kleros juror selection research](https://blog.kleros.io/research-topics-in-kleros-juror-selection-blockchain-identity-soulbound-tokens-and-models-of-attack-resistance/): selección con/sin reposición y concentración; no copiar su token.
- [Kleros x402 PoC](https://github.com/kleros/kleros-x402) documenta en testnet dos disputas decididas por un único jurado de IA ocupando tres plazas. Es un caso motivador, no evidencia de fraude mainnet.
- [Mostro bond](https://mostro.network/protocol/pay_bond_invoice.html) y [RoboSats bond](https://learn.robosats.org/docs/bonds/): garantías mediante facturas retenidas, no slashing nativo universal.
- [Diseño de arbitraje y amenaza](arbitration-research.md).

