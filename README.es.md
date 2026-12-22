<div align="center">

<img src="docs/logo.png" width="96" alt="Logo de OptiEleven">

# OptiEleven

**Tu Windows 11, en un solo sitio.**
Limpia, libera memoria, ajusta la privacidad y el rendimiento, instala apps y repara Windows. Todo se puede deshacer.

[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-0d7a72)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows-11-1a1c1c)
![PowerShell 5.1](https://img.shields.io/badge/PowerShell-5.1-1a1c1c)

**Ábrelo con un comando.** Pega esto en PowerShell:

```powershell
irm optieleven.app | iex
```

o [descarga OptiEleven.zip](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven.zip), descomprímelo y haz doble clic en `OptiEleven.exe`. Web: **[optieleven.app](https://optieleven.app)**

[English](README.md) · Español

<img src="docs/demo.gif" width="800" alt="Demo de OptiEleven: el anillo de salud del PC se dibuja, cada parte enseña su detalle, Liberar memoria libera RAM y temporales, y luego la página de Privacidad con sus ajustes">

</div>

## Por qué OptiEleven

- **Ves antes de aplicar.** Cada ajuste enseña en *Más info* los valores del registro, servicios y tareas que cambia, con el valor de ahora y el de después.
- **Todo se puede deshacer.** La primera vez que aplicas un ajuste se guarda cómo estaba. **Historial** lista cada cambio con su fecha y deja deshacer cada uno, aunque hayan pasado meses.
- **Las tareas del PC en un solo sitio.** Liberar memoria, limpiar el disco, instalar apps, arreglar la red y reparar Windows sin buscar por Configuración.
- **Sin instalación y sin telemetría propia.** Es PowerShell + WPF. Los scripts están en texto plano junto al exe: léelos, ejecútalos y borra la carpeta.

## Qué hace

| | |
|---|---|
| **Inicio** | Una nota de 0 a 100 para tu PC, repartida en privacidad, rendimiento, espacio y arranque. Pasa el ratón para ver el detalle y pulsa para arreglarlo. **Liberar memoria** libera RAM y temporales con un clic, sin cambiar ningún ajuste. |
| **Optimizar** | Ajustes de rendimiento, latencia y juegos, **Sesión de juego** (cierra lo que sobra mientras juegas y lo devuelve al terminar), ajustes por juego y apps de inicio. |
| **Privacidad** | Telemetría, anuncios y sugerencias, Copilot y Recall, historial de actividad, Bing en Inicio y servicios de diagnóstico. |
| **Limpiar** | Temporales, restos de actualizaciones, cachés y volcados, con lo que ocupa cada cosa; un árbol de **espacio en disco** como WinDirStat; quitar apps preinstaladas; y un **desinstalador** que ejecuta el de cada programa y luego busca lo que ha dejado (carpetas, registro, servicios, tareas, accesos directos, reglas del firewall), con una copia para restaurarlo. |
| **Instalar** | Más de 100 apps con winget, con sus logos y actualizar todo, o un instalador de un solo archivo para otro PC. |
| **Red** | DNS con un clic (Cloudflare, Google, Quad9), latencia y test de velocidad. |
| **Reparar** | DISM + SFC, comprobar disco, restablecer la red, Windows Update y la Store, caché de iconos e informe de batería. |
| **Sistema** | El hardware de tu PC, ajustes de Windows Update, interfaz y servicios, copias y perfiles. |
| **Historial** | Cada cambio con su fecha, qué cambió antes y después, y deshacer. |
| **Búsqueda** | **Ctrl+K** encuentra cualquier herramienta o ajuste por su nombre. |

60 ajustes con su nivel de riesgo y dos presets: *Recomendado* (seguro para casi cualquier PC) y *Avanzado*. En español e inglés, claro y oscuro.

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

OptiEleven se centra en otra cosa: ver el cambio exacto antes de hacerlo, un historial con fechas en el que cada cambio se puede deshacer, y las tareas de siempre (memoria, espacio en disco, limpieza, reparaciones) en una app con aspecto nativo. Es nueva y la mantiene una sola persona, así que tiene menos opciones y menos pruebas en equipos reales que esos proyectos.

## Empezar

1. Clic derecho en el botón Inicio → **Terminal**, pega el comando y pulsa Enter. Acepta el aviso de administrador.

   ```powershell
   irm optieleven.app | iex
   ```

   Descarga la última versión en `%LOCALAPPDATA%\OptiEleven`, la comprueba con el `SHA256SUMS.txt` de la release y la abre. Si lo vuelves a ejecutar, la actualiza. Si quieres, [lee el script](run.ps1) antes; es corto.

   ¿Prefieres un archivo? **[Descarga OptiEleven.zip](https://github.com/bila4l4/OptiEleven/releases/latest/download/OptiEleven.zip)**, descomprímelo donde quieras y haz doble clic en **`OptiEleven.exe`**. Es un lanzador pequeño que ejecuta `OptiEleven.ps1` de la misma carpeta. Si el exe está bloqueado, `OptiEleven.cmd` hace lo mismo.
2. Empieza por **Inicio**: pulsa **Liberar memoria** o el trozo del anillo que quieras mejorar.
3. Para aplicar ajustes, actívalos, revisa la hoja de cambios y pulsa **Aplicar cambios**. El panel te ofrece antes un punto de restauración. Reinicia si te lo pide.

Requisitos: Windows 11 22H2 o posterior. PowerShell 5.1 y .NET ya vienen con Windows. Sin permisos de administrador el panel se abre en solo lectura, así que puedes mirar sin riesgo.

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
.\OptiEleven.ps1 -Preset Recomendado -NoGui      # aplica un preset sin interfaz (admin)
.\OptiEleven.ps1 -Config perfil.json -NoGui      # aplica un perfil exportado (admin)
.\OptiEleven.ps1 -Page cleanup                   # abre directamente una página (el id de su tool.json)
```

### Desinstalar

Deshaz los ajustes que quieras recuperar (desde **Historial**, o desactívalos y aplica), y borra `%LOCALAPPDATA%\OptiEleven` (la app) y `%ProgramData%\OptiEleven` (copias, historial y registro). No queda nada más.

## ¿Es seguro?

OptiEleven cambia ajustes del sistema, así que lee qué hace cada uno antes de aplicarlo. El diseño intenta que no te metas en líos:

- Las copias del estado original están en `%ProgramData%\OptiEleven\secure`, una carpeta en la que solo pueden escribir los administradores.
- El panel ofrece crear un punto de restauración antes de aplicar.
- Los ajustes que no se pueden deshacer desde el panel (por ejemplo desinstalar Edge u OneDrive) están marcados y se repiten en la confirmación.
- Los ajustes con riesgo están marcados como *Moderado* o *Avanzado* y dicen a qué afectan.

Si algo sale mal, abre una [incidencia](../../issues) con el registro de **Actividad** (activa *Mostrar detalles técnicos*).

### Política de firma de código

Las versiones se compilan desde este repositorio con [GitHub Actions](.github/workflows/release.yml), y cada release publica el SHA256 del zip. Hemos solicitado la firma de código gratuita de [SignPath Foundation](https://signpath.org). Hasta que la aprueben, las versiones van **sin firmar**, así que Windows SmartScreen puede avisar la primera vez. Cuando esté aprobada, el exe, la DLL nativa y los scripts irán firmados: *Free code signing provided by SignPath.io, certificate by SignPath Foundation.*

- Committers y revisores: [bila4l4](https://github.com/bila4l4)
- Aprobadores: [bila4l4](https://github.com/bila4l4)

Privacidad: OptiEleven no tiene telemetría y, aparte de la comprobación diaria de actualizaciones, solo se conecta cuando tú se lo pides. Actualizaciones automáticas: como mucho una vez al día OptiEleven se conecta a GitHub (github.com) para comprobar si hay una versión nueva (si falla, puede reintentarlo una hora después). Es una petición HTTPS que no envía nada sobre ti ni sobre tu PC (GitHub puede ver tu IP). Si hay una versión nueva, la descarga de esa misma release de GitHub, la comprueba con el SHA256SUMS.txt de la release y la instala la próxima vez que abres el panel, guardando la versión anterior hasta que la nueva se abre (en una carpeta que no puede actualizar con seguridad, solo muestra un aviso con el enlace). Los archivos que añadas a la carpeta se conservan; los cambios en los que vienen con OptiEleven, no. Se desactiva en el botón del engranaje > "Buscar actualizaciones automáticamente". Aparte de eso, las únicas conexiones de red son las que inicias tú: descargar o actualizar OptiEleven, instalar apps con winget, el test de velocidad de la red y buscar en la tienda de Steam en "¿Lo mueve mi PC?". "Comprobar archivo" solo abre en tu navegador una página de VirusTotal con el hash del archivo (o el enlace que escribiste) en la dirección: el archivo nunca se sube, pero el enlace que buscas sí llega a VirusTotal. Su análisis con Defender puede consultar la nube de Microsoft o enviarle muestras, según la configuración de Seguridad de Windows. "¿Lo mueve mi PC?" se conecta a la tienda de Steam (store.steampowered.com, de Valve) solo cuando pulsas Buscar: envía el texto que buscas y el appid del juego que eliges, y Valve puede ver tu IP; tu hardware nunca se envía. Pegar los requisitos no usa la red. OptiEleven no está afiliado a Valve ni a Steam.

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
