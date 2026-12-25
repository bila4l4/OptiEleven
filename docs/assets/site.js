/* optieleven.app: language, download help, copy buttons and the one run of the first screen's animation. No tracking, no requests. */
(function () {
  'use strict';
  var $ = function (s, r) { return (r || document).querySelector(s); }, $$ = function (s, r) { return Array.prototype.slice.call((r || document).querySelectorAll(s)); };

  // ---------- Spanish. English is what index.html says, so a text missing here stays in English
  var ES = {
    skip: 'Saltar al contenido', nCheck: 'Revisar mi PC', nBoost: 'Boost', nTweaks: 'Ajustes', nTools: 'Herramientas', nFaq: 'Preguntas', nHistory: 'Historial', nGames: 'Medir FPS', nInstall: 'Instalar',
    download: 'Descargar OptiEleven', seeCheck: 'Ver la revisión del PC', close: 'Cerrar',
    h1: '<span class="nb">Windows 11</span> a punto, con marcha atrás',
    lead: 'Un botón busca virus, archivos basura y un arranque lento, y te enseña un plan. Marcas lo que quieres arreglar, y el Historial deshace los ajustes.',
    fact: 'Gratis y de código abierto. Descarga de 1 MB para Windows 11 22H2 o posterior.',
    deskLabel: 'Un escritorio de Windows con OptiEleven abierto en Inicio, con 72 sobre 100. Un clic en su icono junto al reloj abre una ventana pequeña; el 11 del logo despega y baja el uso de memoria',
    chH: 'Revisar mi PC encuentra lo que lo frena',
    chP: 'Pregunta a Windows Defender por los virus, suma los archivos basura y mira los programas del arranque, los fallos recientes y los archivos raros de tus carpetas.',
    chP2: 'El plan viene con los arreglos seguros marcados. Nada cambia hasta que pulsas el botón, y tus documentos y fotos nunca entran en él.',
    checkAlt: 'La página Revisar mi PC: el último análisis de virus fue hace 12 días, hay un archivo raro llamado invoice.pdf.exe y 4,2 GB de basura, cada uno con su interruptor, debajo de un botón que arregla lo marcado',
    aiH: 'Una IA opcional con límites fijos',
    aiP: 'La revisión funciona sin ella. Si añades tu propia clave de Claude, la IA lee el resultado, responde a tus preguntas y marca los arreglos que haría. La clave se guarda cifrada en tu PC, y Anthropic te cobra lo que uses.',
    aiLink: 'Leer lo que recibe la IA',
    aiLabel: 'Ejemplo: alguien pregunta por qué tarda tanto en arrancar el PC. La IA responde que tres programas se abren con Windows y marca dos arreglos',
    aiCan: 'Lo que puede hacer', aiC1: 'Leer el texto de la revisión', aiC2: 'Explicarlo y responderte', aiC3: 'Marcar arreglos que ya están en el plan',
    aiCant: 'Lo que no tiene forma de hacer', aiN1: 'Ejecutar un comando o abrir un archivo', aiN2: 'Apagar Defender', aiN3: 'Aplicar algo: ese botón es tuyo',
    boH: 'Boost vive junto al reloj',
    boP: 'Un clic abre una ventana pequeña con la memoria en uso. Pulsa Liberar memoria y el 11 de nuestro logo despega con todo lo que sobraba.',
    bo1: 'Boost cierra las apps que dejes marcadas, libera memoria y vacía los archivos temporales. Las vuelve a abrir cuando quieras.', bo2: 'El icono arranca con Windows y se abre sin el aviso de administrador. En sus preferencias se apagan las dos cosas.', bo3: 'Clic derecho para quitarlo.',
    boostAlt: 'La ventana del icono: el logo con el 71 por ciento de la memoria en uso, un botón Liberar memoria y, debajo, archivos temporales, espacio libre y programas al arrancar',
    boostFlyAlt: 'La misma ventana un momento después: el 11 del logo sale volando del anillo',
    twH: '61 ajustes que enseñan antes su cambio',
    twP: 'Abre un ajuste y el panel lista cada valor del registro, servicio y tarea que toca, con el valor de ahora y el de después. El perfil Recomendado activa los seguros de un clic.',
    twLink: 'Cómo se protegen los cambios', appLabel: 'Los ajustes de Privacidad junto al ajuste abierto Sin Copilot ni Recall, con los valores del registro y el servicio que cambia',
    hiH: 'El Historial deshace un ajuste meses después',
    hiP: 'La primera vez que se aplica un ajuste, OptiEleven guarda los valores originales en una carpeta que solo pueden escribir los administradores. El Historial lista cada cambio con su fecha, y cada ajuste tiene un botón Deshacer.',
    hiP2: 'Antes de aplicar, el panel también ofrece un punto de restauración de Windows.', hiLink: 'Leer la política de seguridad',
    histLabel: 'La página Historial: cambios del 27 de noviembre, el 12 de octubre y el 3 de septiembre, los ajustes con un botón Deshacer',
    gaH: 'Medir FPS dice si un cambio ha servido',
    gaP: 'Juega un minuto antes del ajuste y otro después. OptiEleven compara los dos y dice qué frena el juego: procesador, gráfica, memoria o calor.',
    gaP2: 'Menos de un 3 % cuenta como igual, porque dos partidas iguales ya varían eso. Las cifras de la imagen son un ejemplo.',
    fpsAlt: 'La página Medir FPS con medidas de ejemplo: Counter-Strike 2 a 212 FPS, igual que antes, y Cyberpunk 2077 a 71 FPS, frenado por la gráfica',
    unH: 'Un desinstalador que encuentra los restos',
    unP: 'Ejecuta el desinstalador de cada programa, sin su ventana cuando el instalador lo permite. Después busca las carpetas, claves del registro, servicios, tareas y reglas del firewall que se quedaron.',
    unP2: 'Solo viene marcado lo seguro. Lo que borras va a una copia que puedes restaurar o borrar para siempre.', unLink: 'Leer lo que nunca toca',
    unLabel: 'El Desinstalador con lo que dejó Example Player: su carpeta, un acceso directo, un servicio, una tarea y una regla del firewall vienen marcados; sus datos y su clave del registro, no',
    toolsH1: 'Las tareas del PC en un solo panel.', toolsH2: 'Apps, reparaciones y fallos, sin buscar por Configuración.',
    c3h: 'Instala más de 100 apps', c3p: 'Elígelas con sus logos reales y winget las instala, o actualízalas todas a la vez.',
    c5h: 'Repara Windows y la red', c5p: 'DISM y SFC, revisión del disco, DNS de un clic y reinicio de red, de Windows Update y de la Store.', termLabel: 'DISM y SFC terminando una reparación',
    c7h: 'Lee por qué se cerró tu PC', c7p: 'Pantallas azules, reinicios de golpe y errores de drivers y de disco de los últimos 30 días, en palabras normales.',
    c8h: 'Dice si tu PC mueve un juego', c8p: 'Busca un juego en Steam y compara los requisitos con tu procesador, tu gráfica, tu memoria y tu disco.',
    inH: 'Un archivo instala OptiEleven', in1: 'Descarga OptiEleven-Setup.exe y ábrelo.', in2: 'Si sale la ventana azul, pulsa Más información y después Ejecutar de todas formas.', in3: 'Di que sí al permiso de administrador. Windows solo lo pide esta vez.',
    inWhy: 'Windows enseña esa ventana con los archivos sin una firma de pago. Hemos pedido una gratis a la SignPath Foundation.',
    inAlt: 'Esa línea hace lo mismo desde PowerShell y comprueba el SHA256.', inZip: 'Descargar el zip', copy: 'Copiar', copied: 'Copiado',
    smartLabel: 'El aviso de Windows. Primer clic: Más información. Segundo clic: Ejecutar de todas formas',
    fqH: 'Preguntas', fqP: '¿Algo más? Abre un issue en GitHub y se responde allí.', fqLink: 'Abrir un issue', repoSub: 'Código, versiones e issues en GitHub',
    q1: '¿OptiEleven es gratis?', a1: 'Sí. Es de código abierto con licencia MIT, sin cuenta, anuncios ni versión de pago. Solo la IA opcional cuesta dinero, y se lo pagas a Anthropic, no a nosotros.',
    q2: '¿OptiEleven envía algún dato?', a2: 'No tiene telemetría. Se conecta para las actualizaciones (GitHub, como mucho una vez al día), las apps que instalas, la prueba de velocidad, el contador de Medir FPS y los juegos que buscas en Steam. Si añades una clave de Claude y pulsas Preguntar a la IA, Anthropic recibe tu pregunta y el texto de la revisión, con nombres de archivos y programas, pero sin carpetas, tu nombre de usuario ni el nombre del PC.',
    q3: '¿La revisión puede borrar mis archivos?', a3: 'Borra archivos temporales, restos de actualizaciones, registros e informes de errores. Los archivos raros solo te los enseña, y Defender pone en cuarentena los que resulten ser un virus.',
    q4: '¿Cómo desinstalo OptiEleven?', a4: 'Configuración, Aplicaciones, Aplicaciones instaladas, OptiEleven, Desinstalar. Antes, deshaz desde el Historial los ajustes que quieras recuperar: al quitar la app se quedan como están.',
    q5: '¿Qué versiones de Windows admite OptiEleven?', a5: 'Windows 11 22H2 o posterior. PowerShell 5.1 y .NET ya vienen con Windows, así que no se instala nada más.',
    q6: '¿Puedo leer antes el código de OptiEleven?', a6: 'Sí. Los scripts están en texto plano junto al exe, y el proyecto entero está en GitHub.',
    clH: 'Descarga OptiEleven para Windows 11', clP: 'Gratis y de código abierto. En inglés y español, claro y oscuro.',
    ftLede: 'Un panel gratis y de código abierto para limpiar, ajustar y reparar Windows 11.', ftApp: 'App', ftProject: 'Proyecto', ftSource: 'Código fuente', ftReleases: 'Versiones', ftChangelog: 'Cambios', ftHelp: 'Ayuda',
    ftBug: 'Informar de un error', ftScript: 'Script de instalación', ftSafety: 'Seguridad', ftSecurity: 'Política de seguridad', ftLicence: 'Licencia MIT', ftMs: 'No está afiliado a Microsoft.',
    ftCredits: 'Iconos: Phosphor (MIT) y Simple Icons. Los nombres y logos de productos son marcas de sus dueños.',
    dlH: 'Tu descarga ha empezado', dl1: 'Abre OptiEleven-Setup.exe desde tus descargas.', dlAgain: 'Descargar otra vez',
    dlP: 'La ventana azul sale porque el archivo aún no está firmado. Acéptala solo si el archivo viene de optieleven.app o de GitHub.',
    dmH: 'OptiEleven funciona en Windows 11', dmP: 'Abre optieleven.app en tu PC para descargarlo. Copia la dirección para enviártela.', dmCopy: 'Copiar la dirección'
  };
  // what is drawn like the app, by its English text: the same words the app uses in Spanish
  var APP = {
    'Open panel': 'Abrir panel', 'memory in use': 'memoria en uso', 'Your PC is fine': 'Tu PC va bien', '2.7 GB more free memory': '2,7 GB más de memoria libre', 'Free up memory': 'Liberar memoria', 'Temp files': 'Temporales', 'Free on disk': 'Libres en disco', 'At startup': 'Al arrancar', 'Clean': 'Limpiar', 'Play': 'Jugar', 'More': 'Más',
    'Check': 'Revisar', 'Check my PC': 'Revisar mi PC',     '4.2 GB': '4,2 GB',         'Why does my PC take so long to start?': '¿Por qué tarda tanto en arrancar mi PC?',
    'Three programs open with Windows, and the system disk has 31 GB left. I ticked the junk files and one program you can open when you need it.': 'Tres programas se abren con Windows y al disco del sistema le quedan 31 GB. He marcado los archivos basura y un programa que puedes abrir cuando lo necesites.',
    'Junk files: 4.2 GB': 'Archivos basura: 4,2 GB', 'Temporary files and update leftovers': 'Temporales y restos de actualizaciones', 'Spotify opens with Windows': 'Spotify se abre con Windows', 'It still works when you open it': 'Sigue funcionando cuando lo abres',
    'Steam opens with Windows': 'Steam se abre con Windows', 'Left as it is': 'Se queda como está',
    'Minimal telemetry': 'Telemetría al mínimo', 'The minimum your Windows edition allows.': 'Lo mínimo que permite tu edición de Windows.', 'No ads or suggestions': 'Sin anuncios ni sugerencias', 'No ads and no apps installed without asking.': 'Sin anuncios y sin apps que se instalen solas.',
    'No Copilot or Recall': 'Sin Copilot ni Recall', 'Turns off the AI built into Windows.': 'Apaga la IA que trae Windows.', 'Activity history off': 'Sin historial de actividad', 'Windows stops logging what you open.': 'Windows deja de apuntar lo que abres.',
    'No Bing in Start': 'Sin Bing en el menú Inicio', 'Start search only searches your PC.': 'La búsqueda de Inicio solo busca en tu PC.', 'Widgets off': 'Sin widgets', 'Removes the news panel and its process.': 'Quita el panel de noticias y su proceso.',
    'Telemetry services off': 'Sin servicios de telemetría', 'DiagTrack, error reporting and inventory.': 'DiagTrack, informes de errores e inventario.', 'Private typing and voice': 'Escritura y voz privadas', 'Windows stops learning from what you type.': 'Windows deja de aprender de lo que escribes.',
    'Quieter Edge': 'Edge más discreto', 'No preloading, shopping or Copilot sidebar.': 'Sin precarga, compras ni barra de Copilot.',
    'Turns off Copilot, Recall, Click to Do, the AI in Paint and Notepad, and the AI service that starts with Windows (WSAIFabricSvc).': 'Desactiva Copilot, Recall, Click to Do, la IA de Paint y del Bloc de notas, y el servicio de IA que arranca con Windows (WSAIFabricSvc).',
    'Safe': 'Seguro', 'In Recommended': 'En Recomendado', 'Moderate': 'Moderado', 'Change': 'Cambio', 'Now': 'Ahora', 'After': 'Después', 'not set': 'sin valor', 'Service WSAIFabricSvc, startup': 'Servicio WSAIFabricSvc, arranque', 'Automatic': 'Automático',
    'When applied, the original state is saved so you can revert it any time.': 'Al aplicarlo se guarda cómo estaba, para poder revertirlo cuando quieras.', 'Undo': 'Deshacer',
    '27 November': '27 de noviembre', 'Applied 3 privacy tweaks': '3 ajustes de privacidad aplicados', 'Minimal telemetry, No ads or suggestions, No Copilot or Recall': 'Telemetría al mínimo, Sin anuncios ni sugerencias, Sin Copilot ni Recall',
    'Freed memory': 'Memoria liberada', '1.4 GB of RAM and 812 MB of disk': '1,4 GB de RAM y 812 MB de disco', 'Installed 3 apps': '3 apps instaladas', '12 October': '12 de octubre', 'Mouse acceleration off': 'Sin aceleración del ratón', 'Game settings · 3 registry values': 'Juegos · 3 valores del registro',
    'Classic context menu': 'Menú contextual clásico', 'Interface · 1 registry key': 'Interfaz · 1 clave del registro', '3 September': '3 de septiembre', 'Ultimate Performance plan': 'Plan Máximo rendimiento', 'Performance · power plan': 'Rendimiento · plan de energía', 'Cleaned up 4.2 GB': 'Limpieza de 4,2 GB', 'Temp files, update leftovers, crash dumps': 'Temporales, restos de actualizaciones, volcados',
    'Program folder': 'Carpeta del programa', 'Shortcut': 'Acceso directo', 'Service': 'Servicio', 'Scheduled task': 'Tarea programada', 'Firewall rule': 'Regla del firewall', "Has the program's name": 'Se llama como el programa',
    'Install 3 apps': 'Instalar 3 apps', 'Graphics driver failures': 'Fallos del driver de la gráfica', 'Blue screens': 'Pantallas azules', 'Disk errors': 'Errores de disco',
    'Processor': 'Procesador', 'Graphics card': 'Tarjeta gráfica', 'Free space': 'Espacio libre', 'Enough': 'Suficiente', '70 GB needed, 31 GB left': 'Pide 70 GB, quedan 31 GB',
    'Windows protected your PC': 'Windows protegió su PC', 'Microsoft Defender SmartScreen prevented an unrecognized app from starting. Running this app might put your PC at risk.': 'SmartScreen de Microsoft Defender impidió el inicio de una aplicación desconocida. Si ejecuta esta aplicación, podría poner en riesgo su PC.',
    'More info': 'Más información', 'Run anyway': 'Ejecutar de todas formas', "Don't run": 'No ejecutar'
  };
  var META = {
    en: [document.title, $('meta[name=description]').content],
    es: ['OptiEleven: Windows 11 a punto, gratis y con marcha atrás', 'Un botón busca virus, archivos basura y un arranque lento en tu PC, y te enseña un plan que tú apruebas. Gratis, de código abierto y para Windows 11.']
  };
  var EN = { copied: 'Copied' }, words = [], lang = 'en';
  var KINDS = [['t', function (e) { return e.innerHTML; }, function (e, v) { e.innerHTML = v; }], ['tAlt', function (e) { return e.alt; }, function (e, v) { e.alt = v; }],
               ['tLabel', function (e) { return e.getAttribute('aria-label'); }, function (e, v) { e.setAttribute('aria-label', v); }]];
  var ATTR = { t: '[data-t]', tAlt: '[data-t-alt]', tLabel: '[data-t-label]' };
  KINDS.forEach(function (k) { $$(ATTR[k[0]]).forEach(function (e) { EN[e.dataset[k[0]]] = k[1](e); }); });
  $$('[data-mock]').forEach(function (box) {
    var w = document.createTreeWalker(box, NodeFilter.SHOW_TEXT), n;
    while ((n = w.nextNode())) { var s = n.nodeValue.trim(); if (APP[s]) words.push([n, n.nodeValue, n.nodeValue.replace(s, APP[s])]); }
  });
  function setLang(l) {
    var T = l === 'es' ? ES : EN; lang = l; document.documentElement.lang = l;
    KINDS.forEach(function (k) { $$(ATTR[k[0]]).forEach(function (e) { var id = e.dataset[k[0]], v = T[id] || EN[id]; if (k[1](e) !== v) k[2](e, v); }); });
    words.forEach(function (w) { w[0].nodeValue = l === 'es' ? w[2] : w[1]; });
    $$('picture source, picture img').forEach(function (e) { var a = e.tagName === 'IMG' ? 'src' : 'srcset', v = e.getAttribute(a), to = v.replace(/-(en|es)-/, '-' + l + '-'); if (to !== v) e.setAttribute(a, to); });
    document.title = META[l][0]; $('meta[name=description]').content = META[l][1];
    $$('.lang button').forEach(function (b) { b.setAttribute('aria-pressed', String(b.dataset.lang === l)); });
  }
  var saved = null; try { saved = localStorage.getItem('lang'); } catch (e) {}
  // the choice made with EN/ES wins; without one, the first language of the browser that the page has
  var first = (navigator.languages || [navigator.language || 'en']).map(function (x) { return x.slice(0, 2).toLowerCase(); }).filter(function (x) { return x === 'es' || x === 'en'; })[0];
  if ((saved || first) === 'es') setLang('es');
  $$('.lang button').forEach(function (b) { b.addEventListener('click', function () { setLang(b.dataset.lang); try { localStorage.setItem('lang', b.dataset.lang); } catch (e) {} }); });

  // ---------- download: the file starts by itself and the page says what comes next. On a phone or a Mac there is nothing to run
  var dl = $('#dl'), pc = /Windows NT/.test(navigator.userAgent);
  if (pc) dl.dataset.pc = ''; else $('#dl h2').removeAttribute('id'), $('[data-else-only] h2').id = 'dl-h';
  $$('[data-dl]').forEach(function (a) { a.addEventListener('click', function (e) { if (!pc) e.preventDefault(); if (dl.showModal && !dl.open) dl.showModal(); }); });
  $('.dl__x').addEventListener('click', function () { dl.close(); });
  dl.addEventListener('click', function (e) { if (e.target === dl) dl.close(); });

  function copies(button, label, text) {
    button.addEventListener('click', function () {
      if (!navigator.clipboard) return;
      navigator.clipboard.writeText(text()).then(function () {
        var was = label.innerHTML; label.textContent = (lang === 'es' ? ES : EN).copied; setTimeout(function () { label.innerHTML = was; }, 1500);
      }, function () {});
    });
  }
  copies($('#copy'), $('#copy span'), function () { return $('#cmd').textContent.trim(); });
  copies($('#dm-copy'), $('#dm-copy'), function () { return 'https://optieleven.app'; });

  // ---------- first screen: it runs once, and again when the pointer comes back to it
  var desk = $('.desk'), play = function () { desk.classList.remove('is-play'); void desk.offsetWidth; desk.classList.add('is-play'); };
  setTimeout(play, 700);
  desk.addEventListener('mouseenter', function () { var a = desk.getAnimations ? desk.getAnimations({ subtree: true }).filter(function (x) { return /^bw-/.test(x.animationName || '') && x.playState === 'running'; }) : []; if (!a.length) play(); });
})();
