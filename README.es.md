<div align="center">

<img src="docs/logo.png" width="96" alt="Logo de OptiEleven">

# OptiEleven

**Tu Windows 11, en un solo sitio.**
Limpia, libera memoria, ajusta la privacidad y el rendimiento, instala apps y repara Windows. Ves cada ajuste antes de aplicarlo, y casi todos se pueden deshacer.

[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-0d7a72)](LICENSE)
[![Última versión](https://img.shields.io/github/v/release/bila4l4/OptiEleven?color=0d7a72)](https://github.com/bila4l4/OptiEleven/releases/latest)
[![Compilación y tests](https://github.com/bila4l4/OptiEleven/actions/workflows/release.yml/badge.svg?branch=main)](https://github.com/bila4l4/OptiEleven/actions/workflows/release.yml)
![Windows 11](https://img.shields.io/badge/Windows-11-1a1c1c)
![PowerShell 5.1](https://img.shields.io/badge/PowerShell-5.1-1a1c1c)

**[Descarga OptiEleven-Setup.exe](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven-Setup.exe)**, ábrelo y aparece el panel. O pega esto en PowerShell:

```powershell
irm optieleven.app | iex
```

También hay un [zip](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven.zip) que no necesita instalación. Web: **[optieleven.app](https://optieleven.app)**

[English](README.md) · Español

<img src="docs/demo.gif" width="800" alt="Demo de OptiEleven: la ventana junto al reloj sobre el panel. Al pulsar Liberar memoria el 11 del logo despega y la memoria en uso baja del 71 al 54 por ciento">

</div>

## Por qué OptiEleven

- **Ves antes de aplicar.** Cada ajuste enseña los valores del registro, servicios y tareas que cambia, con el valor de ahora y el de después: pulsa *Más info* en un ajuste con el interruptor **Mostrar detalles técnicos** activado (abajo del menú; algunos mensajes lo llaman *Modo experto*).
- **Los ajustes se pueden deshacer.** La primera vez que aplicas un ajuste se guarda cómo estaba, y **Historial** puede deshacerlo aunque hayan pasado meses. 6 de los 61 ajustes quitan apps o componentes de Windows y no se pueden deshacer desde el panel; están marcados como *Sin vuelta atrás*. Mira [qué no se puede deshacer](#qué-no-se-puede-deshacer).
- **Las tareas del PC en un solo sitio.** Liberar memoria, limpiar el disco, instalar apps, arreglar la red y reparar Windows sin buscar por Configuración.
- **Sin telemetría propia.** Es PowerShell + WPF. Los scripts están en texto plano junto al exe, así que puedes leer lo que ejecutas.

## Qué hace

| | |
|---|---|
| **Inicio** | Una nota de 0 a 100 para tu PC, repartida en privacidad, rendimiento, espacio y arranque. Pasa el ratón para ver el detalle y pulsa para arreglarlo. Debajo, **¿Qué quieres hacer?** enseña en palabras normales lo que sabe hacer el panel: jugar mejor, un Windows más ligero, hacer sitio y arreglar problemas. **Liberar memoria** libera RAM y temporales con un clic, sin cambiar ningún ajuste. |
| **Revisar mi PC** | Un botón busca virus (con Windows Defender), archivos basura, programas que frenan el arranque, fallos recientes y archivos raros, y enseña un plan. Nada cambia hasta que pulsas **Arreglar lo marcado**. Con tu propia clave de Claude, una IA opcional explica el resultado y responde preguntas. |
| **Optimizar** | Ajustes de rendimiento, latencia y juegos, **Sesión de juego** (cierra lo que sobra mientras juegas y lo devuelve al terminar), ajustes por juego (**Mis juegos**), **Medir FPS** (los FPS de un juego antes y después de un cambio, y qué lo frena), **¿Lo mueve mi PC?** (los requisitos de un juego junto a tu equipo) y apps de inicio. |
| **Privacidad** | Telemetría, anuncios y sugerencias, Copilot y Recall, historial de actividad, Bing en Inicio y servicios de diagnóstico. |
| **Limpiar** | Temporales, restos de actualizaciones, cachés y volcados, con lo que ocupa cada cosa; **archivos grandes y repetidos**, con las descargas que olvidaste, que van a la papelera; un árbol de **espacio en disco** como WinDirStat; quitar apps preinstaladas; y un **desinstalador** que ejecuta el de cada programa y luego busca lo que ha dejado (carpetas, registro, servicios, tareas, accesos directos, reglas del firewall), con una copia para restaurarlo. |
| **Instalar** | Más de 100 apps con winget, con sus logos y actualizar todo, o un instalador de un solo archivo para otro PC. |
| **Red** | DNS con un clic (Cloudflare, Google, Quad9), latencia, test de velocidad y una prueba de lag que dice si los cortes están en tu casa o fuera. |
| **Reparar** | DISM + SFC, comprobar disco, restablecer la red, Windows Update y la Store, caché de iconos e informe de batería. **Cierres y reinicios** dice en claro por qué se cerró un juego o se reinició el PC. |
| **Sistema** | El hardware de tu PC, con una **Revisión para jugar** (Hz y cable de la pantalla, módulos y velocidad de la memoria, fecha del driver de la gráfica, estado de los discos), ajustes de Windows Update, interfaz y servicios, **Comprobar archivo** (SHA-256, VirusTotal y análisis con Defender), copias y perfiles. |
| **Historial** | Cada cambio con su fecha, qué cambió antes y después, y deshacer para los ajustes. |
| **Búsqueda** | **Ctrl+K** encuentra cualquier herramienta, ajuste, reparación o app para instalar, por su nombre o por lo que te pasa («pantalla azul», «disco lleno»). |
| **El icono junto al reloj** | Una ventana pequeña con la memoria en uso dentro de nuestro logo. Lo pulsas y despega: **Boost** cierra las apps que elijas, libera memoria y borra temporales, y vuelve a abrir las apps cuando quieras. También enseña lo que está abierto para cerrarlo, puede liberar memoria solo cuando está casi llena y tiene accesos a lo demás. Arranca con Windows si instalaste OptiEleven; clic derecho > **Salir de OptiEleven** lo cierra todo. |

61 ajustes con su nivel de riesgo y dos presets: *Recomendado* (seguro para casi cualquier PC) y *Avanzado*. En español e inglés, claro y oscuro.

<table>
<tr>
<td><img src="docs/screenshots/privacy.png" alt="Página de privacidad con un ajuste abierto que enseña lo que cambia"></td>
<td><img src="docs/screenshots/cleanup.png" alt="Página de limpieza con el espacio que se puede liberar"></td>
<td><img src="docs/screenshots/uninstall.png" alt="Desinstalador con lo que ha dejado un programa, lo seguro marcado"></td>
</tr>
</table>

## Comparado con otras herramientas

OptiEleven no es la primera herramienta de este tipo, y algunas son mucho más grandes y veteranas:

- **[WinUtil](https://github.com/ChrisTitusTech/winutil)**: la más popular, con un catálogo grande de apps (winget y Chocolatey), ajustes, arreglos y opciones de Windows Update. Elígela si quieres el mayor número de opciones y una comunidad grande.
- **[Win11Debloat](https://github.com/Raphire/Win11Debloat)**: un script ligero centrado en quitar apps preinstaladas y telemetría. Elígelo para un debloat rápido y automatizable.
- **[Sophia Script](https://github.com/farag2/Sophia-Script-for-Windows)**: un módulo de PowerShell muy completo para afinar Windows, para quien no tiene problema en editar un script.
- **[Optimizer](https://github.com/hellzerg/optimizer)**: una app en C# con ajustes, limpieza y edición del archivo hosts.

OptiEleven se centra en otra cosa: ver el cambio exacto antes de hacerlo, un historial con fechas en el que los ajustes se deshacen uno a uno, y las tareas de siempre (memoria, espacio en disco, limpieza, reparaciones) en una app con aspecto nativo. Es nueva y la mantiene una sola persona, así que tiene menos opciones y menos pruebas en equipos reales que esos proyectos.

## Empezar

1. Abre **[OptiEleven-Setup.exe](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven-Setup.exe)**. Si Windows enseña una ventana azul (el archivo aún no está firmado), pulsa **Más información** > **Ejecutar de todas formas**. Acepta el aviso de administrador: OptiEleven se instala en `Archivos de programa\OptiEleven`, con un acceso directo en el menú Inicio, y se abre. Es la única vez que Windows pregunta: después el panel y el icono junto al reloj se abren sin aviso ([cómo](#un-solo-aviso-de-administrador)).

   ¿Prefieres el comando? Clic derecho en el botón Inicio → **Terminal**, pégalo y pulsa Enter:

   ```powershell
   irm optieleven.app | iex
   ```

   Descarga la última versión en `%LOCALAPPDATA%\OptiEleven`, la comprueba con el `SHA256SUMS.txt` de la release y la abre. Con tu permiso pasa a `Archivos de programa\OptiEleven`, como con el instalador. Si lo vuelves a ejecutar, la actualiza. Si quieres, [lee el script](run.ps1) antes; es corto.

   ¿Prefieres no instalar nada? **[Descarga OptiEleven.zip](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven.zip)**, descomprímelo donde quieras y haz doble clic en **`OptiEleven.exe`**. Es un lanzador pequeño que ejecuta `OptiEleven.ps1` de la misma carpeta. Si el exe está bloqueado, `OptiEleven.cmd` hace lo mismo.

   Para comprobar un archivo antes, compara `Get-FileHash .\OptiEleven-Setup.exe` (o el zip) con `SHA256SUMS.txt` en la [página de la release](https://github.com/bila4l4/OptiEleven/releases/latest). Ejecútalo en la carpeta del archivo; da igual que las letras salgan en mayúsculas o minúsculas. Demuestra que la descarga es el archivo publicado; no es una firma.
2. Empieza por **Inicio**: pulsa **Revisar mi PC** o elige lo que quieres hacer.
3. Para aplicar ajustes, actívalos, revisa la hoja de cambios y pulsa **Aplicar cambios**. El panel te ofrece antes un punto de restauración. Reinicia si te lo pide.

Requisitos: Windows 11 22H2 o posterior. PowerShell 5.1 y .NET ya vienen con Windows. Sin permisos de administrador el panel se abre en solo lectura, así que puedes mirar sin riesgo: rechaza el aviso de administrador. `OptiEleven.exe` también se abre en solo lectura si lo rechazas; `OptiEleven.cmd` no se abre.

Si Windows pide la contraseña de otro administrador, OptiEleven se ejecuta con esa cuenta. Lo dice al abrirse, y no cambia ni da por aplicado lo que es solo de tu cuenta, como algunos ajustes, tus programas de arranque y tus temporales. Lo de todo el PC funciona como siempre.

### Un solo aviso de administrador

Windows pregunta una vez, la primera. Con ese permiso OptiEleven se copia a `Archivos de programa\OptiEleven`, donde otros programas sin permisos de administrador no pueden cambiarlo, y crea una tarea en el Programador de tareas que lo abre como administrador. La tarea solo abre esa copia, en una de sus páginas o para un Boost, y solo tu usuario puede iniciarla.

Si prefieres que pregunte siempre, apaga **Abrir sin pedir permiso cada vez** en el menú del engranaje. Si tienes el Control de cuentas de usuario al máximo (**Notificarme siempre**), OptiEleven lo respeta y no crea la tarea. Una copia abierta desde una carpeta tuya (el zip) se queda donde está y pregunta como siempre.

### Línea de comandos

Mira el estado de cada ajuste en tu PC sin cambiar nada:

```text
PS> .\OptiEleven.ps1 -Status
Category    Tweak                             Risk     Presets Applied
--------    -----                             ----     ------- -------
Privacy     Minimal telemetry                 Safe     R,A     no
Privacy     No ads or suggestions             Safe     R,A     no
Privacy     No Copilot or Recall              Safe     R,A     no
...
```

Otras opciones:

```powershell
.\OptiEleven.ps1 -Status                         # estado de cada ajuste, no cambia nada
.\OptiEleven.ps1 -Preset Recomendado -NoGui      # aplica un preset sin interfaz (admin); no pregunta nada, mira abajo
.\OptiEleven.ps1 -Config perfil.json -NoGui      # aplica un perfil exportado (admin)
.\OptiEleven.ps1 -Page cleanup                   # abre directamente una página (el id de su tool.json)
```

### Desinstalar

Deshaz antes los ajustes que quieras recuperar (desde **Historial**, o desactívalos y aplica): al quitar la app se quedan como están.

**Si usaste OptiEleven-Setup.exe o el comando:** Configuración > Aplicaciones > Aplicaciones instaladas > OptiEleven > **Desinstalar**. Quita la app, sus preferencias, sus accesos directos, su tarea y el icono junto al reloj. El historial y los estados originales guardados se quedan en `%ProgramData%\OptiEleven` y `%ProgramData%\OptiEleven.secure`, para que una instalación nueva aún pueda deshacer; borra esas dos carpetas si no las quieres.

**Si usaste el zip:** borra su carpeta, `%LOCALAPPDATA%\OptiEleven` (preferencias), `%ProgramData%\OptiEleven` (historial y registro) y `%ProgramData%\OptiEleven.secure` (copias de seguridad, las copias del Desinstalador y la lista de Mis juegos), y la clave del registro `HKLM\SOFTWARE\OptiEleven`.

OptiEleven crea un acceso directo para tu usuario en el menú Inicio la primera vez que se abre. Para quitarlo, busca OptiEleven en Inicio, haz clic derecho > **Abrir ubicación de archivo** y borra el acceso directo. No vuelve a aparecer.

Antes de borrar:

- Apaga los interruptores de **Mis juegos**: esos ajustes son por juego, están en el registro y Historial no los deshace.
- Termina cualquier sesión de juego abierta (**Terminar y restaurar**).
- Si está el icono junto al reloj, haz clic derecho en él > **Salir de OptiEleven**.
- Al borrar `%ProgramData%\OptiEleven.secure` también se borran los estados originales guardados, así que deshaz antes los ajustes.

Si usaste el zip, borra también su carpeta.

## ¿Es seguro?

OptiEleven cambia ajustes del sistema, así que lee qué hace cada uno antes de aplicarlo. El diseño intenta que no te metas en líos:

- Las copias del estado original están en `%ProgramData%\OptiEleven.secure`, una carpeta en la que solo pueden escribir los administradores. El panel anota esa carpeta en la clave del registro `HKLM\SOFTWARE\OptiEleven` y solo usa una carpeta creada por él.
- El panel ofrece crear un punto de restauración antes de aplicar.
- Los ajustes que no se pueden deshacer desde el panel (por ejemplo desinstalar Edge u OneDrive) están marcados y se repiten en la confirmación.
- Los ajustes con riesgo están marcados como *Moderado* o *Avanzado* y dicen a qué afectan.

Si algo sale mal, mira [Problemas frecuentes](#problemas-frecuentes) y [cómo avisar de un problema](#cómo-avisar-de-un-problema).

### Qué no se puede deshacer

- **6 ajustes**, marcados como *Sin vuelta atrás*: Quitar apps preinstaladas, Quitar componentes antiguos, Desinstalar OneDrive, Quitar Enlace móvil, Desinstalar Edge y Quitar apps de Xbox. *Recomendado* incluye el primero, y *Avanzado* los cuatro primeros: desactívalos antes en la lista si no los quieres. La confirmación los vuelve a nombrar. **`-Preset … -NoGui` no enseña ninguna lista ni pregunta nada**: los quita directamente.
- **Los archivos que borras** con Limpiar, **Boost rápido** (temporales, sin la papelera), **Liberar memoria** (temporales), **Boost FPS** en Sesión de juego (limpieza completa, y vacía la papelera) o *Eliminar para siempre* en Espacio en disco, y las copias del Desinstalador cuando las borras.
- **Las apps que instalas o actualizas** con Instalar apps (**Actualizar todo** también actualiza apps que no están en su lista).
- **Las reparaciones**: ejecutan las herramientas de Windows (DISM, SFC, restablecer la red...).
- **Un programa que desinstalas**: sus restos quedan en una copia que puedes restaurar (Historial → **Ver copias**), pero el programa hay que volver a instalarlo.
- **Los ajustes de Mis juegos** quedan anotados en Historial, pero solo se deshacen con sus interruptores en Mis juegos.

### Política de firma de código

Las versiones se compilan desde este repositorio con [GitHub Actions](.github/workflows/release.yml), y cada release publica el SHA256 del instalador y del zip. Hemos solicitado la firma de código gratuita de [SignPath Foundation](https://signpath.org). Hasta que la aprueben, las versiones van **sin firmar**, así que Windows SmartScreen puede avisar la primera vez. Cuando esté aprobada, el instalador, el exe, la DLL nativa y los scripts irán firmados: *Free code signing provided by SignPath.io, certificate by SignPath Foundation.*

- Committers y revisores: [bila4l4](https://github.com/bila4l4)
- Aprobadores: [bila4l4](https://github.com/bila4l4)

### Privacidad

OptiEleven no tiene telemetría y, aparte de la comprobación de actualizaciones, solo se conecta cuando tú se lo pides. Actualizaciones automáticas: cada vez que lo abres, OptiEleven se conecta a GitHub (github.com) para comprobar si hay una versión nueva. Es una petición HTTPS que no envía nada sobre ti ni sobre tu PC (GitHub puede ver tu IP). Si hay una versión nueva, la descarga de esa misma release de GitHub, la comprueba con el SHA256SUMS.txt de la release y la instala antes de que se abra la ventana (o la próxima vez, si la descarga va lenta), guardando la versión anterior hasta que la nueva se abre (en una carpeta que no puede actualizar con seguridad, solo muestra un aviso con el enlace). Los archivos que añadas a la carpeta se conservan; los cambios en los que vienen con OptiEleven, no. Se desactiva en el botón del engranaje > "Buscar actualizaciones automáticamente". Aparte de eso, las únicas conexiones de red son las que inicias tú: descargar o actualizar OptiEleven, abrir Instalar apps (winget lee lo que está instalado) o instalar y actualizar apps con winget, el ajuste Desinstalar OneDrive (winget), medir la latencia de los DNS (un ping a tu router y a cada servidor DNS), la prueba de lag (pings a tu router y a 1.1.1.1), el test de velocidad (speed.cloudflare.com), PresentMon para Medir FPS (se descarga una vez de github.com después de que lo aceptes), las reparaciones de Windows que usan la red (DISM, restablecer la Store) y buscar en la tienda de Steam en "¿Lo mueve mi PC?" después de permitirlo allí. "Comprobar archivo" solo abre en tu navegador una página de VirusTotal con el hash del archivo (o el enlace que escribiste) en la dirección: el archivo nunca se sube, pero el enlace que buscas sí llega a VirusTotal. Su análisis con Defender puede consultar la nube de Microsoft o enviarle muestras, según la configuración de Seguridad de Windows. "¿Lo mueve mi PC?" pregunta antes, recuerda tu elección (puedes cambiarla en esa página) y después se conecta a la tienda de Steam (store.steampowered.com, de Valve) solo cuando pulsas Buscar: envía el texto que buscas y el appid del juego que eliges, y Valve puede ver tu IP; tu hardware nunca se envía. Pegar los requisitos no usa la red. OptiEleven no está afiliado a Valve ni a Steam.

**Revisar mi PC** no usa la red por su cuenta. El análisis rápido y el de los archivos raros los hace Windows Defender, que puede consultar la nube de Microsoft. Su IA está apagada hasta que añades tu propia clave de Claude, y solo envía algo cuando pulsas **Preguntar a la IA**: tu pregunta, tu versión de Windows, la cantidad de memoria y el texto de la revisión (nombres de programas, de archivos raros y de juegos que se cerraron). Tu carpeta de usuario, tu nombre de usuario y el nombre del PC se cambian por `***`, y nunca se envía ningún archivo. **Ver lo que se envía** enseña antes el texto exacto. Va a Anthropic (api.anthropic.com), que cobra a tu clave y tiene su propia [política de privacidad](https://www.anthropic.com/legal/privacy). La clave se guarda cifrada por Windows para tu usuario y solo sale del PC en esa petición. La IA no tiene herramientas: no puede ejecutar comandos, abrir archivos ni aplicar nada. Solo puede marcar arreglos que ya están en el plan, y el botón lo pulsas tú.

## Problemas frecuentes

**Mi antivirus o SmartScreen lo bloquea.** Las versiones aún no están firmadas (mira la [política de firma de código](#política-de-firma-de-código)), así que SmartScreen puede enseñar "Windows protegió su PC" la primera vez que abres el instalador o el exe. Pulsa **Más información** > **Ejecutar de todas formas** solo si lo descargaste de github.com/bila4l4/OptiEleven u optieleven.app. Para comprobar el archivo, compara su SHA256 con el `SHA256SUMS.txt` de la release (mira [Empezar](#empezar)). Si tu antivirus lo detecta, no desactives el antivirus: envía el archivo a tu antivirus como falso positivo (Microsoft Defender: https://www.microsoft.com/wdsi/filesubmission) y abre un [aviso de antivirus](../../issues/new?template=antivirus_report.yml) con el nombre de la detección y el SHA256. El instalador de un solo archivo de **Instalar apps** > **Crear instalador** se crea en tu PC y tampoco está firmado, así que Windows puede avisar al abrirlo en el otro PC.

**"OptiEleven.ps1 is missing from the folder of OptiEleven.exe".** El exe necesita los archivos que van con él. Haz clic derecho en el zip > **Extraer todo** y abre `OptiEleven.exe` desde la carpeta extraída. Si ya estaba extraído, puede que tu antivirus haya movido el archivo: mira su historial de protección y el punto anterior.

**Los botones salen en gris ("Necesita permisos de administrador").** El panel se abrió en solo lectura porque se rechazó el aviso de administrador. Ciérralo, vuelve a abrirlo y acepta el aviso.

**¿Dónde está el registro?** En `%ProgramData%\OptiEleven\panel.log` (en `%LOCALAPPDATA%\OptiEleven\data` si lo abriste sin permisos de administrador). Pega `%ProgramData%\OptiEleven` en la barra de direcciones del Explorador de archivos para abrir la carpeta.

### Cómo avisar de un problema

1. Activa **Mostrar detalles técnicos** abajo del menú.
2. Abre **Sistema → Actividad** y pulsa **Copiar para un reporte**. Copia la versión, la build de tu Windows, si el panel tiene permisos de administrador y las últimas 50 líneas del registro. Tu carpeta de usuario sale como `%USERPROFILE%`.
3. Abre un [reporte de error](../../issues/new?template=bug_report.yml) y pégalo. Léelo antes de enviarlo: las incidencias son públicas.

Si el panel no se abre, pega en su lugar las últimas líneas de `panel.log`. Los problemas de seguridad van en un [reporte privado](https://github.com/bila4l4/OptiEleven/security/advisories/new), no en una incidencia pública.

## Hoja de ruta

Planes, no promesas. Lo que ya ha salido está en el [CHANGELOG](CHANGELOG.md).

- Versiones firmadas con SignPath Foundation (solicitado, pendiente de aprobación).
- Una página en la web para cada ajuste, generada desde su `.tweak.json`, explicando qué cambia.
- Traducciones por id, para que añadir un idioma sea más fácil.
- Más pruebas en instalaciones limpias de Windows 11 y máquinas virtuales.
- Instalar apps y Reparar sin comandos codificados.

Las ideas y los votos son bienvenidos en las [incidencias](../../issues).

## Instalación limpia de Windows (opcional)

¿Quieres empezar desde una ISO limpia? Hay una [guía de NTLite](docs/ntlite-guide.es.md) paso a paso para crear una imagen ligera de Windows 11 Pro que sigue recibiendo actualizaciones, y OptiEleven hace después la parte reversible.

## Contribuir

Los avisos de errores, ajustes nuevos, herramientas nuevas y traducciones son bienvenidos. Cada herramienta y cada ajuste es su propio archivo; mira [CONTRIBUTING.md](CONTRIBUTING.md). También ayuda mucho probarlo en un Windows limpio y contar qué te costó entender: [docs/testing.md](docs/testing.md) es una lista paso a paso, con un archivo para Windows Sandbox.

Si OptiEleven te ha servido, una ⭐ ayuda a que otros lo encuentren.

## Créditos

- Iconos: Segoe Fluent Icons (vienen con Windows), [Phosphor Icons](https://phosphoricons.com) (MIT) y [Simple Icons](https://simpleicons.org) (CC0). Los logos de marcas son de sus dueños. Mira [THIRD-PARTY.md](THIRD-PARTY.md).
- Ideas de las herramientas de la comunidad que vinieron antes: [Optimizer](https://github.com/hellzerg/optimizer), [WinUtil](https://github.com/ChrisTitusTech/winutil), [ReviOS](https://revi.cc) y otras.

## Licencia

[MIT](LICENSE). OptiEleven no está afiliado a Microsoft.
