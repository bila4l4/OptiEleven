/* optieleven.app: language, download help, copy buttons and the one run of the first screen's animation. No tracking, no requests. */
(function () {
  'use strict';
  var $ = function (s, r) { return (r || document).querySelector(s); }, $$ = function (s, r) { return Array.prototype.slice.call((r || document).querySelectorAll(s)); };

  // ---------- Spanish. English is what index.html says, so a text missing here stays in English
  var ES = {
    skip: 'Saltar al contenido', nCheck: 'Revisar mi PC', nBoost: 'Boost', nTweaks: 'Ajustes', nTools: 'Herramientas', nFaq: 'Preguntas', nHistory: 'Deshacer cambios', nGames: 'Juegos', nInstall: 'Instalar',
    download: 'Descargar OptiEleven', seeCheck: 'Ver la revisión del PC', close: 'Cerrar',
    h1: '<span class="nb">Windows 11</span> a punto, con marcha atrás',
    lead: 'Un botón revisa tu PC y dice qué puede ir mejor. Tú&nbsp;eliges qué cambiar, y los ajustes se pueden deshacer.',
    fact: 'Gratis y de código abierto. Descarga de 29 MB para Windows 11.',
    deskLabel: 'Un escritorio de Windows con OptiEleven abierto en Inicio. Un clic en su icono junto al reloj abre una ventana pequeña; un botón libera memoria y el logo de OptiEleven dice cuánta',
    chH: 'La revisión mira las piezas y Windows',
    chP: 'Lee los discos, el driver de la gráfica, la memoria, la pantalla, el antivirus y los fallos de los últimos 30 días. Después marca cada pieza: bien, puede ir mejor o en riesgo. Lo que no puede esperar va primero.',
    chP2: 'Cada punto dice qué pasa y lleva su arreglo al lado. Pulsa una pieza para ver solo lo suyo. Nada cambia hasta que pulsas el botón.',
    checkAlt: 'La página Revisar y reparar: una cosa en riesgo, siete que pueden mejorar y dos que van bien, cada pieza del ordenador con su marca, un disco que está fallando con los pasos para arreglarlo, y la IA para preguntarle',
    aiH: 'Una IA gratis explica la revisión',
    aiP: 'La revisión funciona sin ella. Si se lo pides, la IA cuenta el informe en palabras normales y responde a tus preguntas: 1 informe y 3 preguntas a la semana, gratis. Con tu propia clave de Claude no hay límite semanal, y Anthropic te cobra lo que uses. En la app puedes ver lo que se envió.',
    aiLink: 'Leer lo que recibe la IA',
    aiLabel: 'Ejemplo: alguien pregunta por qué tarda tanto en arrancar el PC. La IA responde que tres programas se abren con Windows y dice dónde quitar uno',
    aiCan: 'Lo que puede hacer', aiC1: 'Leer el texto de la revisión', aiC2: 'Explicarlo en palabras normales', aiC3: 'Responder a tus preguntas',
    aiCant: 'Lo que no tiene forma de hacer', aiN1: 'Ejecutar un comando o abrir un archivo', aiN2: 'Ver tu nombre o el nombre del PC', aiN3: 'Cambiar algo: los botones son tuyos',
    boH: 'A un clic, junto al reloj',
    boP: 'Un clic en el icono abre una ventana pequeña: liberar memoria, limpiar, cerrar lo que está abierto y preparar el PC para jugar. Al terminar la partida, lo que cerró vuelve.',
    bo2: 'El icono arranca con Windows. Se quita en Configuración.',
    boostAlt: 'La ventana del icono: cuánta memoria hay libre con un botón grande para liberar más, cuánto trabajan el procesador, la gráfica y el disco, y tres interruptores',
    playAlt: 'El apartado Jugar de la misma ventana: un botón Empezar que deja el PC para el juego, medir un juego y la última medida',
    meH: 'Mira tus FPS mientras juegas',
    meP: 'Un medidor pequeño se queda en la esquina que elijas, con los FPS, la gráfica, el procesador y la memoria.',
    meP2: 'Es una ventana aparte y nunca toca el juego. Usa el modo sin bordes: la pantalla completa exclusiva lo tapa.',
    meLabel: 'El medidor encima de un juego de coches: 147 FPS con su línea, la gráfica al 96 por ciento y 67 grados, el procesador al 41 y la memoria al 88',
    star: 'Dale una estrella en GitHub',
    twH: '42 ajustes, ordenados por para qué sirven',
    twP: 'En Recomendados están los seguros, y un botón los aplica todos. Los demás están en Rapidez, Aspecto de Windows, Privacidad y apps y, en Juegos, los de jugar.',
    twLink: 'Cómo se protegen los cambios', appLabel: 'Los ajustes de Privacidad junto al ajuste abierto Sin Recall ni Click to Do, con los valores del registro y el servicio que cambia',
    hiH: 'Un ajuste se puede deshacer meses después',
    hiP: 'La primera vez que se aplica un ajuste, OptiEleven guarda los valores originales en una carpeta que solo pueden escribir los administradores. Deshacer cambios los lista todos con su fecha, y cada ajuste tiene un botón Deshacer.',
    hiP2: 'Antes del primer cambio del día, OptiEleven crea también un punto de restauración de Windows.', hiLink: 'Leer la política de seguridad',
    histLabel: 'La página Deshacer cambios: cambios del 27 de noviembre, el 12 de octubre y el 3 de septiembre, los ajustes con un botón Deshacer',
    gaH: 'Cómo mueve tu PC cada juego',
    gaP: 'Encuentra los juegos que tienes, pregunta a Steam qué pide cada uno y lo compara con tu PC. También puedes buscar un juego antes de comprarlo.',
    gaP2: 'Es una estimación, así que da una calidad y nunca se inventa los FPS. Las portadas de la imagen son inventadas.',
    fpsAlt: 'La página Medir FPS con medidas de ejemplo: 125 FPS de media, 80 en el 1 por ciento más lento, igual que antes',
    unH: 'Un desinstalador que encuentra los restos',
    unP: 'Ejecuta el desinstalador de cada programa. Después busca las carpetas, claves del registro, servicios, tareas y reglas del firewall que se quedaron.',
    unP2: 'Solo viene marcado lo seguro. Lo que borras va a una copia que puedes restaurar o borrar para siempre.', unLink: 'Leer lo que nunca toca',
    unLabel: 'El Desinstalador con lo que dejó Example Player: su carpeta, un acceso directo, un servicio, una tarea y una regla del firewall vienen marcados; sus datos y su clave del registro, no',
    toolsH1: 'Las tareas del PC en un solo panel.', toolsH2: 'Programas, reparaciones y fallos, sin buscar por Configuración.',
    c3h: 'Instala 107 programas', c3p: 'Elígelos con sus logos reales y winget los instala, o actualízalos todos a la vez.',
    c5h: 'Repara Windows y la red', c5p: 'DISM y SFC, revisión del disco, DNS de un clic y reinicio de red, de Windows Update y de la Store.', termLabel: 'DISM y SFC terminando una reparación',
    c7h: 'Lee por qué se cerró tu PC', c7p: 'Pantallas azules, reinicios de golpe y errores de drivers y de disco de los últimos 30 días, en palabras normales.',
    c8h: 'Lleva tus programas a otro PC', c8p: 'Marca los que tienes y OptiEleven crea un archivo. Ábrelo en el PC nuevo y los instala todos.',
    inH: 'Un archivo instala OptiEleven', in1: 'Descarga OptiEleven-Setup.exe y ábrelo.', in2: 'Si sale la ventana azul, pulsa Más información y después Ejecutar de todas formas.', in3: 'Di que sí al permiso de administrador. Windows solo lo pide esta vez.',
    inWhy: 'Windows enseña esa ventana con los archivos sin una firma de pago. OptiEleven todavía no tiene una.',
    inAlt: 'Esa línea hace lo mismo desde PowerShell y comprueba el SHA256.', inZip: 'Descargar el zip', copy: 'Copiar', copied: 'Copiado',
    smartLabel: 'El aviso de Windows. Primer clic: Más información. Segundo clic: Ejecutar de todas formas',
    fqH: 'Preguntas', fqP: '¿Algo más? Abre un issue en GitHub y se responde allí.', fqLink: 'Abrir un issue', repoSub: 'Código, versiones e issues en GitHub',
    q1: '¿OptiEleven es gratis?', a1: 'Sí. Es de código abierto con licencia MIT, sin cuenta, anuncios ni versión de pago. La IA es gratis hasta su límite semanal. Solo pagas si añades tu propia clave de Claude, y se lo pagas a Anthropic.',
    q2: '¿OptiEleven envía algún dato?', a2: 'No tiene telemetría. Se conecta para las actualizaciones (GitHub, al abrir la app), los programas que instalas y las pruebas de conexión. Si lo permites, Steam y GOG reciben el nombre de un juego. Con tu clave, VirusTotal recibe la huella de un archivo. Cuando preguntas a la IA, recibe el informe y tu pregunta, sin tu nombre, el nombre del PC ni tus carpetas.',
    q3: '¿OptiEleven puede borrar mis archivos?', a3: 'Liberar espacio borra archivos temporales y restos de actualizaciones. Los archivos grandes y los duplicados solo se enseñan: eliges tú, y van a la Papelera.',
    q4: '¿Cómo desinstalo OptiEleven?', a4: 'Configuración, Aplicaciones, Aplicaciones instaladas, OptiEleven, Desinstalar. Antes, deshaz desde Deshacer cambios los ajustes que quieras recuperar: al quitar la app se quedan como están.',
    q6: '¿Puedo leer antes el código de OptiEleven?', a6: 'Sí. El proyecto entero está en GitHub, escrito en Rust, y GitHub construye cada versión a partir de ese código.',
    clH: 'Descarga OptiEleven para Windows 11', clP: 'Gratis y de código abierto. En español, inglés, francés y árabe, claro y oscuro.',
    ftLede: 'Un panel gratis y de código abierto para limpiar, ajustar y reparar Windows 11.', ftApp: 'App', ftProject: 'Proyecto', ftSource: 'Código fuente', ftReleases: 'Versiones', ftChangelog: 'Cambios', ftHelp: 'Ayuda',
    ftBug: 'Informar de un error', ftScript: 'Script de instalación', ftSafety: 'Seguridad', ftSecurity: 'Política de seguridad', ftLicence: 'Licencia MIT', ftMs: 'No está afiliado a Microsoft.',
    ftCredits: 'Iconos: Phosphor (MIT) y Simple Icons. Los nombres y logos de productos son marcas de sus dueños.',
    dlH: 'Tu descarga ha empezado', dl1: 'Abre OptiEleven-Setup.exe desde tus descargas.', dlAgain: 'Descargar otra vez',
    dlP: 'La ventana azul sale porque el archivo aún no está firmado. Acéptala solo si el archivo viene de optieleven.app o de GitHub.',
    dmH: 'OptiEleven funciona en Windows 11', dmP: 'Abre optieleven.app en tu PC para descargarlo. Copia la dirección para enviártela.', dmCopy: 'Copiar la dirección',
    nFile: 'Archivos',
    fiH: 'Comprueba un archivo antes de abrirlo',
    fiP: 'OptiEleven pregunta a Microsoft Defender y mira quién firma el archivo. Con tu clave gratis pregunta también a VirusTotal, donde opinan unos 70 antivirus. Te da un número y una palabra.',
    fiP2: 'El archivo se queda en tu PC. Solo se envía su huella, un código que lo identifica.',
    fileAlt: 'La página Comprobar un archivo: Setup.exe saca un 97 de 100 y la palabra Seguro. Ninguno de los 71 antivirus lo marca, Microsoft Defender no ve amenazas y está firmado',
    gamesAlt: 'La página Juegos con portadas dibujadas: debajo de cada portada, la calidad que puede dar este PC, de Baja a Muy alta',
    fpH: 'Medir FPS dice si un cambio ha servido',
    fpP: 'Juega un minuto antes del ajuste y otro después, en la misma escena. OptiEleven compara los dos y, cuando puede saberlo, dice qué frena el juego.',
    fpP2: 'Menos de un 3 % cuenta como igual, porque dos partidas iguales ya varían eso. Las cifras de la imagen son un ejemplo.',
    appsAlt: 'El apartado Apps de la misma ventana: desinstalar, actualizar e instalar programas, y los que están abiertos con la memoria que usan y un botón para cerrar cada uno',
    twP2: 'Si una actualización de Windows cambia alguno, OptiEleven te lo enseña.',
    tweaksAlt: 'La página Optimizar: faltan 17 ajustes recomendados, un botón que los aplica todos y, debajo, cada ajuste con un dibujo y su interruptor',
    q7: '¿Qué hay de nuevo en OptiEleven 3.2?',
    a7: 'La revisión del PC tiene una página nueva: cómo está tu PC de un vistazo, cada pieza con su marca y el arreglo al lado de cada punto. La 3.1 trajo un medidor encima de tus juegos y una ventana pequeña nueva junto al reloj. La versión 3 se abre en 0,3 segundos en el mismo ordenador, frente a los 3,4 de la 2.9, y se actualiza sola.'
  };
  // what is drawn like the app, by its English text: the same words the app uses in Spanish
  var APP = {
    'Open panel': 'Abrir panel', 'memory in use': 'memoria en uso', 'Your PC is fine': 'Tu PC va bien', 'Free up memory': 'Liberar memoria', 'Temp files': 'Temporales', 'Free on disk': 'Libres en disco', 'At startup': 'Al arrancar', 'Clean': 'Limpiar', 'Play': 'Jugar', 'More': 'Más',
    'Check': 'Revisar', 'Check my PC': 'Revisar mi PC',     '4.2 GB': '4,2 GB',         'Why does my PC take so long to start?': '¿Por qué tarda tanto en arrancar mi PC?',
    'Three programs open with Windows, and the system disk has 31 GB left. In Optimize, open When the PC starts and turn off the one you use least.': 'Tres programas se abren con Windows y al disco del sistema le quedan 31 GB. En Optimizar, abre Al encender el PC y quita el que menos uses.',
    'Junk files: 4.2 GB': 'Archivos basura: 4,2 GB', 'Temporary files and update leftovers': 'Temporales y restos de actualizaciones', 'Spotify opens with Windows': 'Spotify se abre con Windows', 'It still works when you open it': 'Sigue funcionando cuando lo abres',
    'Steam opens with Windows': 'Steam se abre con Windows',
    'Minimal telemetry': 'Telemetría al mínimo', 'The minimum your Windows edition allows.': 'Lo mínimo que permite tu edición de Windows.', 'No ads or suggestions': 'Sin anuncios ni sugerencias', 'No ads and no apps installed without asking.': 'Sin anuncios y sin apps que se instalen solas.',
    'No Recall or Click to Do': 'Sin Recall ni Click to Do', 'Nor the AI in Paint and Notepad.': 'Ni la IA de Paint y del Bloc de notas.', 'Activity history off': 'Sin historial de actividad', 'Windows stops logging what you open.': 'Windows deja de apuntar lo que abres.',
    'No Bing in Start': 'Sin Bing en el menú Inicio', 'Start search only searches your PC.': 'La búsqueda de Inicio solo busca en tu PC.', 'Widgets off': 'Sin widgets', 'Removes the news panel and its process.': 'Quita el panel de noticias y su proceso.',
    'Telemetry services off': 'Sin servicios de telemetría', 'DiagTrack and app inventory.': 'DiagTrack e inventario de apps.', 'Private typing and voice': 'Escritura y voz privadas', 'Windows stops learning from what you type.': 'Windows deja de aprender de lo que escribes.',
    'Quieter Edge': 'Edge más discreto', 'No preloading, shopping or Copilot sidebar.': 'Sin precarga, compras ni barra de Copilot.',
    'Turns off Recall, Click to Do, the AI in Paint and Notepad, and the AI service that starts with Windows (WSAIFabricSvc).': 'Desactiva Recall, Click to Do, la IA de Paint y del Bloc de notas, y el servicio de IA que arranca con Windows (WSAIFabricSvc).',
    'Safe': 'Seguro', 'In Recommended': 'En Recomendado', 'Moderate': 'Moderado', 'Change': 'Cambio', 'Now': 'Ahora', 'After': 'Después', 'not set': 'sin valor', 'Service WSAIFabricSvc, startup': 'Servicio WSAIFabricSvc, arranque', 'Automatic': 'Automático',
    'When applied, the original state is saved so you can revert it any time.': 'Al aplicarlo se guarda cómo estaba, para poder revertirlo cuando quieras.', 'Undo': 'Deshacer',
    '27 November': '27 de noviembre', 'Applied 3 privacy tweaks': '3 ajustes de privacidad aplicados', 'Minimal telemetry, No ads or suggestions, No Recall or Click to Do': 'Telemetría al mínimo, Sin anuncios ni sugerencias, Sin Recall ni Click to Do',
    'Freed memory': 'Memoria liberada', '1.4 GB of RAM and 812 MB of disk': '1,4 GB de RAM y 812 MB de disco', 'Installed 3 apps': '3 apps instaladas', '12 October': '12 de octubre', 'Mouse acceleration off': 'Sin aceleración del ratón', 'Game settings · 3 registry values': 'Juegos · 3 valores del registro',
    'Classic context menu': 'Menú contextual clásico', 'Interface · 1 registry key': 'Interfaz · 1 clave del registro', '3 September': '3 de septiembre', 'Best performance mode': 'Máximo rendimiento', 'Performance · power mode': 'Rendimiento · modo de energía', 'Cleaned up 4.2 GB': 'Limpieza de 4,2 GB', 'Temp files and update leftovers': 'Temporales y restos de actualizaciones',
    'Program folder': 'Carpeta del programa', 'Shortcut': 'Acceso directo', 'Service': 'Servicio', 'Scheduled task': 'Tarea programada', 'Firewall rule': 'Regla del firewall', "Has the program's name": 'Se llama como el programa',
    'Install 3 apps': 'Instalar 3 apps', 'Graphics driver failures': 'Fallos del driver de la gráfica', 'Blue screens': 'Pantallas azules', 'Disk errors': 'Errores de disco',
    'Processor': 'Procesador', 'Graphics card': 'Gráfica', 'Free space': 'Espacio libre', 'Enough': 'Suficiente', '70 GB needed, 31 GB left': 'Pide 70 GB, quedan 31 GB',
    'Windows protected your PC': 'Windows protegió su PC', 'Microsoft Defender SmartScreen prevented an unrecognized app from starting. Running this app might put your PC at risk.': 'SmartScreen de Microsoft Defender impidió el inicio de una aplicación desconocida. Si ejecuta esta aplicación, podría poner en riesgo su PC.',
    'More info': 'Más información', 'Run anyway': 'Ejecutar de todas formas', "Don't run": 'No ejecutar',
    "Fix": 'Arreglar',
    "Memory": 'Memoria',
    "4.6 GB free": '4,6 GB libres',
    "7.3 GB free": '7,3 GB libres',
    "2.7 GB": '2,7 GB',
    "Memory freed": 'Memoria liberada',
    "Disk": 'Disco',
    "Its own for sure": 'Suyo seguro',
    "Probably its own": 'Probablemente suyo',
    "Install 3 programs": 'Instalar 3 programas',
    "Installed 3 programs": '3 programas instalados',
    "14 programs": '14 programas',
    "Installed": 'Instalado',
    "Installing, 6 of 14": 'Instalando, 6 de 14'
  };
  var META = {
    en: [document.title, $('meta[name=description]').content],
    es: ['OptiEleven: Windows 11 a punto, gratis y con marcha atrás', 'Un botón revisa tu PC y dice qué está en riesgo y qué puede ir mejor, con su arreglo. Gratis, de código abierto y para Windows 11.']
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
  // English, unless the visitor chose Spanish with EN/ES
  if (saved === 'es') setLang('es');
  // the entrance of the title writes it again when it ends, so a language chosen before that is set once more
  setTimeout(function () { if (lang === 'es') setLang('es'); }, 2600);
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
  var still = matchMedia('(prefers-reduced-motion: reduce)'), point = function (n) { return lang === 'es' ? String(n).replace('.', ',') : String(n); };
  function run(ms, step) { var from = performance.now(); (function next(now) { var t = Math.min(1, (now - from) / ms); step(t); if (t < 1) requestAnimationFrame(next); })(from); }
  var desk = $('.desk'), freed = $('[data-count]'), turn = 0;
  function play() {
    var mine = ++turn; desk.classList.remove('is-play'); void desk.offsetWidth; desk.classList.add('is-play');
    if (still.matches) return;
    // the number of the pill counts while the ring of the logo fills
    setTimeout(function () { if (mine === turn) run(900, function (t) { if (mine === turn) freed.textContent = point((freed.dataset.count * (1 - Math.pow(1 - t, 3))).toFixed(1)) + ' GB'; }); }, 3350);
  }
  setTimeout(play, 700);
  desk.addEventListener('mouseenter', function () { var a = desk.getAnimations ? desk.getAnimations({ subtree: true }).filter(function (x) { return /^(bw|freed)-/.test(x.animationName || '') && x.playState === 'running'; }) : []; if (!a.length) play(); });

  // ---------- the meter over the game: a line of the last FPS that moves for a few seconds when it is seen, and again under the pointer
  var meter = $('.meter'), fps = $('.meter__fps b'), of = {}, busy = false, line = [];
  $$('[data-of]', meter).forEach(function (e) { of[e.dataset.of] = e; });
  for (var i = 0; i < 30; i++) line.push(146 + 3 * Math.sin(i / 3) - (i === 9 || i === 22 ? 13 : 0));
  function draw() {
    var d = line.map(function (v, i) { return (i ? 'L' : 'M') + (i * 110 / 29).toFixed(1) + ' ' + Math.max(2, 40 - (v - 110) * .8).toFixed(1); }).join('');
    $('.meter__path').setAttribute('d', d); $('.meter__area').setAttribute('d', d + 'L110 44L0 44Z');
  }
  function put(e, v) { e.textContent = v; var bar = e.closest('.meter__one'); if (bar) $('i', bar).style.setProperty('--v', v + '%'); }
  function drive() {
    if (busy || still.matches) return; busy = true; var n = 0;
    var tick = setInterval(function () {
      n++; var last = n === 14, v = last ? 147 : Math.round(146 + 4 * Math.sin(n / 1.7) - (n === 6 ? 15 : 0));
      line.shift(); line.push(v); draw(); fps.textContent = v;
      put(of.gpu, last ? 96 : 95 + n % 4); put(of.cpu, last ? 41 : 39 + (n * 5) % 7); put(of.ram, 88);
      if (last) { clearInterval(tick); busy = false; }
    }, 320);
  }
  draw();
  new IntersectionObserver(function (seen, eye) { if (seen[0].isIntersecting) { eye.disconnect(); drive(); } }, { threshold: .6 }).observe(meter);
  meter.addEventListener('mouseenter', drive);
})();
