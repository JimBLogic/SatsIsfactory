# CypherLab v2 · economía exacta, competencia y jurados compartidos

**Estado: experimento matemático local, no recomendación financiera, no una prueba de seguridad operativa ni previsión de fraude.** Todos los montos se expresan exclusivamente en sats. Los porcentajes y tasas son hipótesis sustituibles; no se han medido usuarios, tarifas de terceros, disponibilidad real, intención de fraude ni comportamiento de Nostr o de Lightning. Sin red, RPC, claves, fondos, APIs ni dependencias de terceros.

## Ejecutar en Windows

Desde la raíz del repositorio (Python 3.12 o posterior):

```powershell
py -3.12 scripts/economics_v2.py
py -3.12 scripts/economics_v2.py --amount-sat 100000000 --jury 10
py -3.12 scripts/economics_v2.py --jury 7 --pool 100 --bad 20 --turnout 95/100 --malicious-turnout 0 --common-outage 1/1000 --independent-dissent 5/100
py -3.12 scripts/economics_v2.py --amount-sat 50000000 --buyer-bond-bp 100 --seller-bond-bp 100 --operator-bp 2 --wage-sat 10000 --dispute-rate 1/100 --monthly-disputes 29
py -3.12 scripts/economics_v2.py --matrix
py -3.12 -m unittest discover -s tests -p test_economics_v2.py -v
```

En Linux/macOS, sustituir `py -3.12` por `python3`. El comando `--help` explica las opciones. `--jury 1` existe exclusivamente como comparación teórica de un árbitro, no como propuesta CypherLab. `--jury 7` fija 5 firmas; `--jury 10` fija 7. El modelo no elige por sí mismo el umbral de importe para usar una u otra opción.

La salida JSON es determinista: cualquier resultado racional contiene `exact` (numerador/denominador) y `decimal`. El valor decimal es una representación legible de precisión limitada, nunca la base para una decisión interna. La matriz contiene 8 importes × 3 tamaños × 3 tasas de disputa × 3 perfiles de riesgo = **216 escenarios**; 144 corresponden a los diseños de 5/7 y 7/10, 72 al comparador de árbitro único.

### Unidades

- 1 punto básico (bp) = 0,01 %. 2 bp = 0,02 %. Un coste de 10.000 sats sobre 50.000.000 sats equivale a 2 bp.
- `1/100` = probabilidad 1 %. `0.01` funciona también.
- Las comisiones liquidables se redondean hacia arriba a sats enteros; las esperanzas matemáticas pueden tener fracciones de sat.
- `null` significa imposibilidad o ausencia de valor bajo las hipótesis, no que sea gratis.

## Hipótesis iniciales, no resultados empíricos

| Variable | Base experimental |
|---|---:|
| Principal | 50.000.000 sats |
| Jurados elegibles / claves maliciosas | 100 / 10 |
| Asistencia honesta condicional | 90 % |
| Asistencia maliciosa condicional | 100 % |
| Caída común de todo el panel | 0,1 % |
| Evidencia común que induce error | 1 % |
| Disputa por acuerdo | 1 % |
| Trabajo pagado por árbitro que participa | 10.000 sats |
| Selecciones por caso | 7 |
| Comisión de operador | 2 bp |
| Red cooperativa / incremental por disputa | 3.000 / 2.000 sats |
| Presupuesto de routing para jueces | 10 bp sobre salarios, aproximación |
| Fianza partes | 100 bp cada una |
| Coste anual de oportunidad de liquidez | 5 % |
| Bloqueo con/sin disputa | 14/3 días |
| Proporción del principal perdida con decisión errónea | 100 % (estrés conservador) |
| Pérdida irreversible adicional si no hay cuórum | 0 (hipótesis de salida sin pérdida; NO excluye inmovilización) |

Las comisiones de red son variables de escenario, no estimaciones de una fecha real o promesas. Los fondos que inmoviliza un vendedor en inventario, envío o trabajo no quedan modelados automáticamente: la carga estimada de vendedor es un mínimo parcial.

## Qué se puede demostrar por cálculo

### 1. Selección de jueces y posibilidad de bloqueo

La probabilidad de extraer exactamente k claves maliciosas al seleccionar n sin reemplazo de N claves, M malas, es:

```
P(K=k) = C(M,k) C(N−M,n−k) / C(N,n)
P(captura de claves) = sum[P(K=k), k >= q]
```

El modelo cruza esta selección con distribuciones binomiales de asistencia de honestos y maliciosos. Una caída común tiene probabilidad separada c y afecta a todos. Una hipótesis de evidencia engañosa común u hace que todos los asistentes honestos se equivoquen en el mismo sentido. El parámetro de disenso independiente permite repartir entre tres desenlaces preacordados (por ejemplo comprador, vendedor o parcial). Los maliciosos votan coordinadamente por uno de los erróneos; no se simula una intención delictiva real.

