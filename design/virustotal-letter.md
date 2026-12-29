# Letter to VirusTotal

To send from the form of technical support of VirusTotal (https://www.virustotal.com/gui/contact-us/technical-support), with the address of the owner: subject "I have a technical support question", support in "Integrations". Nothing was sent.

## In English (this one is sent)

**Subject:** Permission to use the Public API in a free, open-source Windows app

Hello,

I make OptiEleven, a free and open-source app for Windows 11 (MIT license, https://github.com/bila4l4/OptiEleven). It has no ads, no paid version and no telemetry.

The next version helps people decide whether a file is safe before they open it. It joins the scan of Microsoft Defender, the digital signature and, if you allow it, what VirusTotal knows of the file. I would like to ask for your permission before I use your service for this.

How it would work:

- The app sends only the SHA-256 of one file, when the person chooses it. It never uploads files and never checks folders.
- The questions go through a small server of mine, so your API key is never inside the app. The server allows 4 questions a minute and 480 a day for everybody.
- The app shows how many engines flag the file, names VirusTotal as the source and links to your report. It also shows a score of its own, and says that the score is not from VirusTotal.
- It says that it does not replace an antivirus.

My questions:

1. May I use one Public API key like this, in a free app that is not commercial?
2. If not, is there a plan for open-source projects, or is it fine if each person adds their own free key?
3. May the server keep the answer for a file for some days, to ask you less?
4. Is there anything that you want me to change in how I name or show VirusTotal?

Until you answer, my server asks you nothing: it has no key of yours. The app only asks with the key that each person gets from you.

Thank you,
OptiEleven (bila4l4 on GitHub)

## En español (para leerla antes de enviarla)

**Asunto:** Permiso para usar la API pública en una app de Windows gratuita y de código abierto

Hola:

Hago OptiEleven, una app gratuita y de código abierto para Windows 11 (licencia MIT, https://github.com/bila4l4/OptiEleven). No tiene anuncios, ni versión de pago, ni telemetría.

La próxima versión ayuda a decidir si un archivo es seguro antes de abrirlo. Junta el análisis de Microsoft Defender, la firma digital y, si lo permitís, lo que VirusTotal sabe del archivo. Quiero pediros permiso antes de usar vuestro servicio para esto.

Cómo funcionaría:

- La app envía solo el SHA-256 de un archivo, cuando la persona lo elige. Nunca sube archivos ni revisa carpetas.
- Las preguntas pasan por un servidor pequeño mío, así que vuestra clave nunca está dentro de la app. El servidor permite 4 preguntas por minuto y 480 al día entre todos.
- La app enseña cuántos motores marcan el archivo, nombra a VirusTotal como fuente y enlaza a vuestro informe. También enseña una nota propia, y dice que esa nota no es de VirusTotal.
- Dice que no sustituye a un antivirus.

Mis preguntas:

1. ¿Puedo usar así una clave de la API pública, en una app gratuita que no es comercial?
2. Si no, ¿hay un plan para proyectos de código abierto, o está bien que cada persona ponga su propia clave gratuita?
3. ¿Puede el servidor guardar la respuesta de un archivo unos días, para preguntaros menos?
4. ¿Queréis que cambie algo en cómo nombro o enseño VirusTotal?

Hasta que contestéis, mi servidor no os pregunta nada: no tiene ninguna clave vuestra. La app solo pregunta con la clave que cada persona os pida.

Gracias,
OptiEleven (bila4l4 en GitHub)
