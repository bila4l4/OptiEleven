<div align="center">

<img src="docs/logo.png" width="96" alt="Logo de OptiEleven">

# OptiEleven

**Windows 11 a punto, con marcha atrás.**

Di qué quieres: un PC más rápido, más espacio, arreglar algo o jugar mejor. Un botón revisa tu PC y dice qué puede mejorar, y los ajustes se pueden deshacer.

<a href="https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven-Setup.exe"><img src="https://img.shields.io/badge/Descargar_para_Windows_11-0d7a72?style=for-the-badge" height="44" alt="Descargar para Windows 11"></a>

O pega esto en PowerShell:

```powershell
irm optieleven.app | iex
```

[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-0d7a72)](LICENSE)
[![Última versión](https://img.shields.io/github/v/release/bila4l4/OptiEleven?color=0d7a72)](https://github.com/bila4l4/OptiEleven/releases/latest)
[![Pruebas](https://github.com/bila4l4/OptiEleven/actions/workflows/rust.yml/badge.svg?branch=main)](https://github.com/bila4l4/OptiEleven/actions/workflows/rust.yml)
![Windows 11](https://img.shields.io/badge/Windows-11-1a1c1c)
![Rust](https://img.shields.io/badge/Rust-WinUI%203-1a1c1c)

[Qué hace](#qué-hace) · [Instalar](#empezar) · [¿Es seguro?](#es-seguro) · [Privacidad](#privacidad) · [Problemas](#problemas-frecuentes) · [Contribuir](#contribuir)

**[optieleven.app](https://optieleven.app)** · [English](README.md) · Español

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

<table>
<tr>
<td width="56%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/check-es-dark.webp"><img src="docs/screenshots/check-es-light.webp" alt="Revisar y reparar: cuántas cosas están en riesgo, pueden mejorar o van bien, cada pieza del PC, y un disco que falla con los pasos a seguir"></picture></td>
<td>

### Revisa tu PC

Un botón mira los discos, el driver de la gráfica, la velocidad de la memoria, la pantalla, el antivirus y los fallos de los últimos 30 días.

Cada pieza lleva una marca: bien, puede ir mejor o en riesgo. Lo que no puede esperar va primero, con su arreglo al lado. Una IA puede explicar el resultado y responder preguntas.

</td>
</tr>
<tr>
<td width="56%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/games-es-dark.webp"><img src="docs/screenshots/games-es-light.webp" alt="Juegos: las portadas, cada una con la calidad que mueve el PC"></picture></td>
<td>

### Juega mejor

Encuentra tus juegos de Steam, Epic y GOG y dice a qué calidad mueve tu PC cada uno.

**Antes de jugar** cierra lo que elijas mientras juegas y lo devuelve al terminar. **Medir FPS** compara dos partidas y dice qué frena el juego.

</td>
</tr>
<tr>
<td width="56%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/tweaks-es-dark.webp"><img src="docs/screenshots/tweaks-es-light.webp" alt="Optimizar: los ajustes recomendados, cada uno con su interruptor"></picture></td>
<td>

### Ajusta Windows, y vuelve atrás

42 ajustes con los de jugar: rapidez, aspecto, privacidad y apps preinstaladas. **Recomendados** tiene los 20 seguros para casi todos los PC, con un botón para todos.

Si una actualización de Windows cambia alguno, OptiEleven te lo enseña. **Deshacer cambios** tiene cada cambio con su fecha.

</td>
</tr>
<tr>
<td width="56%"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/file-es-dark.webp"><img src="docs/screenshots/file-es-light.webp" alt="Comprobar un archivo: un número, una palabra, y lo que dicen Microsoft Defender, VirusTotal y la firma"></picture></td>
<td>

### Saber si un archivo es seguro

Pregunta a Microsoft Defender y, con tu clave gratis, a VirusTotal (unos 70 antivirus), mira quién lo firma y te da un número y una palabra.

</td>
</tr>
</table>

**Y además:**

| | |
|---|---|
| **Liberar espacio** | Archivos temporales, restos de actualizaciones y cachés, con su tamaño antes. Archivos grandes, repetidos y qué ocupa el disco. |
| **Reparar** | DISM, SFC, revisión del disco, Windows Update, la Store y la red, DNS con un clic, prueba de velocidad, y por qué se cerró el PC o un juego. |
| **Programas** | Instala 107 programas con winget y actualiza los que tienes. **Crear instalador** hace un archivo que instala los tuyos en otro PC. El desinstalador encuentra lo que deja un programa y guarda una copia de lo que quitas. |
| **Protección** | Cierra las ventanas molestas que bloquees y te avisa si algo cambia tus programas de siempre. |
| **El icono junto al reloj** | Una ventana pequeña para liberar memoria, buscar virus, cerrar programas y jugar. Desde aquí también enciendes el **medidor sobre el juego**: FPS, gráfica, procesador y memoria en una esquina. No toca el juego, así que no se ve sobre uno en pantalla completa exclusiva. |

**Ctrl+K** busca ajustes, juegos y problemas («pantalla azul», «disco lleno»). OptiEleven habla español, inglés, francés y árabe, y tiene tema claro y oscuro.

<div align="center"><img src="docs/screenshots/demo-en-dark.webp" width="820" alt="Liberar memoria desde la ventana pequeña, sus otros apartados, y deshacer un cambio"></div>

Las imágenes son de un PC inventado, con portadas dibujadas.

## Empezar

1. Abre **[OptiEleven-Setup.exe](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven-Setup.exe)**. Si Windows enseña una ventana azul, pulsa **Más información** > **Ejecutar de todas formas** ([por qué](#política-de-firma-de-código)).
2. Di que sí al permiso de administrador. OptiEleven va a `Archivos de programa\OptiEleven` y se abre.
3. Di qué quieres hacer, o pulsa **Revisar y reparar**.

Necesita Windows 11.

**Con el comando.** `irm optieleven.app | iex` abre OptiEleven si está instalado. Si no, descarga el instalador de la última versión, lo compara con `SHA256SUMS.txt` y lo abre. Puedes [leer el script](run.ps1) antes.

**Sin instalar.** Extrae [OptiEleven.zip](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven.zip) y abre `OptiEleven.exe`. Desde esa copia, Windows pide permiso de administrador cada vez.

**Para comprobar una descarga**, compara `Get-FileHash .\OptiEleven-Setup.exe` con `SHA256SUMS.txt` en la [página de la versión](https://github.com/bila4l4/OptiEleven/releases/latest).

Las actualizaciones, el permiso de administrador, la línea de comandos y cómo desinstalar están en el **[manual](docs/manual.es.md)**.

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

Las versiones se construyen desde este repositorio con [GitHub Actions](.github/workflows/release.yml), y cada una publica su SHA256. Por ahora las versiones van **sin firmar** y Windows SmartScreen puede avisar. Compara el SHA256 de tu archivo con el de la versión publicada.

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

**La IA** recibe tu pregunta, la versión de Windows, las piezas del PC, los nombres de los programas que se abren con él y los puntos que encontró la revisión. La primera vez, la app te dice qué tipo de datos salen y espera tu sí. El texto exacto de cada informe se queda en tu PC, en **Deshacer cambios**, para que lo veas después de enviarlo. Tu nombre y el nombre del PC se cambian por `***`. Nunca se envía ningún archivo. La IA no tiene herramientas: no puede ejecutar nada ni añadir un arreglo que la revisión no encontró.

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

Avisos, ajustes y traducciones son bienvenidos, en español o en inglés. Cada ajuste es un archivo: mira [CONTRIBUTING.md](CONTRIBUTING.md) (en inglés). Para ideas y preguntas están las [conversaciones](https://github.com/bila4l4/OptiEleven/discussions).

Para probar la ventana con un PC inventado, que no cambia nada en el tuyo, hace falta [Rust](https://rustup.rs):

```powershell
cargo run --manifest-path rs/Cargo.toml -p optieleven-app --features optieleven-app/demo -- --demo
```

| Carpeta | Qué tiene |
|---|---|
| [`rs`](rs) | La app, en Rust: la ventana, el programa de administrador, el icono, el instalador y lo que comparten |
| [`OptiEleven`](OptiEleven) | Los ajustes y los idiomas, un archivo cada uno, y la app de la 2.9 |
| [`server`](server) | La IA gratis, que funciona en Cloudflare |
| [`docs`](docs) | La web, el [manual](docs/manual.es.md) y [cómo encajan las piezas](docs/architecture.md) (en inglés) |
| [`tests`](tests) | Las pruebas de la ventana, de instalar y de actualizar, que se hacen en GitHub |

Lo que cambió en cada versión está en el [CHANGELOG](CHANGELOG.md).

Para empezar desde una ISO limpia hay una [guía de NTLite](docs/ntlite-guide.es.md).

## Créditos

Iconos: [Solar](https://www.figma.com/community/file/1166831539721848736) de 480 Design ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), Segoe Fluent Icons (parte de Windows), [Phosphor Icons](https://phosphoricons.com) (MIT) y [Simple Icons](https://simpleicons.org) (CC0). Los FPS se miden con [PresentMon](https://github.com/GameTechDev/PresentMon) (MIT). Los logos son de sus dueños. La lista completa está en [THIRD-PARTY.md](THIRD-PARTY.md).

Hay ideas de [Optimizer](https://github.com/hellzerg/optimizer), [WinUtil](https://github.com/ChrisTitusTech/winutil), [ReviOS](https://revi.cc) y otros.

## Licencia

[MIT](LICENSE). OptiEleven no está afiliado a Microsoft, Valve ni VirusTotal.
