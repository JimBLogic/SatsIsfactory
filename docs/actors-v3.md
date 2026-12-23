# SatsIsfactory · actores v3 (laboratorio sin dinero)

## Qué cambia

En v2 el coordinador generaba y manejaba todas las claves sintéticas en un único proceso. Ahora cada candidato a árbitro, comprador y vendedor arranca **su propio proceso Python** y su propia clave Schnorr BIP340. Solo intercambia mensajes JSON acotados por stdin/stdout: disponibilidad, check-in, acuerdo, declaración de evidencia y voto. El coordinador no recibe las claves privadas ni dispone de RPC de firma arbitraria. Se reutiliza `jury_v2.py` para verificar íntegramente el protocolo.

**No son siete personas ni siete nodos independientes.** Todos son procesos locales de una misma máquina, usuario, software y reloj lógico de prueba. El operador de esa máquina podría inspeccionar memoria, alterar código o sustituir procesos. Los PID se observan durante la prueba, no son una atestación remota. No hay relays, Telegram, UTXO, invoices, sanción automática, fondos reales ni acceso de red.

## Probar en Windows

Tras descargar este repositorio y activar el entorno de Python 3.12:

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
.\.venv\Scripts\python.exe -m unittest discover -s tests -p test_actors_v3.py -v

.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario seller --out actors-seller-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario buyer --out actors-buyer-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario partial --out actors-partial-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario dissent --out actors-dissent-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario no-show --out actors-no-show-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario vote-absence --out actors-absence-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario equivocation --out actors-equivocation-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario insufficient-ready --out actors-insufficient-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario seller --amount-sat 100000000 --out actors-large-01

