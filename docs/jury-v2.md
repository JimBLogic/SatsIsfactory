# Jurado v2: sorteo, firmas y remuneración en sats

**Prototipo de protocolo local — no fondos, no relays ni identidades reales.**
El objetivo es comprobar el recuento y la integridad criptográfica del flujo antes de conectarlo al escrow de Regtest. No demuestra independencia de humanos, verdad física, liquidez Lightning ni finalidad on-chain.

## Inicio rápido

Desde la raíz de la rama del laboratorio (Python 3.12 recomendado):

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
.\.venv\Scripts\python.exe -m unittest discover -s tests -p test_jury_v2.py -v
.\.venv\Scripts\python.exe scripts/jury_v2.py --scenario seller --out jury-v2-seller-01
.\.venv\Scripts\python.exe scripts/jury_v2.py --scenario partial --out jury-v2-partial-01
.\.venv\Scripts\python.exe scripts/jury_v2.py --scenario no-quorum --out jury-v2-timeout-01
.\.venv\Scripts\python.exe scripts/jury_v2.py --scenario equivocation --out jury-v2-equivocation-01
.\.venv\Scripts\python.exe scripts/jury_v2.py --amount-sat 100000000 --scenario buyer --out jury-v2-large-01
.\.venv\Scripts\python.exe scripts/jury_v2.py --verify results/jury-v2-seller-01/report.json
```

En Linux/macOS, sustituye el ejecutable de PowerShell por `.venv/bin/python`. Si omites `--out`, solo se imprime el resultado y no se escribe un informe. El directorio `results/` debe contener un nombre nuevo por ejecución (nunca sobrescribe un informe). `--verify` recalcula el resultado desde las firmas y los eventos; no necesita claves privadas.

## Parámetros experimentales

| Parámetro | Valor por defecto | Interpretación |
|---|---:|---|
| Importe de prueba | 50.000.000 sats | No se bloquea ni se transfieren |
| Jurado mínimo | 5 de 7 | 5 firmas/votos coincidentes |
| Operación grande | 7 de 10 | Umbral provisional 100.000.000 sats, no aceptado como definitivo |
| Reservas invitadas | 5 / 6 | Solo sustitución antes de fijar las claves y financiar |
| Honorario por review completado | 10.000 sats | Modelado, incluso si queda en minoría y aún no hay quórum |
| Fianza de disponibilidad | 20.000 sats | Modelada; no existe confiscación por silencio |
| Resultado parcial | 70% vendedor / 30% comprador | Redondeo entero de sats; suma exacta al principal |

`--fee-sat` y `--bond-sat` permiten variar los incentivos sin modificar el código. Los honorarios son **separados del principal**; falta diseñar y probar el mecanismo de financiación anticipada, el pago Lightning real y el coste de disponibilidad. No se presupone que los honorarios propuestos justifiquen tiempo, fianza o esfuerzo de árbitros.

## Secuencia y límites

1. Política fija importe, tiempos, participantes, quórum, honorarios y opciones de reparto.
2. Candidatos firman disponibilidad y horizonte hasta la fecha de voto; se excluyen claves de las partes y del coordinador. Una firma no demuestra que la persona ni su fianza sean reales.
3. Coordinador firma la lista ordenada de IDs de todas las ofertas. Después se genera una semilla local. La clasificación es reproducible por terceros mediante SHA-256 sobre el dominio, ID de congelación, semilla y clave del candidato; no depende del orden de entrada.
4. Los primeros 12 o 16 candidatos son invitados. Se registran firmas de check-in antes del plazo. Se eligen los primeros 7/10 disponibles, según clasificación. Si faltan, se cancela antes de financiar (`NO_FUNDS`).
5. Comprador y vendedor firman el hash de las condiciones de financiación: claves del panel, distribución permitida, principal y política. La evidencia posterior **no exige otra firma bilateral**, para que una parte adversaria no pueda vetar la disputa. El jurado no cambia tras esta fase.
6. La apertura de disputa congela un hash del dossier sintético. Se firma el snapshot local; **no acredita que el dossier sea completo, veraz, ni que hubiera oportunidad justa de aportar pruebas**. En una evolución real deben validarse manifiestos firmados, acceso simétrico a pruebas minimizadas y testigos de recepción independientes; un coordinador no debe poder silenciar pruebas o elegir varios snapshots a capricho.
7. Votos BIP340 reales con coincurve/libsecp256k1 sobre un evento estructurado como NIP-01, con dominio propio, clave, ID de contrato, hash de dossier, opción y plazo. Se comprueba firma, contexto, participante, fecha firmada y recepción observada localmente.
8. Se esperan todos los votos hasta el cierre; no se anticipa el resultado. Una única opción alcanza 5/7 o 7/10. Se pagan *modeladamente* todos los votos válidos completados, no solo el ganador. Dos votos contradictorios válidamente firmados por la misma clave excluyen ese voto y crean prueba de equivocación. Ningún código confisca fondos.
9. Si no hay quórum, no se presume culpa ni se reparte el principal. La resolución requiere una negociación o vía de expiración/recuperación acordada previamente. **Este módulo no ejecuta esa vía**, no conoce ningún UTXO ni firma ninguna transacción.
10. El informe reconstruye el sorteo, panel, acuerdo, snapshot, votos, recuento, honorarios y prueba de equivocación. Las fechas de recepción incluidas son declaraciones locales; verificar las firmas de los eventos no certifica esas fechas. Tampoco detecta ocultaciones/replays entre múltiples instancias sin un almacenamiento compartido verificable.

### Enlace opcional Nostr ↔ clave pública Bitcoin

La función `demo(..., link_callback=mi_callback)` invoca una función local de confianza durante la ceremonia de selección, con `policy, panel, sign_link`. El callback puede generar claves ECDSA independientes en memoria y solicitar `event = sign_link(nostr_pubkey, bitcoin_pubkey_hex)`, con una correspondencia única por árbitro seleccionado. Después la clave Bitcoin firma `bytes.fromhex(event["id"])` con DER ECDSA (coincurve, `hasher=None`). Se entrega un registro `{"event": event, "onchain_pub": bitcoin_pubkey_hex, "ecdsa_sig_hex": proof.hex()}`. `verify_key_links(policy, panel, links)` comprueba posesión de ambas claves, completitud, unicidad y contexto criptográfico del panel. No demuestra independencia humana ni que el UTXO real utilice dichas claves; ese último paso necesita leer el script y la transacción de financiación. No devuelve claves privadas, no admite firmar tras completarse la ceremonia y no es una frontera de aislamiento contra código Python malicioso. La asociación de claves es sensible; estos eventos locales no se publicarán en relays.

### Salidas de los casos comprobados

| Escenario | 5/7 | Honorarios modelados (5/7) |
|---|---|---:|
| seller | VERDICT: vendedor 100% | 70.000 |
| buyer | VERDICT: comprador 100% | 70.000 |
| partial | VERDICT: vendedor 70% | 70.000 |
| no-quorum | NO_QUORUM_TIMEOUT (4 votos) | 40.000 |
| split | NO_QUORUM_TIMEOUT (7 votos repartidos) | 70.000 |
| equivocation | NO_QUORUM_TIMEOUT (1 voto excluido) | 60.000 |

En 7/10, los tres resultados con quórum y el empate sin quórum remuneran 10 reviews (100.000 sats), la insuficiencia de 6 reviews supone 60.000 sats y una equivocación en el límite supone 90.000 sats. Nunca se activa una confiscación de fianza. La fianza modelada se devuelve también a participantes no seleccionados y ausentes porque no hay prueba objetiva de incumplimiento; si se quisiera sancionar, habría que crear un protocolo separado que probara recepción de convocatoria, ventana, incumplimiento y apelación, con mecanismos de recuperación.

## Riesgos abiertos (no ocultos)

- **Sorteo**: un coordinador puede excluir ofertas, escoger otra semilla, o publicar distintos congelados. Hashes reproducibles no equivalen a azar imparcial. Evolución: compromiso público de roster y ronda futura de un sistema de azar auditable, prueba de inclusión/consistencia y verificación independiente antes de firmar.
- **Sybil / colusión**: cada clave es distinta, pero no necesariamente cada persona. Ni una fianza ni CAPTCHA garantizan independencia. Estudiar admisión, incentivos, reputación y concentración sin imponer datos reales al comprador.
- **Ausencia**: no hay prueba criptográfica universal de que un árbitro guardó silencio. Una desconexión del operador podría ocultar votos. Solo se conserva prueba objetiva de dos votos válidos incompatibles sobre el mismo caso; la sanción no está implementada.
- **Privacidad**: este informe es sintético, no contiene PII, claves privadas ni medios. En producción, no se debe reutilizar esta publicación íntegra en relays públicos; la selección de eventos y los hashes aún pueden filtrar patrones. Usar compromisos salados y evidencia redactada fuera de la vista del coordinador, con controles de acceso.
- **Escrow**: el quorum es un recuento local, no una firma Bitcoin. Para impedir drenaje arbitrario por un panel malicioso y garantizar recuperación deben diseñarse transacciones/políticas previamente vinculadas a los únicos repartos autorizados y una salida de bloqueo/no quórum.
- **Fee farming**: se remunera el trabajo formal de revisión, no la verdad; dos operadores coordinados pueden crear casos falsos. Hace falta medir coste de abrir disputa, exposición y antiabuso sin penalizar reclamaciones honestas. La remuneración del modelo no prueba esfuerzo humano.
- **Finalidad**: Lightning no permite asumir que una invoice se liquidará automáticamente cuando confirme una transacción on-chain. La integración debe verificar evidencia y prevenir pagos repetidos, y se mantendrá en Regtest hasta demostrarlo.

## Evidencia técnica

26 regresiones ejecutadas con coincurve 21.0.0 real en Python 3.12; también se ejecutó el CLI sin exportación para los seis escenarios en 5/7 y 7/10 (12 casos). El módulo no necesita Docker para la parte de voto firmado. No se probaron en esta fase la escritura del informe desde CLI, un relay Nostr, los UTXO, las facturas Lightning ni un beacon distribuido. Ejecuta las órdenes de inicio rápido en tu PC para comprobar la escritura/lectura y luego la integración con Regtest.

La fuente de serialización y firma es la especificación [NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md). El kind 20089 se utiliza **solo localmente** y no se presenta como estándar Nostr asignado. El código no copia código de terceros.