Como q > n/2, solo uno de los tres desenlaces puede alcanzar q votos. Se distingue acierto, error y cuórum insuficiente, con suma exactamente 1. Un cuórum no acredita la verdad material. No hay porcentaje objetivo sin datos de evidencia, operadores y jurados.

| Perfil (condicionado a que se dispute) | Panel | Error | Sin cuórum |
|---|---:|---:|---:|
| Base | 1/1 | 10,7992 % | 9,0910 % |
| Base | 5/7 | 0,9861 % | 12,7514 % |
| Base | 7/10 | 0,9903 % | 9,8750 % |
| Caída común 5 % | 5/7 | 0,9377 % | 17,0309 % |
| Caída común 5 % | 7/10 | 0,9417 % | 14,2955 % |
| 30 malas, 80 % asistencia honesta, 10 % evidencia engañosa | 5/7 | 11,5534 % | 58,5413 % |
| Mismo escenario hostil | 7/10 | 10,2541 % | 64,4170 % |

**Hallazgo negativo importante.** En el escenario base, ni siquiera asistencia honesta perfecta permite bajar de 1 % el riesgo de no cuórum de 5/7: las minorías que bloquean con votos opuestos no desaparecen aumentando asistencia. Aumentar jueces a 10 no es automáticamente eficaz. El script calcula el umbral de asistencia exacto sobre una rejilla de 1 bp, o devuelve null si no puede alcanzar la meta.

La preparación previa sí se puede mejorar: a 90 % de asistencia independiente, 7 invitaciones para 7 puestos → 47,83 %; 12 invitaciones para 7 → 99,9459 % (sin caída común). Pero este cálculo solo vale **antes de financiar** y supone candidatos con la asistencia indicada. No sustituir claves de un contrato financiado mediante ninguna promesa del coordinador. La salida de no cuórum debe estar acordada y firmada antes de depositar, sin presumir culpa ni redistribuir automáticamente una propiedad disputada.

Con disenso honesto individual de 1 %, 5 % y 20 %, conservando los otros supuestos de 5/7 base, el no-cuórum sube a 14,1069 %, 20,0603 % y 46,6058 %, respectivamente. El cuello de botella no es solo identidad o asistencia: también lo es evidencia objetiva.

### 2. Economía del servicio y competencia

Caso base de 50.000.000 sats:

| Concepto | Sats |
|---|---:|
| Comisión operador (2 bp) | 10.000 |
| Cuota red cooperativa | 3.000 |
| Cooperativo total | 13.000 |
| Reserva máxima jurados (7 × 10.000) | 70.000 |
| Reserva routing LN | 70 |
| Red incremental disputa | 2.000 |
| Total si hay disputa | 85.070 |
| Esperanza comisión/red al 1 % disputado | 13.720,7 |

La esperanza de coste de 13.720,7 sats no es lo que hay que tener disponible para un caso de 85.070 sats.

El coste de oportunidad es principal/bond inmovilizado × tasa anual × días / 365. Se estiman ambas partes separadamente. Suponiendo 50/50 de comisiones y pérdida errónea, cargas esperadas de comprador y vendedor de aproximadamente 30.839,95 y 9.538,58 sats. Se compara cada una contra costes y pérdidas esperadas de su alternativa. Si solo sale a cuenta a una parte, la hipótesis bilateral no pasa. Ajustar los argumentos `--outside-buyer-cost-sat`, `--outside-seller-cost-sat`, `--outside-buyer-loss-sat`, `--outside-seller-loss-sat` para una alternativa simple; no introducir tasas de proveedores como si fueran medidas.

Competencia, hipótesis de coste fijo 100.000 sats/mes y variable 2.000 sats/acuerdo:

| Margen de servicio | Precio operador | Contribución por acuerdo | Acuerdos/mes para equilibrio |
|---|---:|---:|---:|
| 1 bp | 5.000 sats | 3.000 sats | 34 |
| 2 bp | 10.000 sats | 8.000 sats | 13 |
| 3 bp | 15.000 sats | 13.000 sats | 8 |

El sueldo de árbitros y comisiones de red son pagos a terceros, no ingresos del operador. Si contribución es negativa, aumentar volumen no arregla el déficit. No se estimaron costes reales de infraestructura, licencias, soporte o cumplimiento.

### 3. La paradoja de la disponibilidad

Un pool de 100 claves y 7 puestos requiere 29 disputas/mes para dar dos asignaciones esperadas por clave. Sorteo uniforme en cada disputa, independiente entre casos:

```
E[trabajos] = d·n/N
P(ninguna asignación) = (1−n/N)^d
P(≥2 asignaciones) = 1−P(0)−P(1)
```

