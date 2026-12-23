# Arranca CypherLab desde tu PC Windows

**Regtest real, no simulación de protocolo.** El daemon Bitcoin Core valida y mina bloques locales; LND crea canales, firma transacciones de financiación y usa HTLC, onion routing y facturas BOLT11. Las claves, direcciones y fondos son de una cadena ficticia separada. No conectar a mainnet ni cambiar flags para convertir esta configuración en producción.

## Versiones y procedencia (revisado 22/12/2026)

- Bitcoin Core **32.1** ([release oficial](https://github.com/bitcoin/bitcoin/releases/tag/v32.1)). Imagen de prueba **comunitaria** `bitcoin/bitcoin:32.1` ([Docker Hub](https://hub.docker.com/r/bitcoin/bitcoin), [receta de build](https://github.com/willcl-ark/bitcoin-core-docker/blob/master/32.1/Dockerfile)). No es una imagen oficial del proyecto Bitcoin Core. Se usa solo en este lab.
- LND **v0.21.8-beta** ([release](https://github.com/lightningnetwork/lnd/releases/tag/v0.21.8-beta), [imagen Lightning Labs](https://hub.docker.com/r/lightninglabs/lnd/tags)). Es una versión de distribución normal, no RC: se publicó el 11/11. v0.22.0-beta salió el 18/12, por lo que conservamos la anterior línea mantenida durante la ventana prudencial de siete días. Revisar notas y advisories antes de actualizar. Las etiquetas están fijadas por versión, no por digest; el primer run debe registrar los digests reales. La primera reproducción Windows en Regtest pasó; consultar v2-validation.md y los límites.
- [Guía Docker LND](https://github.com/lightningnetwork/lnd/blob/v0.21.8-beta/docker/README.md) y [configuración LND](https://github.com/lightningnetwork/lnd/blob/v0.21.8-beta/sample-lnd.conf).
- [Especificación Lightning BOLTs](https://github.com/lightning/bolts): referencia del protocolo interactuado realmente, no una dependencia que deba compilarse.

## 1. Prepara tu equipo

En tu **PC personal**: Docker Desktop con WSL2 en marcha, Python 3 (comprobar `py -3 --version`; si en tu instalación se llama `python`, sustituir `py -3` por `python`). No necesitas Polar, GitHub Actions, ni una wallet de Bitcoin real. No uses un equipo del trabajo.

Abre PowerShell en la carpeta donde descomprimiste o clonaste los archivos del laboratorio. No se necesitan submódulos.

```powershell
docker version
docker compose version
py -3 --version
docker compose config --quiet
```

## Opcional: prueba la economía antes de Docker

```powershell
py -3 scripts/economics.py --out results/economics-01
```

[Guía del simulador](economics.md). No toca el ledger y no requiere Docker ni acceso a red.

## 2. Arranca y prueba una misión cada vez

```powershell
py -3 scripts/lab.py up
py -3 scripts/lab.py setup
py -3 scripts/lab.py status
py -3 scripts/lab.py pay
```

- `up`: revisa Compose, arranca Bitcoin Core y cuatro LND, comprueba red interna y Regtest.
- `setup`: mina bloques para madurar recompensas, abona hasta 500.000 sats ficticios a Buyer y Router si necesitan fondos, abre dos canales de 200.000 sats y espera ruta. No paga facturas.
- `status`: muestra la subred Docker real, la cadena, versiones LND, balances y canales.
- `pay`: crea una factura **BOLT11 de Regtest** para Seller, de 10.000 sats, valida destino/importe y red, hace un intento con comisión máxima de 100 sats ficticios, exige receptor liquidado, emisor SUCCEEDED y dos saltos. Verifica los outputs de financiación on-chain y devuelve evidencias. No recibe facturas externas ni reintenta automáticamente.
- `stop`: para los contenedores sin borrar volúmenes.

Cada ejecución de `pay` genera una nueva factura de prueba; no repetir ante un error ambiguo sin revisar el hash. Todos los comandos pasan por el proyecto Docker `cypherlab-regtest` y el fichero local, no por otros nodos.

Para comprobar que las imágenes usadas coinciden con las que descargaste:

```powershell
docker compose images
docker image inspect bitcoin/bitcoin:32.1 --format '{{json .RepoDigests}}'
docker image inspect lightninglabs/lnd:v0.21.8-beta --format '{{json .RepoDigests}}'
docker compose ps
```

## 3. Evidencia de funcionamiento

Cuando se complete `pay`, el objetivo es ver un JSON con:

- Cadena `regtest`, versión Bitcoin y cuatro versiones LND.
- Identificador de pago, importe, comisión y ruta Buyer → Router → Seller.
- Dos TXIDs de financiación, bloque, confirmaciones, índice de output, tipo de script y cantidad.
- Saldos de canales antes/después, incluyendo huellas públicas de los nodos.
- Estado final `SETTLED_TWO_HOP`. Solo sale si las partes verifican lo anterior.

Para comprobar manualmente un identificador de financiación impreso en el informe:
```powershell
docker compose exec -T bitcoin bitcoin-cli -regtest -rpcuser=cypherlab -rpcpassword=regtest-only-not-a-real-secret getrawtransaction <TXID_REGTEST> true
```
Sustituye el marcador por el TXID real de tu prueba. Verás inputs, witness cuando proceda y outputs. No tendrás que exportar claves privadas.

Un pago validado por Core y LND demostraría las reglas criptográficas concretas que empleamos en Regtest. No demuestra que una dirección `bcrt1...` funcione en mainnet: en mainnet se usarían direcciones, UTXOs, parámetros de red y liquidez de mainnet, con las correspondientes firmas válidas. Las pruebas no miden todavía latencia pública, seguridad operativa de fondos, comisiones reales, comportamiento hostil de peers ni todas las activaciones/variantes de scripts y canales. No cambiar flags para asumir que este proyecto sea apto para capital real.

## 4. Detén sin perder progreso

```powershell
py -3 scripts/lab.py stop
```

Al volver, ejecuta `up` y después `status`. `setup` detecta canales activos o pendientes del baseline y no vuelve a financiarlos; puede minar más bloques ficticios. El script no ejecuta `down -v`, no borra wallets ni publica puertos. El nodo Adversary no tiene canales en la primera misión.

## 5. Validación realizada y pendiente

- Python: compilación, CLI help y 8 pruebas unitarias de las barreras de seguridad; PASS en Linux gestionado el 22/12/2026.
- YAML: lectura, nombres de 5 servicios/volúmenes aislados, sin puertos, parámetros Regtest y hash de credencial de ejemplo verificados estáticamente.
- Docker E2E Regtest: primer ensayo Windows confirmado; es un laboratorio aislado, no una garantía de producción. Consulta v2-validation.md.
- Comprobaciones locales antes de la misión: `py -3 -m unittest discover -s tests -v` y `docker compose config --quiet`.

Si falla: `docker compose ps`, `docker compose logs --tail 100 bitcoin buyer router seller adversary`. Comparte solo fragmentos no sensibles. Nunca macaroons, semillas, claves ni dumps completos.
