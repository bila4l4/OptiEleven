<div align="center">

<img src="docs/logo.png" width="96" alt="Logo de OptiEleven">

# OptiEleven

**Windows 11 a punto, con marcha atrás.**
Di qué quieres: un PC más rápido, más espacio, arreglar algo o jugar mejor. Un botón revisa tu PC y dice qué puede mejorar, y los ajustes se pueden deshacer.

[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-0d7a72)](LICENSE)
[![Última versión](https://img.shields.io/github/v/release/bila4l4/OptiEleven?color=0d7a72)](https://github.com/bila4l4/OptiEleven/releases/latest)
[![Pruebas](https://github.com/bila4l4/OptiEleven/actions/workflows/rust.yml/badge.svg?branch=main)](https://github.com/bila4l4/OptiEleven/actions/workflows/rust.yml)
![Windows 11](https://img.shields.io/badge/Windows-11-1a1c1c)
![Rust](https://img.shields.io/badge/Rust-WinUI%203-1a1c1c)

**[Descarga OptiEleven-Setup.exe](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven-Setup.exe)** y ábrelo. O pega esto en PowerShell:

```powershell
irm optieleven.app | iex
```

Web: **[optieleven.app](https://optieleven.app)** · [English](README.md) · Español

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/home-es-dark.webp">
  <img src="docs/screenshots/home-es-light.webp" width="820" alt="La portada de OptiEleven: los ajustes recomendados que faltan, seis botones con lo que quieres hacer, y cómo van ahora el procesador, la gráfica, la memoria y el disco">
</picture>

</div>

## Por qué OptiEleven

- **Se puede deshacer.** Antes del primer cambio guarda el estado original, y **Deshacer cambios** lo devuelve aunque pasen meses. 4 de los 42 ajustes quitan apps y no tienen vuelta atrás: preguntan antes. Mira [qué no se puede deshacer](#qué-no-se-puede-deshacer).
- **Nada cambia solo.** La revisión solo mira. Cada arreglo lo pulsas tú.
- **Es ligero.** En el mismo PC, la 3.0 se abre en 0,3 segundos y usa 49 MB de memoria. La 2.9 tardaba 3,4 segundos y usaba 170 MB.
- **Sin telemetría, sin cuenta y sin anuncios.** El código está aquí, y GitHub construye cada versión a partir de él.

## Qué hace

| | |
|---|---|
| **Inicio** | Pregunta qué quieres hacer, con seis botones grandes: mi PC va lento, no me queda espacio, algo no funciona, quiero jugar mejor, programas, ¿es seguro este archivo? Si va lento, te guía en cuatro pasos. Debajo, lo más importante ahora, el procesador, la gráfica, la memoria y el disco en directo, y **Liberar memoria**. |
| **Revisar y reparar** | Mira los discos, el driver de la gráfica, la velocidad de la memoria, la pantalla, el antivirus y los fallos de los últimos 30 días. Un dibujo marca cada pieza: bien, puede ir mejor o en riesgo. Una IA puede explicar el resultado y responder preguntas. También DISM, SFC, revisión del disco, Windows Update, la Store y la red, DNS con un clic, prueba de velocidad, y por qué se cerró el PC o un juego. |
| **Liberar espacio** | Archivos temporales, restos de actualizaciones y cachés, con su tamaño antes. También archivos grandes, repetidos y qué ocupa el disco. |
| **Optimizar** | Los ajustes de Windows, 42 con los de jugar: rapidez, aspecto, privacidad y apps preinstaladas. **Recomendados** tiene los 20 seguros para casi todos los PC, con un botón para todos. Si una actualización de Windows cambia alguno, OptiEleven te lo enseña. |
| **Juegos** | Encuentra tus juegos de Steam, Epic y GOG y dice a qué calidad mueve tu PC cada uno. **Antes de jugar** cierra lo que elijas mientras juegas y lo devuelve al terminar. **Medir FPS** compara dos partidas y dice qué frena el juego. |
| **Programas** | Instala 107 programas con winget y actualiza los que tienes. **Crear instalador** hace un archivo que instala los tuyos en otro PC. El desinstalador encuentra lo que deja un programa y guarda una copia de lo que quitas. Aquí están también lo que se abre con Windows y las herramientas que Windows esconde. |
| **Protección** | Comprueba un archivo con Microsoft Defender y, con tu clave gratis, con VirusTotal (unos 70 antivirus), mira quién lo firma y te da un número y una palabra. También puede cerrar las ventanas molestas que bloquees y avisarte si algo cambia tus programas de siempre. |
| **Deshacer cambios** | Cada cambio con su fecha, y **Deshacer** en los ajustes. |
| **El icono junto al reloj** | Una ventana pequeña con seis apartados: Inicio, Proteger (análisis rápido de virus), Espacio, Apps (cerrar los programas abiertos), Accesos y Jugar. Desde aquí también enciendes el **medidor sobre el juego**: FPS, gráfica, procesador y memoria en una esquina de la pantalla. Es una ventana aparte que no toca el juego, así que no se ve sobre uno en pantalla completa exclusiva. |

**Ctrl+K** busca ajustes, juegos y problemas («pantalla azul», «disco lleno»). OptiEleven habla español, inglés, francés y árabe, y tiene tema claro y oscuro.

<table>
<tr>
<td><img src="docs/screenshots/check-es-light.webp" alt="Revisar y reparar: un dibujo del PC con un disco en riesgo y los pasos a seguir"></td>
<td><img src="docs/screenshots/games-es-light.webp" alt="Juegos: las portadas, cada una con la calidad que mueve el PC"></td>
<td><img src="docs/screenshots/tweaks-es-light.webp" alt="Optimizar: los ajustes recomendados, cada uno con su interruptor"></td>
</tr>
</table>

Las imágenes son de un PC inventado, con portadas dibujadas.

## Empezar

1. Abre **[OptiEleven-Setup.exe](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven-Setup.exe)**. Si Windows enseña una ventana azul, pulsa **Más información** > **Ejecutar de todas formas** ([por qué](#política-de-firma-de-código)).
2. Di que sí al permiso de administrador. OptiEleven va a `Archivos de programa\OptiEleven` y se abre.
3. Di qué quieres hacer, o pulsa **Revisar y reparar**.

Necesita Windows 11.

**Con el comando.** `irm optieleven.app | iex` abre OptiEleven si está instalado. Si no, descarga el instalador de la última versión, lo compara con `SHA256SUMS.txt` y lo abre. Puedes [leer el script](run.ps1) antes.

**Sin instalar.** Extrae [OptiEleven.zip](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven.zip) y abre `OptiEleven.exe`. Desde esa copia, Windows pide permiso de administrador cada vez.

**Para comprobar una descarga**, compara `Get-FileHash .\OptiEleven-Setup.exe` con `SHA256SUMS.txt` en la [página de la versión](https://github.com/bila4l4/OptiEleven/releases/latest).

### Si vienes de la 2.9

No tienes que hacer nada. La 2.9 se actualiza sola a la 3.0, y si la 3.0 no se abre en tu PC, vuelve la 2.9. La 3.0 puede deshacer los cambios que hizo la 2.9, y conserva tus medidas y tu clave de Claude.

### Actualizaciones

OptiEleven busca una versión nueva una vez al día, la prueba sin que se vea y la instala cuando cierras la ventana. Si la versión nueva no se abre, te quedas con la que tienes. Se quita en **Configuración** > **Actualizarse sola**.

### Un solo aviso de administrador

La ventana no tiene permisos de administrador. Los cambios los hace otro programa, `OptiEleven-Admin.exe`, que solo acepta una lista cerrada. Windows pregunta al instalar. Después, una tarea del Programador de tareas abre ese programa sin preguntar.

Para que pregunte en cada cambio, activa **Configuración** > **Pedir permiso cada vez**. Si tu Control de cuentas de usuario está en **Notificarme siempre**, OptiEleven lo respeta y no crea la tarea. [SECURITY.md](SECURITY.md) explica qué significa (en inglés).

### Línea de comandos

```text
OptiEleven-Console --status                        el estado de cada ajuste, no cambia nada
OptiEleven-Console --preset recommended|advanced   activa lo que está apagado (como administrador)
OptiEleven-Console --profile perfil.json           el archivo que guarda Configuración (como administrador)
```

El programa está en `Archivos de programa\OptiEleven\app`. No pregunta nada, deja fuera lo que no tiene vuelta atrás y no cambia nada si Windows no puede crear un punto de restauración. Cierra antes la ventana. Responde 0 si todo fue bien, 1 si no pudo empezar, 2 sin punto de restauración y 3 si falló un ajuste.

### Desinstalar

Antes, deshaz desde **Deshacer cambios** los ajustes que quieras recuperar: al quitar la app se quedan como están. Después ve a Configuración > Aplicaciones > Aplicaciones instaladas > OptiEleven > **Desinstalar**. Tus preferencias, claves y medidas también se borran.

El historial y las copias para deshacer se quedan en `%ProgramData%\OptiEleven` y `%ProgramData%\OptiEleven.secure`, para que otra instalación pueda deshacer. Borra esas dos carpetas si no las quieres.

## ¿Es seguro?

OptiEleven cambia ajustes del sistema, así que lee antes qué hace cada uno. Esto es lo que te protege:

- Windows crea un punto de restauración antes del primer cambio del día. Si no puede, OptiEleven te pregunta antes de seguir.
- Las copias para deshacer están en una carpeta donde solo escriben los administradores.
- **Configuración** > **Mostrar detalles técnicos** enseña las claves del registro, los servicios y las tareas que cambia cada ajuste.
- Las apps se quitan de una en una, y OptiEleven pregunta antes de cada ajuste sin vuelta atrás.

### Qué no se puede deshacer

- **4 ajustes**: Quitar apps preinstaladas, Quitar Enlace móvil, Quitar apps de Xbox y Desinstalar OneDrive. Tienen un botón **Quitar** en vez de un interruptor. Ningún preset ni perfil los activa.
- **Lo que borra Liberar espacio.** Los archivos grandes y los repetidos van a la Papelera.
- **Los programas que instalas, actualizas o desinstalas.** Lo que el desinstalador quita después va a una copia que puedes restaurar.
- **Las reparaciones.** Son las herramientas de Windows. Tus servidores DNS sí se pueden recuperar.

### Política de firma de código

Las versiones se construyen desde este repositorio con [GitHub Actions](.github/workflows/release.yml), y cada una publica su SHA256. Hemos pedido a [SignPath Foundation](https://signpath.org) la firma de código gratuita. Hasta que la aprueben, las versiones van **sin firmar** y Windows SmartScreen puede avisar. Después irán firmadas con: *Free code signing provided by SignPath.io, certificate by SignPath Foundation.*

- Autores y revisores: [bila4l4](https://github.com/bila4l4)
- Aprobadores: [bila4l4](https://github.com/bila4l4)

### Privacidad

OptiEleven no tiene telemetría. Cada servicio al que se conecta puede ver tu dirección IP, como en cualquier conexión. Son todos estos:

| Cuándo | Quién | Qué recibe |
|---|---|---|
| Una vez al día, o si pulsas **Buscar ahora** | GitHub | Nada de ti ni de tu PC. Se quita en Configuración |
| Permites las portadas en **Juegos** | La tienda de Steam (Valve) y la lista de juegos de GOG | El nombre o el número de un juego, nunca tu hardware |
| Compruebas un archivo con tu clave de VirusTotal | VirusTotal | La huella del archivo (SHA-256), nunca el archivo |
| Preguntas a la IA | Nuestro servidor, o Anthropic con tu clave de Claude | El texto que has visto antes: mira abajo |
| Usas **Programas** | winget y el autor de cada programa | Lo que winget necesita para instalar y actualizar |
| **Red e Internet** está abierta | Tu router, 1.1.1.1 y los servidores DNS de la lista | Una señal, y una pregunta por un nombre |
| Empiezas la prueba de velocidad | speed.cloudflare.com | Datos de prueba |

Un enlace que compruebas se abre en la web de VirusTotal, en tu navegador. Microsoft Defender puede preguntar a la nube de Microsoft por un archivo, y algunas reparaciones (DISM, la Store) descargan de Microsoft, como hace Windows por su cuenta.

**La IA** recibe tu pregunta, la versión de Windows, las piezas del PC, los nombres de los programas que se abren con él y los puntos que encontró la revisión. La app te enseña el texto exacto antes de la primera vez. Tu nombre y el nombre del PC se cambian por `***`. Nunca se envía ningún archivo. La IA no tiene herramientas: no puede ejecutar nada ni añadir un arreglo que la revisión no encontró.

- **Gratis, con nuestro servidor:** 1 informe y 3 preguntas a la semana. El servidor recibe un número al azar de tu instalación, para contarlos, y el informe lo lee una IA de Cloudflare. [Qué guarda](server/README.md) (en inglés).
- **Con tu clave de Claude:** sin límite semanal. Va a Anthropic, que te cobra lo que uses y tiene su propia [política de privacidad](https://www.anthropic.com/legal/privacy).
- **Con la IA que ya usas:** **Copiar para tu IA** copia el informe, para pegarlo en ChatGPT, Gemini o Copilot. OptiEleven no lo envía a ningún sitio.

Windows cifra tus claves para tu usuario. Solo salen del PC en las peticiones a su propio servicio.

## Problemas frecuentes

**SmartScreen o mi antivirus lo bloquea.** Las versiones aún no están firmadas. Pulsa **Más información** > **Ejecutar de todas formas** solo si el archivo viene de github.com/bila4l4/OptiEleven o de optieleven.app, y compara su SHA256 si dudas. No apagues tu antivirus: abre un [aviso de antivirus](../../issues/new?template=antivirus_report.yml) con el nombre de la detección. El instalador para otro PC tampoco está firmado.

**Un ajuste dice que es de tu cuenta.** Has dado la contraseña de otro administrador, así que OptiEleven no puede cambiar lo que es solo de tu cuenta. Lo que es de todo el PC funciona.

**Un juego no sale en la lista.** Los de Riot y Xbox no se encuentran solos. Añádelos a mano.

**Otra cosa.** Abre un [aviso](../../issues/new?template=bug_report.yml) con tu versión de OptiEleven (está en **Configuración**) y la de Windows. Los avisos son públicos. Los problemas de seguridad van en un [aviso privado](https://github.com/bila4l4/OptiEleven/security/advisories/new).

## Comparado con otras herramientas

Algunas herramientas de este tipo son más grandes y veteranas:

- **[WinUtil](https://github.com/ChrisTitusTech/winutil)**: la más popular, con más opciones que ninguna y una comunidad grande.
- **[Win11Debloat](https://github.com/Raphire/Win11Debloat)**: un script ligero para quitar apps preinstaladas y telemetría.
- **[Sophia Script](https://github.com/farag2/Sophia-Script-for-Windows)**: un módulo de PowerShell muy completo, para quien edita scripts a gusto.
- **[Optimizer](https://github.com/hellzerg/optimizer)**: una app en C# con ajustes, limpieza y el archivo hosts.

OptiEleven es para quien quiere revisar el PC, cambiarlo y volver atrás desde una sola ventana. Lo mantiene una persona, así que tiene menos pruebas en equipos reales que esos proyectos.

## Contribuir

Avisos, ajustes y traducciones son bienvenidos. Cada ajuste es un archivo: mira [CONTRIBUTING.md](CONTRIBUTING.md), y [docs/architecture.md](docs/architecture.md) para ver cómo encajan las piezas. Lo que cambió en cada versión está en el [CHANGELOG](CHANGELOG.md).

Para empezar desde una ISO limpia hay una [guía de NTLite](docs/ntlite-guide.es.md).

## Créditos

Iconos: Segoe Fluent Icons (parte de Windows), [Phosphor Icons](https://phosphoricons.com) (MIT) y [Simple Icons](https://simpleicons.org) (CC0). Los FPS se miden con [PresentMon](https://github.com/GameTechDev/PresentMon) (MIT). Los logos son de sus dueños. La lista completa está en [THIRD-PARTY.md](THIRD-PARTY.md).

Hay ideas de [Optimizer](https://github.com/hellzerg/optimizer), [WinUtil](https://github.com/ChrisTitusTech/winutil), [ReviOS](https://revi.cc) y otros.

## Licencia

[MIT](LICENSE). OptiEleven no está afiliado a Microsoft, Valve ni VirusTotal.