.\.venv\Scripts\python.exe scripts/actors_v3.py --verify results/actors-seller-01/report.json
```

En Linux/macOS, sustituye `.venv\Scripts\python.exe` por `.venv/bin/python`.
Si omites `--out`, no escribe nada; solo imprime el resultado. Utiliza nombres nuevos para conservar evidencias. La verificación permite volver a evaluar el informe firmado sin los procesos originales ni las claves privadas.

## Arquitectura

| Función | Proceso | Datos exportados |
|---|---|---|
| Coordinador | Principal | Política, clave pública, freeze, seed, panel y snapshot |
| Comprador | Subproceso | Clave pública, firma del acuerdo y hashes sintéticos observados |
| Vendedor | Subproceso | Clave pública, firma del acuerdo y hashes sintéticos esperados |
| Candidatos | 12 o 16 subprocesos | Clave pública, disponibilidad, check-in, votos si son seleccionados |
| Verificador | Puede ejecutarse después | Solo valida el transcript público sintético |

Para 5/7: 14 actores + coordinador = 15 procesos distintos observados. Para 7/10: 18 actores + coordinador = 19. El pool de prueba contiene exactamente los 7+5 / 10+6 invitados; no simula aún la demanda global, miles de candidatos ni disponibilidad real por horas.

El sorteo se efectúa después de las ofertas firmadas, con semilla local. Los modos de comportamiento se asignan **antes del sorteo**. Cada comprador/vendedor valida de nuevo el panel antes de firmar su acuerdo; cada jurado honestamente valida política, roster, check-in propio, panel definitivo, acuerdos y snapshot de evidencia antes de votar. El operador no dicta un resultado a la API del jurado: suministra el dossier firmado.

El protocolo de transporte rechaza mensajes desconocidos, campos inesperados, firmas raw y exportación de claves. Las solicitudes tienen tamaño acotado y espera limitada; se cierran y recogen los subprocesos al terminar. Las credenciales típicas de entorno (por ejemplo API keys o contraseña RPC) no se propagan a los actores, aunque se conserva el entorno básico para arrancar Python. No hay un sandbox de seguridad real frente a código Python malicioso.

## Qué deciden los actores honestos

Dos entregables digitales de prueba: los hashes esperados y observados están firmados por vendedor y comprador respectivamente. Cada jurado aplica la misma política simplificada:

- Coinciden ambos hashes: vendedor 100 %.
- Coincide uno: vendedor 70 %, comprador 30 % (reparto pactado del ejemplo, no una valoración económica calculada).
- No coincide ninguno: comprador 100 %.

Es una regla objetiva para este fixture conocido. **No acredita que unos bytes hayan llegado por una red, ni la autenticidad de una mercancía física, ni la veracidad de una declaración del comprador**. Las firmas muestran autoría e integridad, no verdad. Un caso real requeriría criterios de aceptación firmados antes de financiar, evidencia verificable, protección contra censura y arbitraje objetivo de terceros.

## Escenarios y pronóstico

| Escenario | Comportamiento inyectado antes del sorteo | Qué observar |
|---|---|---|
| seller | Todos honestos, ambos hashes coinciden | VERDICT seller_100 |
| buyer | Todos honestos, ningún hash coincide | VERDICT buyer_100 |
| partial | Todos honestos, un hash coincide | VERDICT seller_70 |
| dissent | La mitad del pool vota deliberadamente contra la regla objetiva | Puede haber cualquier mayoría posible o no quórum; todos los reviews válidos cobran modeladamente |
| no-show | Dos candidatos terminan realmente su proceso antes de devolver check-in | Las reservas permiten seleccionar 7 o 10; no se penaliza su ausencia |
| vote-absence | Muchos candidatos seleccionados terminan realmente antes de devolver voto | Como máximo q-1 votos válidos; NO_QUORUM_TIMEOUT |
| equivocation | Varios candidatos seleccionables firman dos resultados contradictorios | Al menos uno seleccionado; se conserva prueba, excluye voto y no paga ese review; no hay slash automático |
| insufficient-ready | Más de las reservas disponibles terminan antes de devolver check-in | NO_FUNDS; no hay caso, votos ni evidencia de liquidación |

Los fallos de proceso no prueban negligencia humana y no son causa de confiscación. En la variante de disenso, el resultado real del jurado puede diferir del criterio objetivo: eso es precisamente evidencia del riesgo de una mayoría maliciosa, no un fallo de la firma criptográfica.

Honorario de ejemplo: 10.000 sats por review válido (acotado al importe de la prueba si este es menor), incluyendo a los votos minoritarios. No hay ningún cobro; las cantidades se modelan. Las pruebas de recompensas Lightning de v2 siguen separadas.

## Evidencia técnica

15 regresiones de actores v3 ejecutadas con coincurve 21.0.0 real y procesos Python reales en el entorno Linux. Incluyen tres resultados, 5/7 y 7/10, ausencia pre/postselección, disenso, equivocación, unión imposible de contratos distintos, firmas adulteradas, proceso fuera de fase, comandos de exportación prohibidos, exclusión de secretos de entorno y recolección de procesos. Los ocho escenarios pequeños se ejecutaron también individualmente: los tres resultados honestos dieron 7 votos y 70.000 sats modelados; la retirada de dos candidatos se recuperó con reservas; la insuficiencia de readiness impidió crear el caso; la ausencia de voto produjo no quórum; disenso y equivocación dependieron de la selección aleatoria.

En ese entorno de revisión de solo lectura el harness cargó las fuentes exactas en memoria y lanzó subprocesos Python con esa misma fuente. El integrador verificó también la ejecución por ruta de fichero, escritura y nueva lectura del informe en Linux con las 15 pruebas aprobadas. La ejecución Windows de esta extensión no se ha certificado aún. No se repitió Docker ni la prueba de 7 pagos Lightning porque este cambio solo añade la capa de actores sintéticos.

## Siguiente experimento

1. Separar relojes y canales de comunicación con retrasos y pérdidas controlados, con recibos verificables y sin confundir ausencia con culpabilidad.
2. Mantener el panel fijo tras financiar y vincular cada clave pública Nostr con una clave Bitcoin independiente **gestionada en ese proceso**, verificando realmente el script del UTXO y el resultado permitido.
3. Probar liquidación Regtest en el mismo contrato firmado, y conectar recompensas a nodos Lightning distintos o declarar claramente qué partes son fixtures.
4. Incorporar protocolo de azar verificable, fianzas y resistencia Sybil solo cuando puedan verificarse.