Con 29 disputas: 2,03 asignaciones/mes; 12,19 % no reciben ninguna; 61,20 % reciben dos o más. A 10.000 sats/encargo, 20.300 sats brutos esperados. Una revisión de 20 min son 30.000 sats/h de trabajo activo; si cada candidato reserva 20 h/mes, remuneración bruta esperada por hora de disponibilidad de solo 1.015 sats, antes de costes. No es sueldo garantizado.

| Tasa hipotética de disputa | Acuerdos mensuales necesarios |
|---|---:|
| 0,1 % | 29.000 |
| 0,5 % | 5.800 |
| 1 % | 2.900 |
| 2 % | 1.450 |
| 5 % | 580 |

La solución preferida no busca subidas de disputa. Pool común interoperable entre servicios, tareas puntuales legítimas de verificación, turnos cortos y remuneración por trabajo (o reserva acordada) en Lightning. Un juez no seleccionado recupera su stake según las condiciones pactadas; este modelo no implementa ni verifica custodia o liquidación de tal stake.

### 4. Fianza, Sybil y fabricación de disputas

Con ganancia G, fianza confiscable B, probabilidad p de detección de una infracción demostrable, coste C:

```
EV_fraude = (1−p)·G − p·B − C
```

Se calcula la fianza entera mínima que hace EV estrictamente negativo. Ejemplo: G=100.000, B=5.000, p=80 %, C=500 → EV=+15.500 sats; mínimo estricto 24.376 sats. Con p=0 y ganancia neta positiva no hay fianza finita que disuada. Penalizar minorías honestas solo porque discrepan del resultado cambiaría la naturaleza del servicio, no solucionaría la detección.

Sin coste de identidad suficiente, una fianza reembolsable no evita que un actor cree muchas claves. Hipótesis de 100 claves honestas + 10 falsas, 7 puestos, 29 casos, 10.000 sats por trabajo, stake 20.000 por clave, coste anual 5 %, 30 días, esfuerzo 100 sats/asignación y admisión 100/clave: 200.000 sats de liquidez bloqueada, no gastada; EV esperado del actor Sybil ≈ +180.878 sats. No significa que ese ataque exista en un sistema desplegado. Significa que estas reglas económicas aisladas no lo desalientan.

Fabricar una disputa no crea beneficio por cobrar los propios honorarios si el actor paga el 100 % del coste de los jueces y las demás comisiones. Si solo paga el 50 % y controla todos los puestos, sí puede existir ganancia bajo estos supuestos. El modelo separa ambas cosas y rechaza equiparar número de claves con número de personas. Penalizaciones solo basadas en infracciones objetivas, con procedimiento verificable; sin quórum ni silencio de red no son pruebas de infracción.

## Criterios para experimentar con el protocolo

1. **Primero cooperación.** Probar principal custodiado por el contrato, no el operador, acuerdos firmados, dos partes liquidan, pago de red, sin facturar jurado.
2. **Luego prueba antifallo.** Selección de claves antes de financiar; voto 5/7 y 7/10; opositores, ausentes, votos divididos, pérdida de evidencia y caída del operador. Verificar los resultados on-chain por separado.
3. **Sin salida segura no hay caso viable.** Acreditar un camino de recuperación pactado, con límites de tiempo y sin permitir confiscación injustificada; cobrar el servicio no confiere poder unilateral.
4. **Liquidar incentivos LN reales solo con saldo Regtest.** Demostrar fallo parcial, reintentos idempotentes, no doble abono y correspondencia con participación. Las variables del modelo no garantizan la existencia de una primitiva criptográfica de confiscación ni de pago condicionado a la confirmación on-chain.
5. **Hacer ligeras las tarifas y las pruebas.** Medición real de fees y tiempos en laboratorio, nunca estimar tasas de fraude de Regtest; mantener dataset sintético no sensible.
6. **No certificar privacidad de pruebas materiales por sus hashes.** Mitigar correlación y exposición de dirección física antes de que ningún árbitro la reciba.

En resumen: el cálculo exacto permite descartar hipótesis débiles; no convierte probabilidades hipotéticas en seguridad ni demuestra que mercado de árbitros sea viable. La prueba mínima razonable sigue siendo pequeña, Regtest, sin saldo real y con retorno seguro previamente comprobado.

## Evidencia de esta revisión

Python 3.12.16; 26 regresiones unitarias aprobadas, incluida enumeración completa de pequeñas poblaciones y tres desenlaces, verificación de partición exacta y búsqueda del umbral de asistencia. CLI base y matriz ejecutadas; 216 filas. No se arrancó Docker, no se consultó proveedor y no se movieron fondos. Pruebas ejecutadas en memoria con las fuentes completas debido al entorno de solo lectura; en PC local se ejecutan exactamente mediante unittest discovery como arriba.
