# *rangée*

Tu propio programa de fotos para importar, clasificar, compartir y respaldar. Funciona solo en tu ordenador.

![La mascota de rangée](../../bowerbird.svg)

## Índice

- [Para qué sirve *rangée*](#para-qué-sirve-rangée)
- [Palabras que se usan aquí](#palabras-que-se-usan-aquí)
- [Primeros pasos](#primeros-pasos)
- [Un flujo de trabajo típico](#un-flujo-de-trabajo-típico)
- [Tus fototecas](#tus-fototecas)
- [Copias de una fototeca](#copias-de-una-fototeca)
- [Traer a casa las fotos de un viaje](#traer-a-casa-las-fotos-de-un-viaje)
- [Cuentas](#cuentas)
- [Hacer la copia de seguridad en línea](#hacer-la-copia-de-seguridad-en-línea)
- [Importar](#importar)
- [Las tareas, y salir mientras están en curso](#las-tareas-y-salir-mientras-están-en-curso)
- [Mensajes](#mensajes)
- [Recuerdos](#recuerdos)
- [Explorar](#explorar)
- [Clasificar las fotos](#clasificar-las-fotos)
- [Lo que *rangée* calcula a partir de las fotos](#lo-que-rangée-calcula-a-partir-de-las-fotos)
- [Personas](#personas)
- [Los lugares y el mapa](#los-lugares-y-el-mapa)
- [Cámaras](#cámaras)
- [Buscar](#buscar)
- [Otros programas](#otros-programas)
- [Scripts](#scripts)
- [Dejar entrar a un asistente de IA](#dejar-entrar-a-un-asistente-de-ia)
- [Compartir en Immich](#compartir-en-immich)
- [Compartir en Pixelfed](#compartir-en-pixelfed)
- [Compartir un álbum como página web](#compartir-un-álbum-como-página-web)
- [Licencia, texto y marca de agua en las fotos compartidas](#licencia-texto-y-marca-de-agua-en-las-fotos-compartidas)
- [Verificar, y la salud de los discos](#verificar-y-la-salud-de-los-discos)
- [Cómo se guardan las fotos en la fototeca](#cómo-se-guardan-las-fotos-en-la-fototeca)
- [La privacidad y la red](#la-privacidad-y-la-red)
- [Configuración](#configuración)
- [Teclado](#teclado)
- [Qué funciona y dónde](#qué-funciona-y-dónde)
- [Lo que aún falta](#lo-que-aún-falta)
- [Nombres y marcas](#nombres-y-marcas)

## Para qué sirve *rangée*

![rangée: de dónde vienen las fotos, dónde se guardan y con qué trabaja](overview.svg)

*rangée* está pensado para sustituir a los servicios de fotos en línea por algo que es tuyo: un
solo programa que importa, clasifica, comparte y respalda, y que funciona en
tu propio ordenador, sin cuenta ni suscripción.

![Una nube de las funciones de rangée](features.svg)

*rangée* no es un servicio en línea (SaaS), y no hay que instalar ningún
servidor, absolutamente ninguno. Instálalo en tu ordenador: eso es todo. Solo si
quieres una copia de seguridad en línea, o compartir un álbum como página web,
dale las claves de **tu** bucket de S3, o las credenciales de **tu** servidor
FTP. Los alquilas a la empresa que elijas, o los gestionas tú. Ningún servidor
de *rangée* contiene tus fotos.

La copia de seguridad cifrada va a tu propio almacenamiento compatible con S3,
que alquilas o gestionas tú, o a tu servidor por SFTP, FTPS o FTP, como el de tu
sitio web. Un álbum se puede compartir como página web desde esos mismos
lugares. Con tu fototeca, una copia sincronizada en un segundo disco o un NAS, y
esa copia de seguridad en otro lugar, tus fotos siguen la [regla
3-2-1](https://en.wikipedia.org/wiki/Backup#3-2-1_backup_rule): tres copias, en
dos tipos de soporte, una de ellas fuera de casa.

*rangée* saca las fotos de una tarjeta de memoria, un teléfono o una cámara,
las pone en una fototeca tuya, demuestra que cada copia es igual que su
original, y luego te ayuda a encontrarlas, clasificarlas y compartirlas. Un
teléfono o una cámara que aparece como un disco normal se lee como una tarjeta
de memoria. Si no, se lee mediante
[PTP](https://en.wikipedia.org/wiki/Picture_Transfer_Protocol).

Se apoya en unas pocas decisiones:

- **Tus fotos siguen siendo tuyas, y siguen siendo legibles.** Son archivos
  corrientes en carpetas corrientes, con la fecha y el álbum en el nombre.
  Nada necesita *rangée* para abrirse, moverse o comprobarse.
- **Una copia solo cuenta cuando está demostrada.** Cada archivo se lee de
  nuevo desde la fototeca y se compara con su original antes de que *rangée*
  diga que está importado, y antes de eliminar nada de la tarjeta.
- **La fototeca está completa por sí sola.** Todo lo que *rangée* sabe de tus
  fotos se guarda en la fototeca, junto a ellas. El equipo solo guarda las
  preferencias y, para la página de inicio, unas pequeñas imágenes y los
  números de tus fototecas. Conecta su disco a otro equipo y todo está ahí.
- **Los originales no se modifican nunca.** Lo que dices de una foto va en
  un pequeño archivo estándar junto a ella.
- **Funciona sin internet.** En un tren, en un avión o en medio de la nada,
  *rangée* importa, comprueba, explora, busca, clasifica, encuentra las caras,
  escribe los pies de foto y copia en otro disco, sin ninguna conexión. Solo la
  copia de seguridad en línea y compartir en línea necesitan una, por supuesto.
  Hasta el mapa del mundo y los nombres de las poblaciones vienen con *rangée*.
  Un LLM se descarga una vez y luego funciona sin conexión.
- **Nada sale del equipo si no lo pides.** Las caras, la calidad y las
  descripciones se calculan en tu equipo. Las excepciones se indican en [La
  privacidad y la red](#la-privacidad-y-la-red).
- **Nada se elimina a tus espaldas.** Las fotos van a una papelera de la
  que puedes recuperarlas; vaciarla es la única manera en que *rangée*
  elimina una foto.

*rangée* está en una fase temprana: versión 0.1.0, desarrollada y probada en
Linux.

### Por qué es importante que todo sea local

- **Tus datos siguen siendo tuyos, y solo tuyos.** Tus fotos, las caras de tu
  familia y de tus amigos y los lugares a los que vas están en tus propios
  discos. Ninguna empresa los lee, los vende ni entrena una IA con ellos.
- **Sin fugas de datos en *rangée*.** *rangée* no tiene cuentas ni servidor que
  guarde tus fotos: allí no hay nada que robar. Lo poco que pasa por la red
  se indica en [La privacidad y la red](#la-privacidad-y-la-red).
- **Aun así tienes copias de seguridad.** Local no significa una sola copia:
  con la regla 3-2-1, una copia está fuera de casa. La copia de seguridad en
  línea se cifra antes de salir, y quien la almacena no puede leerla.
- **Modelos de IA pequeños, no enormes.** Los que encuentran las caras y
  leen el texto pesan unos 70 MB. Un LLM, si quieres uno, pesa unos pocos
  gigabytes. Funcionan en tu equipo, no en un centro de datos, trabajan sin
  red, y no se paga nada por foto.
- **Poca electricidad.** En el portátil que medimos, todos los análisis de
  1000 fotos gastan unos 80 Wh: 6 para la calidad, las fotos parecidas y las
  caras, 15 para leer el texto, y unos 61 para el LLM que las describe. Es
  una bombilla de 10 W encendida durante 8 horas. [Cómo se midió, en
  inglés](https://github.com/benjaminbellamy/rangee/blob/main/docs/benchmark.md#all-the-analyses-of-1000-photos)

### Tu libertad

*rangée* es software libre, bajo la GNU GPL, versión 3 o posterior. Tienes
derecho a:

- **usarlo**, gratis, tanto como quieras y para cualquier cosa;
- **estudiarlo**: todo su código fuente es público;
- **modificarlo** como quieras;
- **distribuirlo**, y también tus versiones modificadas, siempre que
  entregues el código fuente y respetes la GPL. Quienes lo reciben tienen
  entonces los mismos derechos que tú.

## Palabras que se usan aquí

- **Fototeca**: la carpeta que contiene tus fotos. Puede estar en tu equipo, en
  un disco externo o en la red.
- **Fototeca abierta**: una fototeca cuyos álbumes ves y cambias. Puede haber
  varias abiertas a la vez.
- **Fototeca de importación**: la fototeca abierta a la que van tus fotos
  nuevas. Solo hay una.
- **Copia sincronizada**: una fototeca que contiene los álbumes de otra.
  **Sincronización** la pone al día.
- **Origen**: de dónde vienen las fotos: una tarjeta de memoria, un
  teléfono o una cámara conectados por USB, o cualquier carpeta.
- **Álbum**: un grupo de fotos con nombre, que es una carpeta de la fototeca.
  Las fotos sin álbum se guardan por día.
- **Foto**: una imagen con todos sus archivos. Un archivo RAW y el JPEG del
  mismo nombre son una sola foto.
- **Suma de verificación**: una huella del contenido de un archivo. Dos
  archivos con la misma suma de verificación son iguales.
- **Papelera**: una carpeta oculta donde las fotos quitadas esperan hasta
  que la vacías.
- **Tareas**: el panel de la parte inferior de la ventana que muestra lo
  que *rangée* está haciendo, ha hecho y tiene pendiente.

### Las copias toman álbumes, compartir toma fotos

![Dónde están tus álbumes: fototecas, copias, copias de seguridad y fotos compartidas](places.svg)

- **Una copia en otra fototeca toma álbumes.** Van todas las fotos de un álbum,
  o ninguna.
- **Una copia de seguridad en línea toma álbumes.** Van todas las fotos de un
  álbum, o ninguna.
- **Compartir toma las fotos que quieras.** Una foto, varias o un álbum entero.

Eliges álbum por álbum. No hay grupos de álbumes que se copien juntos: cada
álbum tiene su propia elección, para cada copia y cada copia de seguridad. Para
dejar una foto fuera de una copia o de una copia de seguridad, muévela a otro
álbum.

Un nombre es un solo álbum en todas tus fototecas. *rangée* no crea un álbum
con el nombre de otro, aunque su fototeca no esté conectada: dice qué fototeca
lo tiene. Cuando dos fototecas que nunca se habían encontrado tienen cada una
un álbum con el mismo nombre y otras fotos, un mensaje te pide cambiar el
nombre de uno.

## Primeros pasos

La primera vez que se abre, *rangée* muestra **Primeros pasos**: nueve pasos que
te ayudan a empezar. Puedes saltarte cualquiera, salir en cualquier momento y
volver a abrirlos desde el menú de arriba a la derecha o desde la página de
inicio.

Los pasos, en orden:

1. **Bienvenida**: qué hace *rangée*.
2. **Ollama**: solo hace falta para que se escriban por ti títulos, pies de
   foto, palabras clave, publicaciones y scripts. El paso dice si está, y puede
   instalarlo. Consulta [Instalar Ollama](ai.md#instalar-ollama).
3. **Un modelo**: ocho para elegir, con su tamaño y lo que cada uno hace bien.
   Basta con uno.
4. **El mapa detallado**: ya hay un mapa sencillo. El detallado solo sirve si
   tus fotos contienen su posición. Consulta [Los lugares y el
   mapa](#los-lugares-y-el-mapa).
5. **Música** para los pases de diapositivas.
6. **Tu fototeca**: empieza una y luego importa tus primeras fotos.
7. **Lo que *rangée* hace después por sí solo**: calidad, fotos parecidas,
   caras.
8. **Copias y copia de seguridad**, para no perder nunca una foto.
9. **Compartir**, si quieres.

No se descarga nada hasta que pulsas un botón. Una descarga sigue mientras lees
los pasos siguientes: se ve en el panel Tareas, donde puedes detenerla. Solo la
instalación de Ollama no se puede detener.

## Un flujo de trabajo típico

![Un flujo de trabajo típico](workflow.svg)

1. Conecta la tarjeta de memoria y el disco de la fototeca de importación.
2. En la página Importar, marca los días que quieres importar y da un
   nombre de álbum a los que van juntos.
3. Pulsa Importar. Cada archivo se copia y se verifica; después, si lo has
   pedido, se quita de la tarjeta lo que se ha verificado.
4. *rangée* calcula la calidad de las fotos, agrupa las que se parecen,
   busca las caras y puede escribir pies de foto, según lo marcado en la
   página Importar.
5. Abre el álbum. Las fotos parecidas están juntas en un marco: haz clic en
   su etiqueta para seleccionarlas, compáralas una al lado de otra, y marca
   las malas para la papelera.
6. Pon estrellas, etiquetas de color, un título, un pie de foto y palabras
   clave. Nombra a las personas.
7. Revela los archivos RAW en darktable o en otro programa; *rangée* muestra
   la copia editada.
8. Comparte las fotos elegidas en tu servidor Immich, en Pixelfed o como
   página web.
9. De vez en cuando, verifica las fototecas: cada archivo se lee de nuevo y se
   compara con su suma de verificación.

## Tus fototecas

La página de inicio muestra las fototecas que *rangée* conoce, los orígenes
conectados, y el lugar donde se comparte una vez configurado.

- **Abrir una fototeca…** pide una carpeta. Si es una fototeca de *rangée*, se
  abre. Si no, *rangée* pregunta si quieres guardar ahí tus fotos nuevas:
  entonces crea en ella una carpeta oculta `.rangee`, no cambia nada más de lo
  que ya hay allí, y esa fototeca pasa a ser la de importación.
- La ficha de una fototeca dice primero qué es: **Este ordenador**, **Disco
  externo** o **NAS**; luego su estado: fototeca de importación, fototeca
  abierta, copia sincronizada, conectada pero no abierta, sin enchufar, no
  conectada; y si está bloqueada. Lo dice también cuando la fototeca no está,
  con lo que hay que hacer para ver sus fotos. **Conectada, sin fotos de
  *rangée*** quiere decir que el disco está ahí, pero no contiene ninguna
  fototeca.
- El interruptor de la ficha de una fototeca la abre, junto a las que ya lo
  están: ves entonces juntos los álbumes, las fechas, los lugares y las
  personas de todas. Desactivarlo cierra la fototeca. Eso no cambia nada en
  ella y no expulsa su disco.
- **Importar aquí**, en la ficha de una fototeca abierta, envía allí tus fotos
  nuevas a partir de entonces. Si cierras la fototeca de importación o
  desenchufas su disco, ninguna otra ocupa su lugar: *rangée* nunca elige por
  ti.
- La ficha de una fototeca muestra el tamaño y el espacio libre de su disco,
  sus últimas fotos y su salud. Debajo, **Abrir**, **Importar** o **Importar
  aquí** hacen lo habitual. **Más** contiene el resto: sus informes de salud,
  **Cerrar esta fototeca**, o quitarla de la lista (no se elimina nada de la
  fototeca). Las fotos siguen en la ficha, en gris, cuando la fototeca no está
  conectada.
- Una carpeta de red debe conectarse primero en el gestor de archivos;
  después *rangée* puede volver a conectarla con un clic. Es más lenta, y
  sus bases de datos pueden dañarse si la conexión se corta mientras
  *rangée* escribe.
- Mientras *rangée* trabaja en una fototeca, deja en ella una marca con el
  nombre del equipo. Una fototeca marcada por otro equipo no se abre sola:
  *rangée* dice qué equipo y desde cuándo, y pregunta antes de usarla de todos
  modos. Así se evita que dos equipos trabajen a la vez en la misma carpeta de
  red.

### Lo que permite cada fototeca

- **Fototeca de importación**: ves, cambias, compartes y copias en línea sus
  álbumes, y tus fotos nuevas van a ella.
- **Fototeca abierta**: lo mismo, sin las fotos nuevas.
- **Copia sincronizada**: **Sincronización** la llena. Puedes abrirla en lugar
  de su original.
- **Una fototeca no conectada**: sus álbumes siguen en la lista, en gris. Una
  búsqueda dice qué fototeca los tiene.
- **Una fototeca que has bloqueado**: ves, compartes y copias en línea sus
  álbumes, pero nada cambia en ella. Consulta [Bloquear una
  fototeca](#bloquear-una-fototeca).

Una copia de seguridad en línea no es una fototeca: nunca se abre, solo se
[explora](#explorar-la-copia-de-seguridad) y se
[restaura](#restaurar-las-fotos), entera o en parte.

Los recuerdos y tu asistente de IA solo miran la fototeca de importación.

Cada fototeca lleva además la lista de los álbumes de tus otras fototecas, con
cuatro imágenes pequeñas de cada uno, pero nunca tus claves ni tus contraseñas.
En un equipo nuevo, abre la última fototeca que usaste: *rangée* las conoce
entonces todas.

### Empezar una fototeca nueva

Cuando tu disco esté casi lleno, pulsa **Empezar una fototeca nueva…** en la
página de inicio y elige una carpeta vacía en el nuevo. Tus fotos nuevas van
allí a partir de entonces. La fototeca antigua sigue abierta y no se copia
nada: sus álbumes se quedan donde están.

La carpeta debe estar vacía. Puede ser un disco entero: lo que el sistema pone
allí por su cuenta, como su papelera o `lost+found`, no cuenta.

Un álbum está en una sola fototeca. Para continuar uno antiguo, da otro nombre
al nuevo, como «Familia 2027» después de «Familia 2026».

### Mover fotos a otra fototeca

Cuando las dos fototecas estén abiertas, selecciona las fotos, pulsa **Mover**
y elige un álbum de la otra fototeca. Las fotos se copian allí y se comprueban.
Las primeras van después a la papelera del álbum que dejan.

### Bloquear una fototeca

Puedes bloquear una fototeca para protegerla: entonces solo se mira, y ningún
error puede cambiarla. *rangée* nunca bloquea una por su cuenta. Bloquea una
fototeca antigua que está llena, o una que prestas: marca **Bloquear esta
fototeca** en el menú **Más** de su ficha, en la página de inicio; desmárcalo
para desbloquearla. Mientras tanto, la ficha dice **Bloqueada por ti**.

- No se puede añadir, mover, renombrar, marcar, enviar a la papelera ni borrar
  nada. Los corazones, los pies de foto, las palabras clave, las personas y los
  lugares se quedan como están. *rangée* dice que la fototeca está bloqueada
  cuando lo intentas.
- Puedes seguir mirando las fotos, buscar, verificar los archivos, hacer la
  copia de seguridad y compartir. De una foto compartida, solo se escribe su
  enlace en la fototeca.
- La sincronización se rechaza cuando una de las dos fototecas está bloqueada.
- Las fotos por analizar esperan a que se desbloquee la fototeca.
- El bloqueo se guarda en la fototeca: vale en cualquier equipo. No detiene a
  otros programas ni al gestor de archivos.

### Los números de la página de inicio

Las fichas de arriba de la página de inicio dicen cómo están tus fotos.
Pulsa una para saber más.

- **3 copias, 2 tipos de disco, 1 en otro lugar** son las tres partes de la
  regla 3-2-1. Verde: todas tus fotos la siguen. Rojo: ninguna la sigue.
  Amarillo: algunas la siguen, y *rangée* dice cuántos álbumes la siguen
  enteros, como **1 de 3 álbumes**; o cuántas fotos no la siguen, cuando no
  están en ningún álbum o no están en las fototecas abiertas. Dos carpetas del
  mismo disco cuentan como una sola copia, y un lugar donde se comparte no es
  una copia.
- La copia de seguridad cifrada en línea cuenta como una copia guardada en
  otro lugar, en un tipo de disco aparte. Las fotos aún sin enviar ponen la
  regla en amarillo.
- *rangée* no puede saber dónde se guarda un disco. Para decirlo, marca **Se
  guarda en otro lugar** en el menú **Más** de su ficha.
- **Fotos** cuenta las fotos de las fototecas abiertas; después, las que son
  accesibles ahora, en todas las fototecas conectadas; después, todas las que
  *rangée* conoce, también en las fototecas ausentes. Cada foto cuenta una sola
  vez, aunque tenga varias copias.
- **Libres** es el espacio que queda en todos tus discos, con lo que ocupan tus
  fotos y los demás archivos.
- **almacenamiento en línea** es lo que cuestan de verdad tus
  almacenamientos en OVH, este mes hasta ahora y el mes anterior. La ficha
  solo aparece cuando *rangée* ha podido leerlo: consulta [Lo que cuesta de
  verdad](#lo-que-cuesta-de-verdad).
- Los álbumes, cámaras, objetivos, países, caras y palabras clave son los de
  las fototecas abiertas.
- Pulsar la ficha 3-2-1 dice a cuántas fotos les falta una copia, y pulsar
  **Libres** da el espacio en detalle. **Fotos** abre la Cronología, las
  caras abren la página de personas, y las demás muestran su sección del
  panel izquierdo.
- Una ficha **Papelera**, junto a la primera fototeca, muestra cuatro de las
  fotos de las fototecas abiertas marcadas para la papelera o que ya están en
  la papelera de su álbum. Dice cuántas hay, cuántos álbumes tienen fotos en la
  papelera y el espacio que ocupan, o que la papelera está vacía. Su botón es
  el paso siguiente: **Mover todas a la papelera**, luego **Vaciar la
  papelera…**, que pregunta antes. **Desmarcar todo** y **Restaurar todas**
  están en **Más**. Un clic en la ficha muestra todas las fotos de la papelera.
- Un clic en una fototeca abierta abre el último álbum que miraste en ella.
- Una tarjeta **Álbumes compartidos** representa cada cuenta desde la que
  compartes álbumes como página web. Muestra cuatro de sus fotos y dice
  cuántos álbumes y fotos hay allí. Al pulsarla, se ve la lista.
- Un lugar que no contiene nada lo dice. Un signo de interrogación significa
  que *rangée* no conoce sus fotos, y la tarjeta dice por qué.

Para las fototecas que no están conectadas, los números son los de la última
vez que lo estuvieron. *rangée* los guarda en tu equipo, y los elimina cuando
quitas la fototeca de la lista.

## Copias de una fototeca

Una copia es una segunda fototeca, o una carpeta en un NAS, que contiene los
mismos álbumes que una de tus fototecas, su original: las mismas carpetas,
legibles sin *rangée* como las primeras. Nada pasa de una a otra por sí solo:
tú pides cada sincronización.

- **Hacer una copia sincronizada…**, en la página de inicio, pide una carpeta
  vacía. Si hay varias fototecas abiertas, primero pregunta cuál copiar: una
  copia es la de una sola fototeca. **Copiar todo** copia enseguida todos los
  álbumes y, en cada sincronización, los que hagas después. **Elegir los
  álbumes** no copia nada todavía: primero dices cuáles.
- La tarjeta de una copia lleva la mención **Copia sincronizada**. Dice lo que
  haría una sincronización: archivos por traer, archivos por mover a la
  papelera, cosas dichas de las fotos por llevar; o que es igual que su
  original.
- **Sincronización**, en esa ficha, inicia una sincronización. Funciona como
  una tarea, muestra su avance y se puede detener; lo que queda se hace la
  próxima vez. **Hacer ahora todas las copias**, en **Más** de la ficha de la
  primera fototeca, sincroniza una tras otra todas las copias que están
  conectadas, y luego envía las copias de seguridad en línea.
- **Comprobar**, en **Más** de esa tarjeta, vuelve a leer cada foto de la
  copia y la compara con su suma de comprobación. Los archivos dañados o que
  faltan aparecen en el Registro. Puede tardar horas y se puede detener; la
  siguiente comprobación empieza entonces desde el principio.
- Para abrir una copia en lugar de su original, activa el interruptor de su
  ficha, o elige **Abrir esta copia** en **Más**. Si las dos son iguales, se
  hace al instante. Si no, *rangée* pregunta y dice qué le falta a cada una:
  **Sincronizar y luego cambiar**, **Cambiar ahora** o **Cancelar**. Una
  sincronización detenida o que falla deja la fototeca abierta como está.
- Cuando la fototeca que dejas está ausente, no se pueden comparar: el cambio
  se hace, y la ficha lo dice. La ficha de una copia dice cuándo se sincronizó
  por última vez.
- Una copia que solo contiene algunos álbumes también se puede abrir: su ficha
  dice cuántos contiene. Lo que importes en ella irá, en la próxima
  sincronización, a una fototeca que guarde todos los álbumes.

Lo que hace una sincronización:

- Lleva a cada copia los archivos que la otra tiene de más. Cada archivo se
  vuelve a leer y se compara con su suma de comprobación.
- Una foto tirada en una copia va a la papelera de la otra, de donde se
  puede recuperar.
- Lo que se dice de una foto pasa a la otra copia: estrellas, etiqueta,
  textos y palabras clave; su marca; su posición; los nombres de las caras.
  Cuando las dos copias cambiaron el mismo tipo de cosa, queda la más
  reciente; dos tipos distintos se conservan ambos.
- Lo que se calculó (calidad, caras, pies de foto) y dónde se compartieron las
  fotos también se lleva.
- Una copia marcada como en uso por otro ordenador no se sincroniza.

### Elegir los álbumes de una copia

Una copia puede contener solo algunos álbumes, para un disco más pequeño o
un NAS. **Un álbum se copia entero o no se copia**, nunca solo algunas de
sus fotos.

Ninguna fototeca está por encima de las demás: cada una contiene todos los
álbumes, o solo algunos. En la configuración, en General, **Cada sincronización
también trae los álbumes que faltan a** tiene un interruptor para cada fototeca
abierta. Actívalo para la que deba contenerlo todo, como la de tu disco grande:
cada sincronización copia en ella los álbumes que solo están en sus copias. Al
principio está activado. Si lo desactivas, la fototeca conserva los álbumes que
contiene y solo recibe los que elijas.

Cada álbum tiene un estado para cada copia, como para cada copia de
seguridad en línea:

- **Predeterminado**: hace lo que dice la copia. **Copiar todos los álbumes
  de forma predeterminada**, en la configuración de la copia, es sí o no, y
  vale también para los álbumes que hagas después.
- **Copiar**: va allí, sea cual sea la opción predeterminada.
- **No copiar**: no se guarda allí, sea cual sea la opción predeterminada.

El estado se elige en los mismos sitios que el de la copia de seguridad en
línea: en la página de los álbumes; en el menú del álbum, en **Copias
locales**; en el panel derecho, cuando el álbum está abierto y no hay ninguna
foto seleccionada; y en la página Importar, para un álbum nuevo. Se puede
elegir desde cualquiera de tus fototecas. Nada se copia ni se elimina antes de
la próxima sincronización.

**«No copiar» elimina el álbum de la copia.** La copia de seguridad en línea
es distinta: allí, un álbum que ya no copias sigue en línea.

- Primero se te pregunta. En la próxima sincronización, el álbum se sincroniza;
  luego cada foto se vuelve a leer en la fototeca original y se compara. Una
  foto que falta o está dañada allí se queda en la copia, y *rangée* te dice
  cuál es.
- Un álbum se queda entero en la copia, y *rangée* te dice por qué, cuando su
  papelera allí aún contiene fotos, o cuando contiene archivos que la fototeca
  original no tiene, como los de darktable.
- Al desactivar **Copiar todos los álbumes de forma predeterminada**, *rangée*
  pregunta si los álbumes que ya están en la copia se conservan o se
  eliminan.
- Un álbum hecho en la copia va a la fototeca original si esta guarda todos los
  álbumes, y se queda en la copia.
- Un álbum que debe salir de las dos fototecas se queda en una de ellas.

**Configuración**, en **Más** de la ficha de una copia, abre una ventana con
su carpeta, su espacio, lo que hará la próxima sincronización y si todos los
álbumes van allí de forma predeterminada. Una sincronización no empieza si no
hay espacio suficiente. **Quitar de esta lista**, también en **Más**, saca
una copia de la página de inicio, y lo que contiene se queda en su disco.
Cuando una copia no está conectada, los álbumes muestran lo último que se vio
en ella, con la fecha, y no se puede elegir nada para ella.

Aún no se lleva: el contenido de la papelera, los archivos que otros
programas escriben junto a las fotos, y las copias editadas.

## Traer a casa las fotos de un viaje

De viaje, puedes trabajar en una fototeca del portátil y luego traer sus fotos
a la fototeca que usas en casa. Las dos están separadas, no son copias una de
otra.

1. Conecta la fototeca de casa. Si no es la fototeca de importación, pulsa
   **Importar aquí** en su ficha.
2. En la ficha de la fototeca del portátil, abre **Más** y luego **Llevar sus
   fotos a la fototeca de importación…**.
3. Marca los álbumes que quieres traer. Cada uno dice cuántas de sus fotos
   son nuevas.
4. Sigue el avance en **Tareas**. Se puede detener; repite lo mismo para
   traer el resto.
5. Al final, elige si dejas las fotos en el portátil o las mueves a su
   papelera.

Qué se trae, y cómo:

- Una foto se reconoce por su contenido. La que la fototeca de casa ya tiene,
  incluso en otro álbum o con otro nombre, no se copia de nuevo. La que está en
  su papelera se omite.
- Cada archivo se vuelve a leer y se compara. Un archivo dañado en el
  portátil no se copia, y el **Registro** dice cuál es.
- Cuando las dos fototecas tienen un álbum con el mismo nombre y otras fotos,
  una ventana te pregunta: **Renombrar** el del portátil o **Fusionar** los
  dos. Al fusionarlos, las fotos del portátil se copian en el álbum de casa.
  Después eliges qué pasa en el portátil: no cambiar nada, mover sus fotos a su
  papelera o copiar en él las que le faltan.
- Una foto distinta con el mismo nombre recibe un número, junto con su
  archivo raw.
- Lo que se dice de una foto y lo que se calculó vienen con ella. Cuando las
  dos fototecas dicen el mismo tipo de cosa, queda la más reciente.
- Las ediciones de darktable y las copias exportadas también vienen. Cuando son
  distintas, las de la fototeca de casa se quedan como están.
- Nada cambia en el portátil durante la copia. Solo las fotos que están en la
  fototeca de casa con todo lo que las acompaña pueden ir a la papelera del
  portátil, de donde se pueden recuperar.

### Vaciar el portátil para el próximo viaje

Cuando las fotos están en la fototeca de casa y en la papelera del portátil, el
portátil se puede vaciar de una vez. La fototeca de casa debe estar conectada y
ser la fototeca de importación: allí se comprueban primero las fotos.

- En la tarjeta de la fototeca del portátil, abre **Más** y luego **Vaciar esta
  fototeca para el próximo viaje…**. Una ventana dice cuántas fotos se
  eliminarían y cuánto espacio se libera, y pregunta antes.
- Solo se eliminan las fotos de la papelera, y solo después de leer cada
  archivo de su copia en la fototeca de casa y comprobar que es idéntico. Una
  foto cuya copia falta o está dañada se queda, igual que una que se cambió
  después en el portátil. El **Registro** dice cuáles son.
- Las fotos que tiraste durante el viaje nunca fueron a la fototeca de casa.
  Una casilla, sin marcar al principio, las elimina también.
- Un álbum que se queda sin fotos va a la papelera de la fototeca.
- El portátil recuerda las fotos eliminadas así. Si siguen en la tarjeta en
  el próximo viaje, la página Importar las muestra como ya importadas.

La tarjeta de la fototeca del portátil dice cuántas de sus fotos no están en la
fototeca de importación.

## Cuentas

Una cuenta es un lugar en línea al que *rangée* puede llegar. Las cuentas se
añaden en la configuración, en **Cuentas**. Al principio la lista está
vacía: *rangée* no necesita ninguna para importar, clasificar y anotar tus
fotos.

Qué álbumes se copian se elige en cada álbum. Lo que acompaña a las fotos que
compartes se configura en **Compartir**.

- **Tu S3**: tu propio almacenamiento, que alquilas en OVH o en otra empresa, o
  gestionas tú. Para la copia de seguridad y para los álbumes compartidos como
  página web.
- **SFTP**: archivos en un servidor, cifrados por el camino, por SSH.
  También para las dos cosas.
- **FTPS**: archivos en un servidor, por FTP con cifrado. También para las
  dos cosas.
- **FTP**: archivos en un servidor, sin cifrado. También para las dos cosas.
- **Immich**: tu propio servidor de fotos. Para compartir.
- **Pixelfed**: una red social de fotos. Para compartir.
- **Wikimedia Commons**: fotos libres, para Wikipedia. Para compartir, aún
  sin terminar.
- **OVH API**: la clave que lee lo que cuestan de verdad tus
  almacenamientos en OVH. Ni para la copia de seguridad ni para compartir.
  Consulta [Lo que cuesta de verdad](#lo-que-cuesta-de-verdad).

Puedes tener varias cuentas de cada tipo, y una misma cuenta puede servir
para la copia de seguridad y para los álbumes compartidos.

### Añadir una cuenta

Pulsa **Añadir una cuenta**, elige el tipo y rellena lo que necesita. *rangée*
prueba la cuenta antes de añadirla, y dice por qué cuando no funciona.
Puedes corregir lo que has escrito, o pulsar **Conservar de todos modos**
para corregirlo más tarde. A las cuentas de todos los tipos se les puede dar
el nombre que quieras.
**Probar** prueba la cuenta en cualquier momento, tal como está escrita, y no
guarda nada. Para un servidor con dirección web, también envía una página
diminuta, la mira como lo haría cualquiera y la quita.

- **Tu S3**: el endpoint, es decir, la dirección que la empresa da para el
  almacenamiento; el nombre del contenedor, que otros llaman bucket; y las dos
  claves. Para OVH, la ventana dice qué hacer allí, paso a paso.
- **SFTP**: el servidor, el usuario, y una contraseña o una clave SSH. Para
  una clave, elige el archivo de la privada, cuyo nombre no termina en
  `.pub`. *rangée* recuerda dónde está el archivo y nunca lo copia. El
  servidor muestra primero su propia clave, y no se envía ninguna contraseña
  antes de que la aceptes.
- **FTPS** y **FTP**: el servidor, el usuario y la contraseña. La empresa
  que aloja tu sitio web te da estos tres datos, a menudo en «Acceso FTP».
  **Con FTP, otros, por el camino, pueden leer tu contraseña y tus
  archivos.** Es mejor usar SFTP o FTPS cuando el servidor ofrece uno de los
  dos.
- **El puerto**, para SFTP, FTPS y FTP: déjalo vacío para usar el habitual, 22
  para SFTP, 21 para FTPS y FTP. Escribe otro si la empresa lo da. Un servidor
  que solo acepta FTPS en el puerto 990 no funciona con *rangée*.
- **La dirección web y las dos carpetas**, para SFTP, FTPS y FTP: un servidor
  tiene a menudo una dirección para enviar los archivos y otra para verlos en
  un navegador. Escribe las dos, cada una con su carpeta. Las dos carpetas son
  el mismo lugar: a menudo, la carpeta `www/photos` de `ftp.example.org` se ve
  en `https://www.example.org/photos`. Solo los álbumes compartidos como
  página web las necesitan: una copia de seguridad no.
- **Immich**: mira [Prepararlo](#prepararlo).
- **Pixelfed**: mira [Conectar tu cuenta](#conectar-tu-cuenta).

Las contraseñas y las claves se guardan en el depósito de claves del ordenador,
nunca en la fototeca.

### Cambiar o quitar una cuenta

La lista dice de cada cuenta qué la usa, con un enlace para ir allí.
**Editar** cambia su dirección, sus claves o su contraseña. **Quitar** te
dice primero qué usa la cuenta, y pregunta. Lo que contiene en línea se
queda allí.

### Llevar tus cuentas a otro equipo

Añadirlas a mano en un portátil nuevo es largo. En **Configuración**,
**Cuentas**:

- **Exportar las cuentas…** crea un solo archivo con todas: sus claves, sus
  contraseñas y tus copias de seguridad con sus frases de contraseña. Eliges
  una contraseña maestra, que cifra el archivo.
- **Importar cuentas…**, en el otro equipo, pide ese archivo y su contraseña.
  Añade las cuentas que aún no están allí.
- **Cuando una cuenta está en los dos lados pero es distinta**, *rangée* dice
  qué cambia y pregunta cuál conservar: la de tu equipo o la del archivo.

Si olvidas la contraseña maestra, nadie puede abrir el archivo. Quien tenga
ambos puede usar tus cuentas: guárdalos por separado, y borra el archivo una
vez importado. Los archivos de tus claves SSH no están dentro: cópialos tú.
Wikimedia Commons puede pedirte que te conectes de nuevo.

## Hacer la copia de seguridad en línea

*rangée* puede enviar una copia de los álbumes que elijas, y de lo que dices de
sus fotos, a tu propio almacenamiento S3, o a tu servidor por SFTP, FTPS o FTP.
Todo se cifra en tu ordenador antes de salir. La empresa que lo guarda no ve ni
tus fotos ni sus nombres; ve cuántos archivos hay, su tamaño y cuándo llegan.

Copiar y restaurar se han probado en OVH, en el almacenamiento S3 del autor, con
un solo álbum de 20 fotos, pero todavía no con una fototeca grande. La copia de
seguridad por SFTP, FTPS y FTP aún no se ha probado con una empresa de
alojamiento real. Hasta entonces, no la tengas como única copia.

### Configurar la copia de seguridad

En la configuración, en Cuentas, [añade la cuenta](#añadir-una-cuenta) si no
está. Luego pulsa **Editar** junto a ella, y **Hacer copias en esta
cuenta…**. Una ventana pregunta:

1. Para un servidor, la carpeta donde va la copia de seguridad. Lo mejor es
   una que ningún sitio web muestre. *rangée* la crea si no existe.
2. La frase de contraseña, de 12 caracteres o más, escrita dos veces. O pulsa
   **Generar**: *rangée* saca al azar seis palabras inglesas y las muestra. Si
   la cuenta ya contiene una copia de seguridad de estas fotos, escribe la
   frase de contraseña de esa.

Pulsa **Añadir esta copia de seguridad**. Se abre de nuevo la ventana de la
cuenta, con su copia de seguridad: elige desde ella [qué
álbumes](#elegir-los-álbumes) van allí. Todavía no se envía ninguna foto:
para eso, pulsa **Hacer copia**.

Un contenedor, o una carpeta de un servidor, tiene la copia de seguridad de
todas tus fototecas, con una sola frase de contraseña. Lo que dos fototecas
contienen a la vez se envía una sola vez.

Escribe la frase de contraseña en papel y guárdala lejos del ordenador.
Nadie puede abrir la copia de seguridad sin ella, ni siquiera tú, y nada
puede sustituirla.

**Copiar** y **Guardar como texto…** llevan la frase de contraseña a otro
sitio: a un gestor de contraseñas, a la impresora, a una memoria USB. Están
junto a ella en esta ventana y en la de la cuenta, mientras el depósito de
claves la guarde. Cualquiera puede leer el archivo de texto: no lo dejes en
el equipo.

La frase de contraseña se guarda en el depósito de claves del ordenador, nunca
en la fototeca. **Olvidar** la quita de ahí. La copia de seguridad sigue en
línea, pero *rangée* no puede usarla hasta que escribas de nuevo la frase de
contraseña.

Un servidor no comprueba lo que recibe. Por eso *rangée* vuelve a leer cada
archivo después de enviarlo por SFTP, FTPS o FTP: es más lento que tu
almacenamiento S3.

### Varias copias de seguridad

Cada copia de seguridad en línea tiene su ficha en la página de inicio, junto
a las de tus copias: dice de qué tipo de almacenamiento se trata, cuántos
álbumes contiene y cómo está.

**Hacer ahora todas las copias**, en **Más** de la ficha de la primera
fototeca, las hace todas: primero las copias en discos y carpetas de red que
están conectadas, luego las copias de seguridad en línea, una tras otra. Un
almacenamiento barato puede contenerlo todo, y uno más rápido solo algunos
álbumes: cada uno tiene su propia frase de contraseña y sus propios álbumes.

**Configuración**, en **Más** de la ficha, abre la ventana de la cuenta, donde
se puede cambiar todo: la frase de contraseña, si todos los álbumes van allí de
forma predeterminada y, en tu S3, el tipo de almacenamiento y su precio.
**Quitar**, al final de esa ventana, detiene esta copia de seguridad y olvida su
frase de contraseña. Lo que contiene sigue en línea, y su cuenta sigue en
Cuentas. En la regla 3-2-1 cuentan las fotos enviadas a cada copia de seguridad
en línea.

### Elegir los álbumes

**Un álbum se copia entero o no se copia.** Van todas sus fotos y sus
vídeos, con lo que dices de ellos. No es posible copiar solo una parte de
las fotos de un álbum: para dejar algunas fuera, muévelas a otro álbum.

Cada álbum tiene un estado para cada almacenamiento. Uno que llena otro
contenedor no se muestra con los álbumes: contiene lo que el otro le envía.

- **Predeterminado**: hace lo que diga el almacenamiento. **Copiar todos los
  álbumes de forma predeterminada**, en la ventana de su cuenta, es sí o no,
  y vale también para los álbumes que crees después. Al principio es no.
- **Copiar**: va allí, sea cual sea el valor predeterminado.
- **No copiar**: no va allí, sea cual sea el valor predeterminado.

El estado se elige en tres sitios: en la página de los álbumes, que se abre
con un clic en **Álbumes** en el panel izquierdo y dice de cada álbum cómo
está su copia; en el menú del álbum, en **Copia de seguridad en línea**; y
en el panel derecho, cuando el álbum está abierto y no hay ninguna foto
seleccionada.

Cuando se importan fotos a un álbum nuevo, la página Importar pregunta lo
mismo debajo del nombre del álbum, para cada copia y cada almacenamiento.

**Copiar este álbum ahora**, en el mismo menú, envía este álbum sin los
demás. Si no debía copiarse allí, su estado pasa a ser **Copiar**.

Un álbum que ya no copias deja de enviarse. Lo que se envió de él sigue en
línea, y se restaura con lo demás. Si una copia se detiene en mitad de un
álbum, la siguiente envía lo que falta de él.

### El tipo de almacenamiento

La página de una copia de seguridad en tu S3 ofrece tres, para las fotos
enviadas a partir de entonces. **Standard** no tiene condiciones. **Infrequent
Access** y **Active Archive** son para lo que se lee pocas veces: OVH cobra por
recuperar las fotos, y al menos 30 o 90 días. No todas las regiones los tienen.
Compara antes los precios. El tipo más lento, Cold Archive, no se ofrece: hay
que pedir sus fotos y luego esperarlas.

### Enviar las fotos

Pulsa **Hacer copia**, en la página de inicio o en la configuración. Solo se
envía lo que la copia de seguridad aún no tiene. Las Tareas muestran cuántos
archivos y qué cantidad se han enviado, y el tiempo que queda. Puedes
detenerla en cualquier momento: la siguiente sigue desde ahí. Un archivo que
no se pudo enviar aparece en el Registro, y se envía la próxima vez.

La página de inicio tiene una ficha **Copia de seguridad en línea** para
cada almacenamiento. Dice cuántas fotos quedan por enviar, cuándo se hizo la
última copia y lo que cuesta el almacenamiento al mes. *rangée* nunca hace la
copia por sí solo: pulsa el botón después de cada importación. La ficha
muestra cuatro de las fotos que contiene el almacenamiento, a partir de las
imágenes pequeñas guardadas en tu equipo.

Una copia de seguridad envía los álbumes de todas las fototecas abiertas, una
fototeca tras otra. Una fototeca que no está conectada se nombra al final: sus
álbumes siguen en línea tal como se enviaron la última vez. Con varias
fototecas abiertas, la fecha de la ficha es la de la fototeca cuya copia es más
antigua.

Si cambiaste un álbum en una copia de una fototeca e hiciste la copia de
seguridad desde allí, *rangée* te pide que sincronices primero las dos. Si no,
los títulos y corazones más antiguos de esta fototeca sustituirían en línea a
los más recientes.

Un icono muestra cómo está cada copia de seguridad: copiado, espera la
próxima copia, enviándose, interrumpida, fallida, sin copiar, o ya no se
copia pero sigue en línea. El puntero encima dice cuál.

### Explorar la copia de seguridad

Para encontrar una foto no hace falta restaurar un álbum. En el menú **Más**
de la ficha de la copia de seguridad, pulsa **Explorar…**. Una ventana
muestra los álbumes que están en línea, con sus imágenes pequeñas y sus
textos.

- **Qué copia de seguridad** vuelve a un día anterior, para encontrar una
  foto o un álbum borrados desde entonces.
- Un doble clic abre una foto a tamaño completo. Izquierda y Derecha pasan a
  la anterior y a la siguiente, Escape vuelve a la lista.
- Para recuperar fotos, márcalas y pulsa **Traer de vuelta**. Se copian a su
  álbum, en la fototeca de la que vienen si está abierta, y si no en la
  fototeca de importación. Sus archivos RAW, tus textos y tus corazones también
  vienen, y cada archivo se comprueba. Un álbum que ya no existe se vuelve a
  crear.

Una foto que sigue en la fototeca no se copia dos veces, y una que está en la
papelera de su álbum sale de ella. Cuando otra foto del álbum tiene el mismo
nombre, no se sustituye nada, y el **Registro** lo dice. Un archivo que está en
la fototeca pero dañado no se repara: restaura su álbum en una carpeta vacía.

Las imágenes pequeñas y los textos se guardan en tu equipo, para que un álbum
se abra enseguida la próxima vez, incluso sin red. **Borrar las imágenes
pequeñas** los elimina. Las fotos vistas a tamaño completo se borran al
cerrar la ventana. La copia de seguridad nunca cambia.

En OVH, con **Infrequent Access** y **Active Archive**, abrir una foto o
traerla de vuelta tiene un coste. Mirar los álbumes y las imágenes pequeñas
no lo tiene. Esta ventana solo se ha probado con un almacenamiento de prueba,
todavía no en OVH.

### Restaurar las fotos

Pulsa **Restaurar…** en la ficha de la copia de seguridad, en la página de
inicio. Una ventana pregunta:

- **Qué fototeca**, cuando el almacenamiento tiene la copia de seguridad de
  varias: una restauración trae de vuelta los álbumes de una de ellas. Para
  otra, restaura de nuevo en otra carpeta.
- **Qué copia de seguridad**: la última, o una anterior por su fecha.
- **Qué álbumes**: todos, o los que marques. Cada uno muestra su número de
  fotos y su tamaño.
- **Adónde**: a una carpeta vacía o a un disco vacío.

La ventana dice cuánto hay por restaurar y cuánto espacio queda libre. Nada
empieza si no cabe. Las fotos se descargan, se descifran y se comparan con su
suma de comprobación una a una. Nada cambia en tus fototecas ni en línea.

Las Tareas muestran el avance, y puedes detenerla. Para continuar, restaura
de nuevo los mismos álbumes en la misma carpeta: lo que ya está allí no se
descarga dos veces. Al final, *rangée* dice cuántas fotos han vuelto, y nombra
cada archivo que no ha vuelto, con el motivo.

La carpeta es entonces una fototeca de *rangée* como cualquier otra: pulsa
**Abrir esta fototeca** para ver sus álbumes. Si solo has restaurado algunos
álbumes, es una copia que contiene solo esos. Se puede sincronizar y copiar en
línea como cualquier otra.

La empresa puede cobrar por traer las fotos de vuelta, sobre todo desde los
tipos de almacenamiento pensados para lo que se lee pocas veces.

### Cómo funciona tu almacenamiento S3, y qué se factura

![Cómo funciona tu almacenamiento S3, y qué se factura](s3.svg)

S3 es una forma de guardar archivos en los ordenadores de una empresa y de
pagar lo que se usa. Amazon fue la primera; muchas otras empresas ofrecen hoy
un almacenamiento que funciona igual, entre ellas OVH. Tus archivos están en
un **contenedor**, también llamado «bucket». No hay que elegir su tamaño:
crece con lo que pones en él. Dos claves lo abren, y su endpoint dice dónde
está.

No hay un precio único. La factura suma varias cosas, y cada empresa tiene sus
propios precios:

- **Almacenamiento**: lo que guardas, durante el tiempo que lo guardas. El
  precio es el de 1 GB durante un mes: 100 GB guardados medio mes cuestan lo
  mismo que 50 GB guardados un mes entero. Con el **Versioning** activado,
  también cuentan las versiones antiguas que guarda un contenedor.
- **Subida**, también llamada «ingress» o tráfico entrante: lo que envías. La
  mayoría de las empresas no la cobran.
- **Descarga**, también llamada «egress» o tráfico saliente: todo lo que sale
  del contenedor hacia internet. Es lo que lees cuando exploras o restauras
  una copia de seguridad, y también cada foto que ven quienes abren un álbum
  que compartes como página web. Algunas empresas cobran cada GB, y puede
  costar más que guardar ese GB durante un mes. Es la sorpresa habitual de una
  factura.
- **Peticiones**: cada archivo enviado, leído o listado es una petición.
  Algunas empresas las cobran, por millares.
- **Almacenamiento frío**: los tipos pensados para lo que se lee pocas veces
  cuestan menos de guardar. Pero cada GB que se vuelve a leer tiene un precio,
  además de la descarga, y un archivo eliminado pronto se cobra como si
  hubiera estado un número de días.

En OVH, con el tipo **Standard**, solo se paga el almacenamiento: la subida,
la descarga y las peticiones son gratis. **Infrequent Access** y **Active
Archive** añaden el precio de volver a leer, y al menos 30 o 90 días. Es lo
que decía [la página de
OVH](https://www.ovhcloud.com/en-ie/public-cloud/object-storage/classes/) en
diciembre de 2026. Amazon, por ejemplo, cobra también [la descarga y las
peticiones](https://aws.amazon.com/s3/pricing/). Mira los precios de tu
empresa antes de elegir.

Un ejemplo, con precios inventados: a 0,01 € por 1 GB al mes, una copia de
seguridad de 500 GB cuesta 5 € cada mes. Si la descarga cuesta 0,05 € por 1
GB, restaurarla entera cuesta 25 €, una vez. Donde la descarga es gratis, no
cuesta nada más.

### Lo que cuesta

*rangée* estima lo que cuesta cada almacenamiento al mes: para cada álbum en la
página de los álbumes y en el panel derecho, y para cada almacenamiento en la
página de inicio. De un álbum que no va a un almacenamiento, la página dice
lo que costaría allí.

La estimación cuenta todo lo que debe estar allí cuando la copia de seguridad
esté completa. Para OVH, *rangée* usa sus precios públicos de diciembre de
2026, sin impuestos. Para otra empresa, escribe el precio de 1 GiB durante un
mes en la ventana de su cuenta; lo que escribas ahí también sustituye el
precio de OVH. No se estima nada para un servidor por SFTP, FTPS o FTP.

No se cuentan la recuperación de fotos, las versiones antiguas que guarda un
contenedor ni los días que OVH cobra como mínimo. La factura de la empresa
es la que vale.

### Lo que cuesta de verdad

La estimación es solo un cálculo. Si tus almacenamientos están en OVH,
*rangée* también puede leer lo que OVH cuenta de verdad por ellos. Todavía no
conoce ninguna otra empresa.

Las claves de un almacenamiento no pueden leer lo que cuesta: OVH pide otra
clave. Cuando añades tu almacenamiento S3 en OVH, *rangée* ofrece añadir también
esa clave. También puedes hacerlo más tarde:

1. En **Configuración**, **Cuentas**, pulsa **Añadir una cuenta** y elige
   **OVH API**.
2. Pulsa **Abrir la página de OVH** e inicia sesión allí con la cuenta que
   tiene tus contenedores.
3. Ponle un nombre a la clave y elige cuánto tiempo es válida. Deja como
   están las dos líneas que empiezan por GET: con ellas, la clave solo puede
   leer tus proyectos y su uso. No puede pedir, cambiar ni eliminar nada.
4. Si la dirección de Internet de tu casa no cambia nunca, puedes permitir
   solo esa dirección. La clave no le sirve entonces a nadie en otro lugar,
   pero *rangée* tampoco puede leer los costes de viaje.
5. Pulsa **Create keys** en OVH y copia los tres códigos en *rangée*. OVH los
   muestra una sola vez. Se guardan en el depósito de claves de tu equipo.

Una ficha de la página de inicio muestra entonces el total de este mes hasta
ahora y el del mes anterior. Púlsala para ver cada contenedor, mes a mes.
Solo se cuentan los contenedores que usa *rangée*, no los demás que puedas
tener allí.

*rangée* pregunta a OVH una vez al día. **Leer los costes**, en esa ventana,
vuelve a preguntar enseguida.

Los importes son los que cuenta OVH. Pueden diferir de tu factura, por
ejemplo por los impuestos.

### Un contenedor que OVH copia a otra región

OVH puede copiar un contenedor a otra región por sí solo, lo que llama
replicación. Se activa en OVH. En la ventana de la cuenta, pulsa
**Duplicar**, y escribe el endpoint y el nombre del otro contenedor. Se
convierte en una cuenta más. Todo lo demás se copia; las claves deben poder
leer el otro contenedor.

El duplicado es un almacenamiento como los demás, pero **OVH lo llena desde
otro contenedor** está activado: *rangée* no envía nada allí. Después de cada
copia de seguridad, *rangée* mira qué fotos han llegado allí, y vuelve a mirar
cada cinco minutos durante una hora hasta que estén todas. **Comprobar** mira
enseguida. Una foto cuenta allí, como una copia más en la regla 3-2-1, cuando
han llegado todos sus archivos. Los dos contenedores siguen dependiendo de tu
única cuenta en OVH.

Si se pierde el primer contenedor, abre la ventana de la cuenta del duplicado
y desactiva **OVH lo llena desde otro contenedor**: las copias de seguridad
continúan allí. El primero no hace falta para eso.

OVH no copia por sí solo lo que se envió antes de activar la replicación:
pídele allí que replique los objetos existentes. Cuando cambies la frase de
contraseña del primer contenedor, escribe también la nueva en el duplicado.

### Cambiar la frase de contraseña

Escribe o genera otra frase de contraseña y pulsa **Cambiar la frase de
contraseña**. Las fotos no se envían de nuevo. Un contenedor que guarda
versiones aún tiene su clave anterior, que se abre con la frase anterior: si
alguien vio esa frase, empieza de nuevo en otro contenedor.

## Importar

### Desde una tarjeta o una carpeta

Un origen es un volumen con una carpeta `DCIM`, o cualquier carpeta que elijas,
incluidas sus subcarpetas. Cada archivo se copia, se lee de nuevo desde la
fototeca y se compara mediante su suma de verificación SHA-256 antes de darse
por importado. Una importación se detiene en cuanto el disco rechaza un
archivo, o cuando tres copias seguidas resultan distintas de su origen.

![Qué hace una importación con un archivo](import.svg)

### Desde un teléfono o una cámara por USB

El dispositivo aparece en la página de inicio y entre los orígenes de la página
Importar. Un teléfono debe estar desbloqueado, con «Transferir imágenes» (PTP)
elegido como uso del USB. Sus carpetas de imágenes aparecen en una lista, cada
una con una casilla: la carpeta de la cámara de un teléfono aparece marcada de
entrada. Lo que se ha tomado de un dispositivo se recuerda en la fototeca de
importación, así que la próxima vez solo se muestra lo nuevo. Los archivos se
copian, se verifican y se eliminan con las mismas reglas que los de una tarjeta
de memoria.

Todavía no: los vídeos de un dispositivo no muestran vista previa antes de
importarse, y una importación desde un dispositivo que se detuvo no se
reanuda sola.

### Elegir qué importar

- El origen se muestra con **una línea por evento**, con algunas de
  sus fotos. Un evento es lo que se tomó en un mismo lugar sin una pausa de
  más de un día: una noche que pasa de la medianoche queda en una sola
  línea. Las fotos que no dicen dónde se tomaron se cortan tras seis horas
  sin ninguna. La lista se puede ordenar por fecha y luego lugar, o por
  lugar y luego fecha.
- Las casillas **JPEG/HEIF**, **Raw** y **Vídeos** eligen qué archivos se
  importan; *rangée* las recuerda. Una foto que solo tiene un JPEG se queda
  fuera cuando JPEG/HEIF no está marcado, y la página dice cuántas son. Lo
  que se queda fuera sigue en la tarjeta y nunca se elimina. Puedes
  importarlo más tarde: un archivo raw se une entonces a su foto.
- Marca las líneas que quieres importar haciendo clic en ellas o
  arrastrando sobre ellas.
- Escribe un **nombre de álbum** y luego haz clic en las líneas que van en
  él. Las líneas con el mismo nombre comparten el álbum; las líneas sin
  álbum se guardan por día.
- Bajo el nombre del álbum, tres campos opcionales admiten un **título, un pie
  de foto y palabras clave**. Se escriben en cada foto importada a ese álbum.
  Las fotos que ya están en la fototeca se dejan como están.
- Las líneas **ya importadas** lo indican, y dicen cuándo. Un archivo cuyo
  contenido ya está en la fototeca no se copia de nuevo, así que importar dos
  veces la misma tarjeta no causa ningún daño. Una foto que está en la papelera
  de un álbum cuenta como importada hasta que se vacía esa papelera.
- Cuando otra de tus fototecas tiene las fotos, la línea lo dice y aparece sin
  marcar, aunque esa fototeca no esté conectada. Márcala para tenerlas también
  en esta fototeca.

### Después de la importación

Cuatro casillas en la parte superior de la página Importar indican qué se
calcula a partir de las fotos una vez importadas: **Calidad y fotos
parecidas**, **Describir las fotos**, **Buscar personas**, **Leer el
texto**. Describir necesita la primera. Su estado inicial se fija en la
configuración. No se calcula nada si no hay una casilla marcada; los álbumes
más antiguos se procesan desde su menú. Consulta [Lo que *rangée* calcula a
partir de las fotos](#lo-que-rangée-calcula-a-partir-de-las-fotos).

### Copiar o mover

En la parte superior de la página Importar, elige **Copiar** o **Mover**:

- **Copiar**: las fotos también se quedan donde están. Es la opción inicial;
  para una tarjeta, un teléfono o una cámara, se cambia en la configuración.
- **Mover** desde el mismo disco: las fotos cambian de carpeta y no se vuelve a
  escribir nada. Es más rápido y no ocupa más espacio. Cada archivo se lee una
  vez, para su suma de verificación.
- **Mover** desde otro lugar: cada foto se copia. Una vez copiadas y
  verificadas todas, se borran de donde estaban. No se borra nada después de una
  importación detenida o cancelada, ni un archivo que haya cambiado desde
  entonces, ni uno que tomó otro nombre porque el suyo estaba ocupado.

**Mover** no se ofrece para un origen protegido contra escritura. Las carpetas
que quedan vacías siguen donde están. Si se va la luz mientras se mueven fotos,
*rangée* las encuentra la próxima vez que abre la fototeca y devuelve a su
sitio las que aún no están en un álbum.

Los archivos XMP, como los de darktable, van con su foto. Cuando la foto ya
está en la fototeca, su archivo XMP se queda donde estaba.

### Las fotos que ya tienes en carpetas

*rangée* no trabaja en una carpeta que ya contiene fotos: una fototeca nueva
empieza vacía. Para poner orden en carpetas antiguas:

1. Pulsa **Empezar una fototeca nueva…** y elige una carpeta vacía, en el mismo
   disco si quieres.
2. En la página Importar, pulsa **Elegir una carpeta…** y elige la antigua.
3. Elige **Mover** y da nombre a los álbumes como en cualquier importación.

## Las tareas, y salir mientras están en curso

El panel Tareas, en la parte inferior de la ventana, muestra cada trabajo
con su progreso, el tiempo transcurrido, el tiempo restante y cuándo debería
terminar. Una tarea se puede detener; lo que ha hecho queda hecho. El
Registro, a su lado, recoge lo ocurrido archivo por archivo. Mientras una
tarea está en curso, un círculo alrededor del icono del botón **Tareas**
muestra su avance.

Los álbumes que esperan a ser procesados forman una cola en el mismo panel, con
una línea por álbum. Unas flechas adelantan o retrasan un álbum, un botón lo
pone en pausa, y otro detiene lo que queda por hacer en él. La cola se guarda
en la fototeca.

![La cola de álbumes por procesar](queue.svg)

Al salir mientras hay un trabajo en curso, *rangée* pregunta primero:

- **No salir.**
- **Salir y detener las tareas**: nada continúa la próxima vez, y la cola
  de álbumes se vacía.
- **Salir y reanudar en el próximo inicio**: una importación, una verificación
  y los álbumes que esperan se reanudan donde se detuvieron, la próxima vez que
  se abra su fototeca.

## Mensajes

La campana, arriba a la derecha de la ventana, justo a la izquierda del
menú, guarda lo que conviene saber. Un punto en ella dice que hay un mensaje
sin leer. Un clic en ella, o Ctrl+M, abre la lista, agrupada por tipo:

- **Problemas**: una tarea ha fallado, o hay archivos que mirar. Se avisa
  aunque la tarea fuera corta.
- **De *rangée***: una versión nueva, o un mensaje importante, escritos en el
  sitio web de *rangée*. Se leen una vez al día. No se envía nada sobre ti ni
  sobre tus fotos; el sitio ve tu dirección de internet, como con cualquier
  página. Un interruptor en **Configuración**, **General**, lo desactiva.
- **Copias y copias de seguridad atrasadas**: hay fotos que esperan desde
  hace más de un mes para ir a una de tus copias o a una de tus
  copias de seguridad en línea.
- **Discos casi llenos**: queda menos del 5 % libre en el disco de la fototeca
  de importación o en una copia conectada.
- **Álbumes aún compartidos**: un álbum se compartió como página web, o se
  actualizó, hace más de 6 meses, y quien tiene el enlace todavía lo ve. Un
  clic abre la lista donde puedes dejar de compartirlo.
- **Tareas terminadas**: las fotos que compartes han llegado, u otra tarea
  que has iniciado ha durado más de un minuto, y ha terminado.
- **Desafío fotográfico**: los temas que Wikimedia Commons, la fototeca de
  Wikipedia, propone cada mes. Cualquiera puede participar, con fotos que
  aún no estén allí. Un mensaje al mes; un clic abre la página del desafío
  en tu navegador. Un interruptor en **Configuración**, **General**, lo
  desactiva.
- **Recuerdos**: tus recuerdos del día. Un mensaje al día, que sustituye al
  del día anterior.

Un clic en un problema abre el Registro; un clic en otro mensaje abre la página
de la que habla. Un mensaje cuenta como nuevo hasta que lo abres o lo marcas
como leído; entonces se muestra en gris, y su primer botón lo marca de nuevo
como no leído. Los dos botones junto a un mensaje lo marcan como leído y lo
eliminan; **Marcar todos como leídos** y **Eliminar todos** lo hacen con toda
la lista. Una notificación del escritorio tiene los mismos dos botones. Los
mensajes se quedan hasta que los eliminas, aunque *rangée* se haya cerrado
entretanto. Se guardan en tu equipo, no en tus fototecas. Una tarea que
detienes tú no da ningún mensaje.

### Los recordatorios

El mes empieza en la última copia de seguridad o sincronización, o el último
día en que no esperaba nada: una foto importada hoy nunca está atrasada hoy.
También se recuerda una copia que no está conectada. Un almacenamiento que
llena otro contenedor no da ningún recordatorio: no tienes nada que hacer
allí.

Un recordatorio desaparece solo cuando se ha hecho la copia de seguridad o la
sincronización, o cuando el disco vuelve a tener espacio. Si lo quitas antes,
vuelve pasado un mes. El recordatorio de un álbum compartido como página web
desaparece cuando actualizas el álbum o dejas de compartirlo. Si lo quitas
antes, vuelve pasados 6 meses.

### En el escritorio

Mientras usas otro programa, los problemas y las tareas terminadas aparecen
también en una notificación del escritorio. Un clic en ella trae *rangée* de
vuelta y abre aquello de lo que habla. *rangée* debe estar abierto: una vez
cerrado, no avisa de nada.

En la configuración, en **General**, eliges qué mensajes quieres, si el
escritorio los muestra también, y cuándo está atrasada una copia o una copia
de seguridad: después de 1, 3 o 6 meses.

## Recuerdos

Cada día, *rangée* hace volver algunas de tus fotos antiguas, hasta cuatro
recuerdos. Son tarjetas en la página de inicio, y líneas en **Recuerdos** en
el panel izquierdo. Un clic reproduce las fotos de un recuerdo, quince como
máximo, en un mosaico deslizante (ver [Pase de
diapositivas](#pase-de-diapositivas)). Escape muestra después su página,
como las demás: puedes puntuar las fotos, compartirlas o verlas a pantalla
completa. La configuración, en **Recuerdos**, permite elegir otro pase de
diapositivas, o solo la página.

Ninguna IA las elige. *rangée* se guía por lo que ya sabe: las fechas, los
lugares, las personas, los álbumes, tus corazones y después su propia
puntuación. Con un poco de azar, cada día es distinto, pero la elección es
la misma durante todo el día.

Solo vuelven las mejores fotos: las que tienen cuatro o cinco corazones, o
aquellas a las que *rangée* dio cuatro o cinco destellos cuando no diste
ningún corazón. Con tres corazones, una foto necesita también cuatro
destellos, si se ha analizado. Cuando un álbum no se ha analizado, *rangée* no
puede saber cuáles son sus mejores fotos y elige al azar: analízalo para
tener mejores recuerdos.

### Lo que vuelve

- **En esta fecha**: fotos hechas alrededor de la misma fecha, hace un año o
  más. Bastan tres fotos; todos los demás recuerdos necesitan un álbum, un
  lugar o una época con ocho.
- **Las personas a lo largo de los años**: alguien a quien diste nombre, en
  al menos dos años distintos.
- **Personas que suelen estar juntas**: dos personas o más a las que diste
  nombre, en las mismas fotos en al menos tres días distintos. Primero van
  las que llevan más años juntas.
- **Viajes y álbumes**: un álbum, o unos días en una misma ciudad, de hace
  al menos seis meses.
- **Años y estaciones**: un año o una estación que ha terminado. El año que
  acaba cuenta desde el 26 de diciembre.

Un recuerdo ya mostrado descansa tres meses, mientras haya otros. Cuando no
hay nada que mostrar, no hay tarjetas. Los vídeos, las fotos que no dicen
cuándo se hicieron y las fotos marcadas para la papelera no vuelven nunca.
Un recuerdo nunca contiene dos fotos que muestran casi lo mismo, ni dos
hechas en menos de un minuto: es mejor que sea corto. Si quedan menos de
tres fotos, no hay recuerdo.

### Ocultar un recuerdo o a una persona

Algunas fotos es mejor dejarlas en paz. El botón de tres puntos de una
tarjeta ofrece **No volver a mostrar este recuerdo** y, si se trata de
alguien, no volver a mostrar a esa persona. Las fotos de una persona oculta
no vuelven en ningún recuerdo, pero siguen en sus álbumes. La configuración,
en **Recuerdos**, muestra lo que has ocultado; **Volver a mostrar** lo
recupera. Allí eliges también qué tipos quieres, o desactivas todos los
recuerdos.

Lo que se ha mostrado y lo que has ocultado se guardan en tu equipo, no en tus
fototecas.

### La línea pequeña bajo el título

Indica las fechas o el número de fotos. Si lo prefieres, puede escribirla un
modelo, para recordar lo que muestran las fotos: activa **Que el LLM escriba
la línea pequeña** en la configuración, en **Recuerdos**. Al principio está
desactivado, y necesita Ollama. El modelo de las publicaciones escribe la
línea a partir de los pies de foto, nunca a partir de las fotos. Un recuerdo
con menos de tres pies de foto distintos conserva su línea sencilla. Pasa el
ratón por una tarjeta para ver qué modelo escribió su línea. Como todo lo
que escribe un modelo, puede ser incorrecta.

## Explorar

### El panel izquierdo

Muestra la fototeca por álbumes, fechas, recuerdos, lugares, personas, palabras
clave y cámaras. Un clic en **Álbumes** abre la página de los álbumes, uno en
**Fechas** la Cronología, uno en **Recuerdos** las tarjetas del día, uno en
**Lugares** el mapa, y uno en **Palabras clave** la nube de palabras clave.

**Álbumes** muestra los álbumes por año, el más reciente primero. Este está
abierto al principio, los demás están plegados: la flecha los abre. Un clic
en un año muestra todas sus fotos. Un álbum de varios años está encima de
los años. Las fotos sin álbum están al final de su año, por día. Un álbum
que tiene varias carpetas es un árbol: el álbum, y luego sus años, meses y
días.

El pequeño botón a la derecha de **Álbumes** los ordena: por fecha, por
nombre, por número de fotos o por la media de los corazones que has dado, en
un sentido o en el otro. Con cualquier orden que no sea la fecha, los años
desaparecen: los álbumes forman una sola lista, y las fotos sin álbum están
juntas al final, en **Ningún álbum**. Las mayúsculas y los acentos de un
nombre no cuentan. Un álbum en el que ninguna foto tiene corazones va al
final; deja el puntero sobre un álbum para leer su media. La puntuación
automática no se ofrece: compara entre sí las fotos de un mismo álbum, así
que todos los álbumes tienen más o menos la misma media.

**Fechas** muestra los años, sus meses y luego los días de cada mes. El
botón a su derecha pone primero las más antiguas o las más recientes.

### El campo de ubicación

En la parte superior de la ventana. Escribe parte de un nombre de álbum, una
fecha como `2026-08`, una búsqueda, o una orden como `import`, y luego pulsa
Intro. Atrás y adelante funcionan como en un navegador web, y cualquier
página se puede añadir a los marcadores. **Inicio** e **Historial** están a
su izquierda, después de Atrás y Adelante. A su derecha están
**Marcadores**, **Importar**, **Configuración**, la campana y el menú. Lo
que está previsto y aún no está hecho se muestra en gris, en su futuro
lugar.

**Documentación**, en el menú y en la página de inicio, abre este texto en
una ventana aparte, que queda encima de la de *rangée*. El índice está a la
izquierda. La lista de arriba cambia el idioma: **Automático** es el de
*rangée*.

El campo de arriba a la izquierda, o Ctrl+F, busca en el texto. Encuentra
los textos que contienen todas las palabras escritas; basta el principio de
una palabra, y los acentos y las mayúsculas no cuentan. Intro va al
siguiente, Mayús+Intro al anterior. El índice solo conserva las partes donde
se ha encontrado algo.

### La Cronología

Todas las fotos de la fototeca en una sola página, las más antiguas primero, o
las más recientes: el botón a la derecha de **Fechas** lo elige. La primera
foto de cada día lleva su fecha. Las miniaturas se leen a medida que la página
llega a ellas, así que una fototeca con decenas de miles de fotos se abre tan
rápido como una pequeña.

### La regla

En la Cronología, y en la página de un año, un mes o un día, una regla entre
las fotos y la barra de desplazamiento muestra el tiempo desde la primera
foto de la página hasta la última.

- La fecha y la hora de la primera foto y de la última están siempre
  escritas, en sus dos extremos. La más antigua está arriba cuando las fotos
  más antiguas van primero.
- Una marca dice la fecha de las fotos que estás mirando, y avanza cuando te
  desplazas. A su alrededor el tiempo está estirado, para poder leer los
  días y las horas. En el resto es uniforme: un año ocupa tanto como otro,
  con fotos o sin ellas.
- Las barras grises dicen cuándo hiciste fotos: una barra por día, más larga
  cuando hay más fotos. Sin barra: ninguna foto ese día. En una página de
  pocos días, hay una barra por hora.
- Haz clic en una fecha, o arrastra a lo largo de la regla, para ir allí.

### La página de los álbumes

Una tabla de todos los álbumes: sus fechas, sus fotos, su tamaño, cuántas
fotos están analizadas y cuántas están marcadas para la papelera. Para cada
copia, una columna dice si el álbum está allí; para cada almacenamiento, una
columna dice cómo está su copia de seguridad y lo que cuesta. Ambas permiten
elegir si el álbum va allí. Un clic en un álbum lo abre; un clic en el título
de una de las primeras columnas ordena la tabla. La columna **Regla 3-2-1**
dice si cada álbum la sigue.

### La lista de fotos

- Las fotos se muestran como una cuadrícula de imágenes; un control
  deslizante, abajo a la derecha, fija su tamaño. Del todo a la derecha,
  cada fila tiene una sola foto.
- Izquierda y Derecha hacen las fotos más pequeñas o más grandes. Arriba y
  Abajo suben o bajan una fila. Re Pág y Av Pág van a la foto anterior o
  siguiente, una por una.
- Encima, la primera línea cambia lo que se ve: fotos, vídeos o ambos, fotos
  parecidas juntas o separadas, con o sin la calidad. Cada opción es una
  casilla para marcar; fotos y vídeos no se pueden ocultar a la vez. La
  segunda actúa sobre las fotos seleccionadas: puntuación, etiqueta,
  **Comparar**, **Analizar**, **Compartir**, **Copiar**, **Mover**, **Abrir
  con** y la papelera. Un clic derecho en una foto ofrece lo mismo.
- Al apuntar a una foto se indican su tamaño, su fecha, su álbum y cuándo
  se verificó por última vez.
- La marca de la esquina inferior derecha de una foto la selecciona además
  de las ya seleccionadas. Cuando hay varias seleccionadas, un clic en otra
  la añade y un clic en una seleccionada la quita. Mayús y un clic
  seleccionan todas las fotos, desde la última seleccionada hasta esta. Esc
  las deselecciona todas.
- Un doble clic abre la foto: en *rangée*, o en el programa elegido en la
  configuración.

### Filtrar una página

**Filtrar**, en la primera línea encima de las fotos, muestra solo algunas
fotos de la página: por tu puntuación (tantos corazones o más, o ninguna),
por la puntuación automática (tantos destellos), por etiqueta de color,
cámara, objetivo, palabra clave y persona. Se propone lo que tienen las
fotos de la página.

- Una foto debe cumplir cada tipo de cosa que pides. De varias etiquetas,
  cámaras, objetivos, palabras clave o personas, basta uno.
- Las palabras clave forman un árbol, como en el panel izquierdo. Una flecha
  abre una rama o un grupo; su casilla marca todas las palabras clave que
  hay debajo, y muestra un guion cuando solo algunas están marcadas.
- Cuando hay más de diez personas, están en grupos de diez como máximo, por
  orden alfabético. Un grupo lleva las primeras letras de su primera persona
  y de la última, como **BEN…CHL**. Se abre y se marca como un grupo de
  palabras clave.
- El título dice cuántas fotos se muestran, como «12 de 340 fotos».
  **Quitar el filtro** las muestra todas de nuevo; ir a otra página también.
- Una foto que puntúas o etiquetas con el filtro puesto sigue ahí hasta que
  cambies el filtro o la página.
- Lo que actúa sobre toda la página, como **Analizar** sin selección o la
  papelera, actúa solo sobre las fotos mostradas.

### Una foto

El visor muestra la foto tan grande como la ventana. Las flechas van a la
foto anterior y a la siguiente; Ctrl y la rueda, o dos dedos en un panel
táctil, la amplían. Un vídeo se abre igual, con un botón de reproducción y
una barra de tiempo: Espacio lo reproduce o lo pone en pausa.

El botón de pantalla, o F11, muestra la foto sola en toda la pantalla; desde
la lista, F11 abre así la foto seleccionada, igual que el icono de pantalla
arriba a la derecha de la foto que está bajo el puntero. Las flechas y las
teclas de estrellas funcionan ahí; en cuanto pulsas una tecla de estrellas,
los corazones y los destellos se muestran hasta que sales de la pantalla
completa. F11 o Escape vuelve a la ventana.

### Pase de diapositivas

**Pase de diapositivas**, en la barra inferior junto al control del tamaño
de las imágenes, reproduce las fotos de la página en toda la pantalla. Si
hay varias seleccionadas, solo se ven esas; si hay una, empieza por ella.
Los vídeos se dejan fuera. Tras la última foto vuelve a empezar, y la
pantalla no se apaga.

La pequeña flecha junto al botón ofrece tres modos; *rangée* recuerda el
último que has usado:

- **Fotos**: cada foto se muestra entera y no se mueve.
- **Fotos en movimiento**: cada foto llena la pantalla y se acerca, se aleja
  o se desliza, hacia las caras si *rangée* ha encontrado alguna. Sus bordes
  pueden salir de la pantalla.
- **Mosaico deslizante**: fotos de distintos tamaños llenan una cuadrícula
  de tres por tres casillas. Otras se deslizan a su sitio, casi siempre una
  por una, aquí y allá. Con menos de diez fotos la cuadrícula es más
  pequeña, para que ninguna se vea dos veces. Los bordes de una foto pueden
  quedar recortados; las caras siguen a la vista cuando *rangée* las ha
  encontrado.

El título de la página o del recuerdo aparece sobre la primera foto, en los
tres modos. Debajo se lee cuándo se hicieron las fotos, o cuántas hay cuando
el título es una fecha.

El nombre del lugar donde se hizo una foto aparece abajo a la derecha, cuando la
foto contiene su posición. El mosaico no lo muestra: tiene varias fotos a la
vez.

Espacio pone en pausa. Las flechas izquierda y derecha van a la foto
anterior y a la siguiente, o hacen llegar o salir una foto del mosaico. 1, 2
y 3 cambian de modo, y Escape vuelve a la página. Al mover el ratón aparece
una barra con las mismas opciones.

Cuánto permanece cada foto, de 1 a 12 segundos, se elige en la
configuración, en **General**. Al principio son 3 segundos. El mosaico
cambia más o menos rápido según esa elección.

#### Música

Los pases de diapositivas ponen música, en orden aleatorio, una vez que la has
descargado: en **General**, en la configuración, **Descargar música** muestra
las piezas, cada una con su autor y su licencia, y espera a que las aceptes.
Por ahora hay dos piezas de piano, de dominio público: más música llegará más
adelante.

El autor de cada pieza aparece un momento cuando empieza. Vuelve a aparecer
cuando mueves el ratón. Haz clic en el título, el autor o la licencia para abrir
su página: el pase de diapositivas se pone entonces en pausa. El altavoz de la
barra, o M, quita y pone la música; al poner el pase en pausa, también se pausa.
La lista completa, con sus enlaces, está en **Acerca de rangée**, en **Legal**.
Para volver a tener pases mudos, pulsa **Eliminar la música** en la ventana
donde la descargaste.

### Mosaico

**Mosaico**, junto a **Pase de diapositivas**, reúne varias fotos en una
sola imagen, para imprimirla, enviarla o guardarla. Si hay dos o más fotos
seleccionadas, toma esas; si no, las 30 mejores de la página, según tus
corazones y después según la puntuación automática, y solo una de las que se
parecen. Puedes pedir menos, o más, hasta 200; si hay más seleccionadas,
toma las 200 mejores. También funciona con un recuerdo. Los vídeos y las
fotos marcadas para la papelera se dejan fuera.

Todas las casillas de la cuadrícula son iguales. Una foto ocupa una, o dos
una al lado de la otra o una encima de la otra. Se recorta para llenarlas,
pero nunca a través de los ojos o la boca de alguien: una foto que no se
puede recortar tanto conserva una franja vacía en dos lados. Con
**Desactivar toda la IA**, *rangée* no sabe dónde están las caras, y cada
foto se muestra entera.

El título va en una franja debajo de las fotos, en una casilla entre ellas o
en ningún sitio. Puedes cambiarlo, igual que el pie de foto que lo sigue.
Este indica las fechas; con **Activar los LLM para todo**, un modelo propone
otro si bastantes fotos tienen su propio pie. No ve ninguna foto, y lo que
escribas se queda.

**Fondo** es negro o blanco, entre las fotos y alrededor de ellas. El blanco
va bien para una imagen que se imprime, y gasta menos tinta.

**Otra disposición** coloca las mismas fotos de otra manera. Después:

- **Guardar en un álbum…**: el mosaico se convierte en una foto del álbum
  que elijas; así se ve, se comparte, se copia y se respalda con él. Lleva
  la fecha de su foto más reciente. *rangée* nunca pone uno de sus mosaicos
  en otro, ni en un recuerdo.
- **Copiar**: para pegarlo en un mensaje o un documento.
- **Exportar…**: un archivo JPEG en la carpeta que elijas.

Tus fotos no se modifican.

### El panel derecho

Ctrl+I muestra lo que se sabe de las fotos seleccionadas: nombre, formatos,
tamaño, fechas, álbum, posición con un pequeño mapa y el nombre del lugar,
lo que escribió la cámara (cámara, objetivo, exposición), lo que *rangée* ha
calculado, y los campos que puedes rellenar.

Cuando no hay ninguna foto seleccionada, el panel habla de toda la página:
cuántas fotos, cuándo se hicieron, su tamaño, cuántas habéis puntuado tú y
*rangée*, sus álbumes, sus cámaras y las personas nombradas en ellas. Con un
filtro, habla de las fotos mostradas. Un mapa muestra dónde se hicieron. Al
final, unas imágenes muy pequeñas muestran las mejores fotos primero: por tu
puntuación, luego por la de *rangée*. Las que se parecen a otra mejor van al
final. Un clic en una va a esa foto.

De un álbum, el panel dice también, para cada copia, si el álbum está allí y,
para cada almacenamiento, cómo está su copia de seguridad y lo que cuesta. En
ambos casos permite elegir si el álbum va allí.

El panel tiene nueve secciones: Anotaciones, Calidad, Personas, Texto en la
foto, Compartido y descrito, Archivo, Cámara, Otros campos EXIF y Lugar. Un
clic en un título pliega o abre su sección, y cada una queda como la dejaste.
Una sección que no tiene nada que decir no se muestra. Sin ninguna foto
seleccionada, las secciones son Detalles, Lugares, Compartir, Copias y copias
de seguridad, Wikimedia Commons y Mejores fotos.

### Objetivos anamórficos

Un objetivo así comprime la imagen a lo largo. En **Análisis**, la
configuración tiene una tabla de estos objetivos con su relación; *rangée*
muestra entonces sus fotos como deben ser, incluidas las imágenes pequeñas.
Con 1,6, 7728×5152 pasa a 7728×3220. **Añadir un objetivo…** ofrece los
demás objetivos de las fotos que has importado, y la papelera quita un
objetivo de la tabla. Un objetivo cuyo nombre dice «anamorphic» y un número
se añade solo.

Los archivos no se modifican nunca. Las relaciones se guardan en la fototeca,
en `.rangee/LENSES`. Immich recibe una copia corregida, un JPEG que conserva la
fecha, la cámara y la posición; los archivos RAW se envían tal cual. Los demás
programas siguen mostrando la imagen comprimida. Una imagen que ya es más de
dos veces más larga que ancha se considera corregida en otro sitio.

### Fotos que indican un objetivo equivocado

Un objetivo sin contactos no dice nada a la cámara: esta escribe el último
objetivo elegido en su menú, que puede no ser el que usaste. *rangée* mira las
fotos que no indican la apertura, y solo esas. Cuando se analizan sus caras,
las juzga junto con las fotos tomadas al mismo tiempo:

- las caras comprimidas o no distinguen un objetivo anamórfico de los demás;
- una cara que llena la imagen casi nunca viene de un gran angular extremo;
- las fotos tomadas con pocos segundos de diferencia tienen el mismo
  objetivo.

La propia foto pregunta entonces **¿Objetivo equivocado?**, con el objetivo
que indica. Debajo, **Ignorar** conserva ese objetivo y quita la duda, el
botón siguiente acepta el que era probablemente. **Otro** muestra tus demás
objetivos sin contactos, luego **Ningún objetivo**, para una foto que no
debe indicar ninguno, y **Añadir uno nuevo…**. Un objetivo añadido se puede
elegir enseguida para las demás fotos. Una respuesta puede resolver las
fotos tomadas al mismo tiempo.

El panel derecho dice también **Probablemente el objetivo equivocado**, por
qué, y ofrece las mismas opciones, para una foto o todas las seleccionadas.
En una foto sin duda, **Elegir el objetivo** los ofrece todos, incluido el
que escribió la cámara. El filtro muestra solo las fotos dudosas con
**Probablemente el objetivo equivocado**.

Los archivos de las fotos no se modifican. El objetivo elegido se escribe en
el archivo XMP (`exifEX:LensModel` y `exif:FocalLength`) y se usa en todas
partes: listas, búsqueda, filtro y proporción de un objetivo anamórfico. No
se dice nada de las fotos sin cara ni vecina con la que juzgarlas, y *rangée*
puede equivocarse: nada cambia hasta que aceptas.

### Copiar una foto

**Copiar**, encima de las fotos o en el menú de una foto, ofrece dos
copias:

- **Imagen al portapapeles** hace un JPEG de la foto, sea cual sea su formato,
  para pegarlo en un mensaje o un documento. En **General**, la configuración
  dice cómo: su tamaño máximo (2048 píxeles al principio; las opciones son las
  de las fotos compartidas), su calidad (85 %) y qué metadatos lleva: todos,
  todos menos la ubicación, o ninguno, que es la opción habitual. También dice
  cuánto pesa una imagen así, a partir de algunas fotos de la fototeca.
- **Archivos al portapapeles** copia los archivos originales de las fotos
  seleccionadas, tal cual, para pegarlos en un gestor de archivos.

## Clasificar las fotos

### Estrellas y etiquetas de color

Haz clic en uno de los cinco corazones de una foto para darle ese número de
estrellas, sin seleccionarla antes; un clic en el mismo las quita. La línea
encima de las fotos y el panel derecho lo hacen, también con las etiquetas,
para todas las fotos seleccionadas. Las teclas 0 a 5 dan ese número de
estrellas a las fotos seleccionadas. F1 a F5 ponen una etiqueta de color
(rojo, amarillo, verde, azul, morado); la misma tecla la quita. Ambas cosas
funcionan en la lista, en el visor y al comparar.

### Título, pie de foto y palabras clave

El panel derecho tiene un campo para cada uno, que se guarda al pulsar Intro
o al salir del campo, para una foto o para varias a la vez. Las palabras
clave se escriben con comas entre ellas. El panel izquierdo muestra todas
las palabras clave en uso. *rangée* conoce unas 11 000 palabras corrientes:
las muestra en tu idioma y las escribe en inglés en los archivos, para que
cada cosa tenga una sola palabra, la escriba quien la escriba. «cinturón» se
escribe «belt». Una palabra que no conoce, como un nombre, se escribe tal
como la has escrito.

### Las palabras clave en un árbol

Las palabras clave se ordenan en diez ramas: Personas, Actividad y evento,
Lugar y entorno, Naturaleza, Objeto, Edificio y arte, Marca y texto,
Aspecto, Ambiente y Sin ordenar. Todas menos la última tienen grupos, así
que una palabra clave está en el tercer nivel: Objeto, luego Mobiliario,
luego `silla`. Un clic en una rama o en un grupo muestra sus fotos; su
flecha lo abre.

Un clic en **Palabras clave**, en el panel izquierdo, las muestra todas en
una sola nube, por orden alfabético. Cuantas más fotos tiene una palabra
clave, más grande es, y su color es el de su rama. Las ramas y los grupos
también están: las ramas en letras muy gruesas, los grupos en negrita, las
palabras clave en letras finas. Un clic en una palabra muestra sus fotos, y
el panel izquierdo se abre en el lugar de esa palabra en el árbol.

- *rangée* conoce el lugar de las 11 000 palabras que puede poner y las ordena
  por sí solo, sin modelo. Las demás palabras clave, como los nombres que
  escribes, las ordena el modelo que escribe los textos, solo a partir de
  las palabras; sin modelo se quedan en Sin ordenar.
- Para mover una palabra clave, arrástrala a una rama o a un grupo, o haz
  clic derecho en ella y elige **Mover a…**, donde también puedes crear un
  grupo. El modelo no vuelve a moverla.
- El árbol se guarda una sola vez en la fototeca, en `.rangee/KEYWORDS`. Los
  archivos XMP contienen las palabras clave simples como antes y, junto a
  ellas, las ordenadas con sus ramas (`Object|Furniture|chair`), para los
  programas que muestran un árbol. Los nombres de las ramas están ahí siempre
  en inglés.

### Comparar una al lado de otra

Con entre 2 y 16 fotos seleccionadas, la tecla C o el botón Comparar las
muestra juntas.

- La rueda, las teclas `+` y `-`, o los botones de arriba amplían y
  reducen; `*` vuelve a mostrar las fotos enteras. Arrastrar las mueve.
- Con **Ampliar y mover a la vez** activado, todas las fotos siguen a
  aquella sobre la que actúas. Desactívalo para manejar una sola.
- Un clic elige una foto, que se distingue por su marco: las estrellas,
  las etiquetas y Supr actúan sobre ella.
- El botón de pantalla arriba a la derecha de la foto que está bajo el
  puntero muestra esa foto sola en toda la pantalla. Ahí las flechas
  recorren las fotos comparadas; F11 o Esc vuelve a la comparación.
- Esc vuelve a la lista.

### Desechar, en dos pasos

**¿Por qué marcar primero?** Para ordenar deprisa una sesión grande. Con
cientos de fotos por revisar, marcas las que no quieres sin pararte a
decidir del todo en cada una. Después lo piensas otra vez: las fotos
marcadas siguen ahí, junto a las demás, y una tecla quita la marca. Las
mueves a la papelera todas a la vez, cuando lo tienes claro.

1. Supr o Retroceso **marca** las fotos seleccionadas: un marco rojo
   discontinuo y un icono de papelera. La misma tecla quita la marca. El
   botón **Marcar para la papelera** también lo hace, y dice **Desmarcar**
   para las fotos ya marcadas. Se quedan en su sitio, atenuadas.
2. **Mover a la papelera** mueve todas las fotos marcadas, cada una con
   todos sus archivos, a la papelera de su álbum. **Desmarcar todo** quita
   en cambio todas las marcas.

**Papelera de este álbum…**, encima de las fotos de un álbum, muestra lo que
contiene su papelera, devuelve las fotos a donde estaban, y la vacía. Vaciar la
papelera es la única manera en que *rangée* elimina una foto de la fototeca.

Los tres botones tienen tres iconos: una papelera cerrada marca, una flecha
que entra en una papelera mueve, y una flecha que sale de una papelera abre
la papelera.

### Álbumes

Un clic derecho en la lista de álbumes crea un álbum nuevo, renombra uno, o
elimina uno después de preguntar. Más abajo se explica qué hacen copiar y
eliminar. Las fotos arrastradas desde la lista hasta un álbum se mueven a él
con todos sus archivos; los archivos de imagen arrastrados desde otro sitio
hasta un álbum se importan a él.

**Mover**, encima de las fotos o en su menú, pregunta a qué álbum van las
fotos seleccionadas: escribe parte de su nombre, o el nombre de un álbum
nuevo. **Ningún álbum** las devuelve a las carpetas por día. Una foto está
en un solo álbum, así que deja aquel en el que estaba. Lo que tú y *rangée*
sabéis de ella la acompaña. Una foto se queda donde está cuando el álbum ya
tiene una con ese nombre.

**Deshacer**, en la parte inferior de la ventana, devuelve las fotos a su
sitio, también las arrastradas. Sigue ahí hasta que *rangée* tenga otra cosa
que decir. Un álbum creado para ellas, ya vacío, va a la papelera de la
fototeca.

### Los álbumes y las demás fototecas

*rangée* recuerda los álbumes de cada fototeca que ha abierto, con cuatro
imágenes pequeñas de cada uno. Los que no contiene ninguna fototeca abierta
están en gris, en el panel izquierdo y en la página de los álbumes. El ojo,
junto a **Álbumes**, los muestra o los oculta.

Un clic en un álbum gris abre una página sobre él: sus imágenes, las fototecas
y las copias de seguridad en línea que lo contienen, y si sigue la regla 3-2-1.
Si una de esas fototecas está conectada, **Abrir esta fototeca y el álbum** lo
muestra; tus fotos nuevas siguen yendo a la fototeca de importación. El panel
derecho dice cómo está la regla 3-2-1 para los álbumes de las fototecas
abiertas.

En el menú de un álbum, con un clic derecho:

- **Copiar en otra fototeca** lo copia en una copia conectada de la fototeca.
  En un álbum gris, **Copiar en esta fototeca** lo trae aquí.
- **Eliminar este álbum…** pregunta de dónde. **Eliminar solo de esta
  fototeca** vuelve a leer cada foto en otra fototeca conectada que contiene el
  álbum, y luego la elimina aquí definitivamente. Una foto que falta o está
  dañada allí se queda aquí. **Eliminar de todas partes** mueve el álbum a la
  papelera de esta fototeca y de las copias conectadas. Después solo se puede
  recuperar a mano. Las copias desconectadas lo harán en su próxima
  sincronización, y las copias de seguridad en línea lo conservan.
- **Olvidar las fototecas desconectadas que lo contienen…** hace que *rangée*
  ya no cuente esas copias. En un álbum gris, **Olvidar este álbum…** lo quita
  de la lista. No se elimina ninguna foto, y lo olvidado vuelve cuando la
  fototeca se conecta de nuevo.

Copiar un álbum, o eliminarlo solo de esta fototeca, sincroniza las dos
fototecas por completo, no solo ese álbum. **Eliminar solo de esta fototeca**
está en gris en una fototeca que guarda todos los álbumes, y cuando no hay
conectada otra fototeca que contenga el álbum.

## Lo que *rangée* calcula a partir de las fotos

Sobre un álbum se pueden hacer cuatro trabajos. Cada uno se pide en la
página Importar, o más tarde desde el menú de un álbum.

### Calidad y fotos parecidas

Es una ayuda para clasificar cuando hay muchas fotos. Tras una ráfaga, o un
día con cientos de fotos, diez imágenes pueden parecer iguales, y encontrar la
que está nítida y en la que nadie parpadea obliga a abrirlas una por una.
*rangée* las mira todas antes: agrupa las que se parecen, pone la mejor
primero y muestra cuáles están borrosas, demasiado oscuras o con los ojos
cerrados. Es solo una ayuda. No tira nada: eliges tú, y una foto borrosa puede
ser la que más te gusta.

Cada foto se mide sobre una imagen reducida: su nitidez, qué parte de ella
es demasiado clara o demasiado oscura y, cuando se encuentra una cara, la
nitidez de sus ojos y la amplitud de su sonrisa. Después, las fotos de un
álbum se comparan entre sí y reciben de 1 a 5 estrellas; la mejor siempre
recibe 5.

- Estas estrellas se dibujan como una fila de cinco destellos, primero
  llenos y luego huecos. Las estrellas que pones tú son una fila de cinco
  corazones, encima. Están huecos si no has puesto ninguna.
- Las fotos de un mismo álbum hechas con menos de un minuto entre una y
  otra, y cuyas imágenes coinciden salvo un pequeño desplazamiento, forman
  un grupo de **fotos parecidas**, y cada una indica cuántas son (`≈ 7`).
- **Grupo**, encima de las fotos, pone las fotos de un grupo una al lado de
  otra, cada una en un marco del mismo color. La primera dice cuántas son.
  La mejor va primero. Ninguna otra foto está en su línea. No se oculta
  nada: las ves todas y eliges. Un clic en la etiqueta selecciona todo el
  grupo, y luego C lo compara. Sin marcar, cada foto queda a su hora.
- La configuración tiene un control deslizante que fija cuánto deben
  parecerse las fotos.

Lo que se ha medido se ve en dos sitios:

- La sección **Calidad** del panel derecho tiene un gráfico de telaraña y
  once barras, y luego un histograma de los colores. Tres de las barras
  tratan de la cara, cuando hay una: la nitidez de los ojos, lo abiertos que
  están y la sonrisa. En un grupo cuentan los ojos más cerrados: basta con
  que una persona mire hacia abajo.
- **Calidad**, encima de las fotos, pone lo mismo sobre cada foto de la
  lista, con sus colores debajo. Cada clic, o Q, pasa de nada a la telaraña,
  luego a las barras y otra vez a nada; su casilla muestra cuál. En una foto
  abierta sola, también a pantalla completa, está abajo a la izquierda.

Cada barra compara la foto solo con su álbum. La peor del álbum tiene una
barra roja muy pequeña, la mejor una barra verde y llena. Entre las dos, la
barra se alarga y pasa del rojo al amarillo, y luego al verde. Una barra no
es una nota: en un álbum de fotos nítidas, la menos nítida tiene aun así una
barra roja.

Con la telaraña o las barras, unos cuadrados pequeños muestran en la foto lo
que se midió: uno alrededor de cada ojo, y uno alrededor de la boca de la
cara principal. Su color es el de la barra: rojo para los ojos más cerrados
o la sonrisa más pequeña del álbum, luego amarillo, y verde para los
mejores. En una foto de grupo, los ojos de cada cara lo bastante nítida
tienen sus cuadrados. Para las fotos analizadas antes de que *rangée* dibujara
estos cuadrados, elige una vez **Analizar** y luego **Lo que falta**.

Otras dos barras salen de la foto a tamaño real y de la cámara. **Poco
grano** mira las partes lisas de la imagen. No dice nada cuando la cámara
debía añadir grano, como en una película. **Recta** dice cuántos grados se
inclinaba la cámara. Solo algunas cámaras lo escriben, como la Fujifilm
X-T6. Solo se muestra, y nunca cuenta en las estrellas.

El porcentaje sobre la foto, también en el panel derecho, es su **puntuación
media**: todas sus medidas juntas, y lo que más cuenta es la nitidez del
sujeto y los ojos. Los destellos salen de ella.

Una foto que tiene fotos parecidas muestra también su puesto entre ellas:
`#2/5 · 73 %` es la segunda mejor de cinco. El porcentaje indica lo buena
que es solo al lado de esas cinco, con todas las medidas juntas.

### Buscar personas

Se buscan las caras en cada foto, y se guardan para agruparlas por
persona. Consulta [Personas](#personas).

### Leer el texto

*rangée* lee lo que está escrito en tus fotos: letreros, menús, carteles,
billetes. Después encuentras una foto por una palabra que viste en ella.
Consulta [Buscar](#buscar).

- El panel derecho muestra lo que se ha leído, en **Texto en la foto**, con
  un botón para copiarlo.
- Este texto se guarda aparte. Nunca va a tus títulos, pies de foto o
  palabras clave, ni a los archivos XMP.
- *rangée* lee los idiomas escritos con letras latinas, el chino y el japonés.
  No lee otras escrituras, como el coreano, el árabe o el ruso.
- Comete errores: una letra equivocada, una palabra partida en dos, un texto
  pequeño o borroso que se le escapa. La búsqueda acepta algunas letras
  equivocadas.
- Tarda unos 2 segundos por foto. Por eso su casilla en la página Importar
  no está marcada al principio. Los vídeos no se leen.
- Lo que está escrito en la foto de un pasaporte o de una carta también se
  puede buscar. Se queda en tus fototecas y en tus copias.
- De la lectura se encarga un pequeño modelo dentro de *rangée*, PP-OCRv5, no
  un LLM. En nuestras pruebas, los LLM escribían a veces palabras que no
  estaban en la foto.

### Describir las fotos

Un modelo que ve imágenes escribe un título (unas pocas palabras), un pie de
foto (una frase objetiva) y hasta doce palabras clave para cada foto. *rangée*
no contiene ningún modelo de este tipo: se lo pide a
[Ollama](https://ollama.com), un programa aparte que ejecuta modelos en tu
equipo. La configuración muestra los modelos que tiene Ollama y que pueden
mirar una imagen. [Cómo instalarlo](ai.md#instalar-ollama).

- Solo se rellenan un título vacío, un pie de foto vacío y unas palabras
  clave vacías: lo que has escrito tú no se sustituye nunca. Las fotos
  descritas antes de que *rangée* escribiera títulos reciben uno cuando eliges
  **Analizar › Lo que falta**.
- Las fotos que son casi la misma imagen reciben una sola descripción,
  escrita para la más nítida. Es más estricto que para las fotos parecidas.
- El modelo solo puede usar palabras de la lista de Open Images: «belts» se
  convierte en «belt», y una palabra que no está en la lista se descarta.
  Una palabra sin traducción se muestra en inglés.
- El panel derecho indica el modelo que escribió un texto. Un texto que
  has cambiado es tuyo desde ese momento.

### Elegir qué hace la IA

La IA hace cuatro cosas en *rangée*. Tú eliges cuáles.

- **Reconocer las caras**: encuentra las caras en tus fotos, agrupa las
  fotos de una misma persona, y ve las sonrisas y los ojos abiertos. Forma
  parte de *rangée*: no hay nada que instalar.
- **Leer**: lee lo que está escrito en tus fotos, como un letrero o un menú,
  para que las encuentres por ese texto. También forma parte de *rangée*.
- **Comprender**: mira una foto y encuentra sus palabras clave, ordena las
  palabras clave que has escrito tú, comprende las frases que escribes en la
  barra de direcciones, te ayuda a escribir scripts, y responde a las
  preguntas de tus scripts.
- **Escribir textos**: escribe pies de foto, títulos y el texto de tus
  publicaciones, los traduce, y puede escribir una línea sobre tus
  recuerdos. Una IA que comprende y escribe se llama LLM. Funciona en
  Ollama, un programa aparte que instalas tú.

La configuración, en IA, ofrece cuatro opciones:

- **Desactivar toda la IA**: la IA no reconoce las caras, no lee el texto de
  las fotos y no escribe nada. Escribes tú los pies de foto, las palabras
  clave y las publicaciones.
- **Desactivar los LLM**: la IA reconoce las caras y lee el texto de las
  fotos, pero no escribe nada. Escribes tú los pies de foto, las palabras
  clave y las publicaciones. No se usa Ollama.
- **Activar los LLM, pero no para escribir textos**: La IA reconoce las
  caras y lee el texto de las fotos. El LLM encuentra y ordena las palabras
  clave, comprende lo que escribes en la barra de direcciones y ayuda con
  los scripts. Escribes tú los pies de foto, los títulos y las
  publicaciones. Ollama tiene que estar instalado.
- **Activar los LLM para todo**: Lo mismo, y el LLM también escribe textos:
  pies de foto, títulos, publicaciones y las líneas de los recuerdos. Ollama
  tiene que estar instalado.

![Lo que hace la IA en rangée, según tu elección](ai.svg)

La nitidez, la luz, la puntuación automática y las fotos parecidas funcionan
en los cuatro casos: se calculan, sin IA. Desactivar la IA no borra nada:
los nombres, los pies de foto y las palabras clave se quedan.

Lo que necesita la IA que has desactivado se apaga también. Un texto pequeño
debajo dice por qué, con un enlace a esta opción. Cuando vuelves a activar
la IA, todo queda como lo tenías, y los álbumes que esperaban continúan.

En los cuatro casos, la IA funciona solo en tu equipo. Ninguna foto ni
ningún texto se envía a una IA en línea. Solo tú puedes cambiarlo,
escribiendo la dirección de otro equipo en Ollama. La única otra excepción
es [un asistente de IA tuyo](#dejar-entrar-a-un-asistente-de-ia), si le
permites mirar tus fotos.

[Herramientas de IA para *rangée*](ai.md) explica cómo instalar Ollama, entre
qué modelos elegir, qué idiomas escriben y qué es la temperatura.

### Pedir, rehacer, borrar

- **Analizar**, y luego **Lo que falta**, encima de las fotos, o la tecla A,
  lanza los cuatro trabajos sobre las fotos seleccionadas, o sobre todas las
  mostradas si no hay ninguna seleccionada. Solo se calcula lo que falta.
- Una foto aún sin analizar muestra cinco destellos grises: un clic en
  ellos analiza esa foto. Cuando se conoce su calidad toman el color de
  énfasis, con uno a cinco llenos.
- Un álbum entero espera en la cola del panel Tareas; unas pocas fotos se
  procesan enseguida.
- **Analizar** está también en el menú de un álbum y de una foto. **Todo de
  nuevo** y **Borrar los resultados** preguntan de cuál de los cuatro
  trabajos se trata. **Todo de nuevo** toma todas las fotos mostradas cuando
  no hay ninguna seleccionada; **Borrar los resultados** solo actúa sobre
  fotos seleccionadas.
- **Los cuatro**, en **Todo de nuevo**, repite los cuatro trabajos de una vez.
  Los que necesitan una IA que has desactivado se dejan de lado.
- **Borrar los resultados** quita lo que *rangée* ha calculado y conserva lo
  que has dicho tú: tus estrellas, los textos que has escrito, las caras
  que has nombrado.
- El panel derecho tiene una línea para cada trabajo: su resultado, «Sin
  analizar», «En espera de análisis», «En pausa», o «Analizándose» con la
  hora a la que debería terminar. Un clic derecho en una línea en espera
  ofrece **Analizar primero este álbum**.

## Personas

El panel izquierdo tiene una sección Personas: las personas que has
nombrado, luego los grupos de caras que parecen de una misma persona y que
nadie ha nombrado todavía, luego las caras sin parecido con ninguna otra,
y luego las que has apartado.

Una línea abre una página con las caras:

- **Guardar el nombre** da el nombre escrito a las caras seleccionadas, o
  a todas las caras de la página si no hay ninguna seleccionada. Dar el
  nombre de otra persona hace de las dos una sola.
- Las caras que se parecen a alguien que has nombrado se muestran en la
  página de esa persona con un «?». Nada se nombra sin ti: **Sí, es ella**
  las nombra, **No, no es ella** las descarta definitivamente.
- **Apartar** es para lo que no es una cara, o para personas que no
  quieres nombrar; **Recuperar** lo deshace.
- **Fotos** muestra las fotos de la persona.
- Un clic derecho en una cara ofrece lo mismo, además de **Mostrar la
  foto** y **Marcar la foto para la papelera**.
- Un clic derecho en una línea de la sección Personas ofrece
  **Renombrar…**, **Fusionar con…** y lo demás para todas sus caras.

La sección Personas del panel derecho también lo hace, para la foto
seleccionada: junto a cada cara encontrada, escribe el nombre y pulsa Intro.
Los nombres que ya usas se ofrecen mientras escribes; un nombre vacío lo
quita. Cuando *rangée* cree conocer la cara, lo pregunta.

Lo que dices se usa de inmediato:

- Cada cara nombrada o confirmada ayuda a *rangée* a conocer a esa persona.
  A partir de cinco caras, pide que las demás se parezcan a las suyas tanto
  como las suyas se parecen entre sí.
- Una cara rechazada también aleja las caras que se parecen más a ella que a
  esa persona.

Límites: dos personas que se parecen pueden acabar en un mismo grupo; una
cara lejana, tapada o vista de espaldas no se encuentra; una foto movida a
otro álbum se examina de nuevo allí, y los nombres de sus caras se
pierden.

## Los lugares y el mapa

- Cuando una foto dice dónde se tomó, *rangée* la clasifica por su país y su
  población. Las encuentra por sí mismo, entre las 160 000 poblaciones que trae
  consigo: no se envía nada y no hace falta conexión.
- Un mapa sencillo también viene con *rangée*: países, ciudades grandes,
  carreteras principales y ríos, en tu idioma. Nadie sabe qué lugares miras.
- Para ver más poblaciones y carreteras, pulsa **Descargar el mapa detallado**,
  en **Lugares**, en la configuración. Pesa unos 65 MB y después también
  funciona sin internet. Muchas cámaras no escriben dónde se tomó una foto: si
  es el caso de la tuya, no lo necesitas. **Eliminar el mapa detallado** te
  devuelve al sencillo.
- Para ver las calles y dar el nombre del barrio o del pueblo, activa **Usar el
  mapa y los nombres de lugares en línea** en la configuración. El mapa viene
  entonces de OpenStreetMap, y un servicio de nombres de lugares da los nombres.
  Los lugares que ya tienen nombre lo conservan.
- El **Mapa** muestra las fotos donde se tomaron. Las fotos cercanas entre
  sí comparten un círculo que indica cuántas son; un clic abre el lugar.
- Una foto **sin posición** toma, al importarse, la posición de la foto
  más cercana en el tiempo (una hora como máximo, por defecto), y queda
  marcada como foto con posición prestada.
  Por qué: muchas cámaras reciben su posición de tu teléfono, por Bluetooth.
  Esa conexión a veces se corta un rato: algunas fotos se quedan entonces
  sin posición, aunque las tomadas justo antes y justo después tienen la
  correcta. El préstamo rellena esos huecos.
- Las fotos que ya están en la fototeca y que podrían tomar una prestada
  aparecen en **Pueden tomar una prestada**: acepta para todas o una por una,
  rechaza, o fija la posición escribiendo unas coordenadas o un nombre de
  lugar.
- Las posiciones se escriben en los archivos propios de *rangée*, nunca en
  las fotos.

## Cámaras

Al importar, *rangée* guarda lo que cada foto dice de la cámara, el objetivo,
la distancia focal, la apertura, el tiempo de exposición, el ISO y el flash. El
panel izquierdo tiene una sección Cámaras: cada cámara con sus fotos, y así se
distinguen las fotos de un teléfono de las de una cámara. Bajo cada cámara van
sus objetivos. Los álbumes importados antes de que esto se guardara se leen una
vez, al abrir su fototeca.

## Buscar

Escribe en el campo de ubicación. Varios términos acotan el resultado: una
foto debe cumplirlos todos.

- `stars:4` (exactamente 4), `stars:4+` (4 o más), `stars:0` (ninguna).
- `label:red`, o `yellow`, `green`, `blue`, `purple`, `none`.
- `person:Lou`, o `person:"Sarah B."`.
- `camera:x-t4`, `camera:none`, `lens:23mm`, `lens:none`.
- `iso:400`, `iso:3200+`, `iso:100-400`.
- `focal:23-35`, `aperture:2.8`, `exposure:1/250`, `flash:yes`.
- `date:2024`, `date:2024-07`, `date:2024-07-14`, o de una a otra:
  `date:2023-2024`, `date:2024-06..2024-08`.
- `place:Paris`: el país, la ciudad o el barrio, o parte de su nombre.
- `text:miyako`: solo lo que está escrito en la propia foto. Las mayúsculas
  y los acentos no cuentan. Una palabra de 6 letras o más puede tener una
  letra mal leída, y a partir de 9 letras, dos. Las comillas mantienen
  juntas varias palabras: `text:"mon cher Watson"`.
- `kind:video` para ver solo los vídeos, `kind:photo` para todo lo demás.
- Las palabras sueltas encuentran las fotos que tienen esa palabra como
  palabra clave, o dentro de su título, de su pie de foto, del nombre de
  alguien que aparece en ellas o del texto escrito en ellas. Las comillas
  mantienen juntas varias palabras. Una palabra clave se encuentra en tu
  idioma y en inglés.

Las mayúsculas y los acentos no cuentan: `heloise` encuentra las fotos de
Héloïse, y `arbol` las de un árbol. Si hay una Zoe y una Zoé con nombre,
`person:` las distingue.

Una búsqueda es una página como cualquier otra: se puede añadir a los
marcadores.

### Escribir una frase

Con los LLM activados, la barra de direcciones también lee frases: cuatro
palabras o más, o una pregunta que termine con un signo de interrogación.
**Preguntar a la IA** aparece entonces en primer lugar de la lista, e Intro
lo elige. Un interruptor en la configuración, en IA, lo desactiva.

«fotos de Amélie en París en 2024» se convierte en la búsqueda
`person:Amélie date:2024 place:París`. La barra de direcciones la muestra:
ves lo que se ha entendido y puedes corregirlo. Las palabras que no tiene
ninguna foto se dejan fuera, y la barra de abajo las nombra.

«¿cómo creo una copia de seguridad?» recibe una respuesta corta, escrita a
partir de esta documentación, con un botón que abre la página adecuada de
*rangée* y otro que abre la documentación en ese punto. El modelo comete
errores: en caso de duda, lee la documentación.

La frase la lee el modelo de las publicaciones. Funciona en tu equipo, como
toda la IA de *rangée*.

## Otros programas

### Abrir una foto en otro programa

La configuración decide qué hace un doble clic, y qué programa instalado
revela un archivo RAW, edita una foto o la muestra.

### Archivos XMP

Lo que dices de una foto (estrellas, etiqueta de color, título, pie de
foto, palabras clave, nombres de personas) se guarda en un archivo XMP
estándar junto a ella, que otros programas leen. Cuando otro programa
tiene su propio archivo XMP para una foto, el panel derecho muestra lo que
dice, y un ajuste decide qué hace *rangée* con ello: completar lo que la
foto no tiene, dejar que gane el archivo más reciente, o solo mostrar.
*rangée* no escribe nunca en el archivo del otro programa.

### Copias editadas

Una copia exportada por otro programa se agrupa con su foto cuando está en
`exported/` o `darktable_exported/` dentro de la carpeta de la foto y
tiene el nombre de la foto. El visor muestra primero la copia editada; la
tecla E pasa a la versión siguiente, y la foto de la cámara es la última.

### Renderizar con darktable

Cuando darktable guarda ediciones de una foto y no se ha exportado ninguna
copia, el visor tiene un botón que pide a darktable un JPEG a tamaño
completo con esas ediciones. Tu darktable, su configuración y sus archivos
quedan intactos.

## Scripts

Un script es un pequeño programa que escribes, en el lenguaje Lua, para
hacer lo mismo con muchas fotos. Puede cambiar sus corazones, su etiqueta,
su título, su pie de foto, sus palabras clave y su álbum, y marcarlas para
la papelera. Nunca elimina una foto ni cambia el archivo de una foto.

![Lo que un script puede hacer en rangée, y cómo](scripts.svg)

### Usar un script

**Configuración**, **Scripts** muestra tus scripts. Hay tres ejemplos para
empezar. **Nuevo script** crea uno, y **Editar** lo abre: mira [El editor de
scripts](#el-editor-de-scripts).

- Activa un script, selecciona fotos, haz clic derecho y elígelo en
  **Scripts**.
- **Tecla** le da una tecla: F7, F9 o F12, sola o con Mayús o Ctrl.
- **Después de cada importación** lo ejecuta en las fotos que se acaban de
  importar.

*rangée* te muestra primero la lista de lo que cambiaría. No se escribe nada
hasta que eliges **Cambiar las fotos**. **Deshacer**, en la barra de abajo,
lo devuelve todo como estaba, hasta que cambies otra cosa.

Un script que tarda demasiado se puede parar en el panel Tareas. Sus errores
van al Registro y a la campana.

### Escribir un script

Un script se ejecuta una vez para cada foto, que se llama `image`:

```lua
if image.rating == 5 then
    image.green = true
    image:attach_tag("best")
end
```

Los nombres son los de darktable siempre que darktable tiene lo mismo. Un
script hecho para darktable no funciona aquí tal cual.

La [referencia de Lua](lua-reference.md) explica cada palabra que un script
puede usar, con un ejemplo. En la aplicación está al lado de este manual, en
la parte de arriba de la ventana.

- Para leer y escribir: `image.rating`, `image.title`, `image.description`
  (el pie de foto), y las etiquetas `image.red`, `image.yellow`,
  `image.green`, `image.blue`, `image.purple`.
- Solo para leer: `image.filename`, `image.album`, `image.people`,
  `image.country`, `image.city`, `image.latitude`, `image.longitude`,
  `image.exif_datetime_taken`, `image.exif_model`, `image.exif_lens`,
  `image.marked`.
- Palabras clave: `image:attach_tag("…")`, `image:detach_tag("…")`,
  `image:has_tag("…")`, `image:get_tags()`.
- Álbum y papelera: `image:move_to("…")`, `image:mark()`, `image:unmark()`.
- Una pregunta al LLM: `image:ask("…", {"…", "…"})`.
- `print("…")` escribe una línea en el Registro.

### El editor de scripts

**Nuevo script** y **Editar** abren el script en una ventana propia.

- A un lado, todo lo que un script puede usar aparece en un árbol: la foto,
  sus palabras clave, su álbum y el lenguaje Lua. Un clic en una palabra la
  explica, con un ejemplo. Un doble clic la escribe en el script.
- **Probar** muestra la lista de lo que el script cambiaría en las fotos
  seleccionadas en *rangée*. No se escribe nada ni se ejecuta ningún otro
  programa. Un error se muestra con su línea.
- **Guardar** conserva el script. No cambia ninguna foto.
- **Deshacer**, **Rehacer** y una búsqueda también están ahí. **Abrir en
  otro editor** abre el script en el editor de texto de tu equipo.

Un LLM puede ayudar, si lo has [activado](#elegir-qué-hace-la-ia):

- **Preguntar**: di con tus palabras qué debe hacer el script, o qué hay que
  cambiar en él.
- **Corregir**: corrige el error de la última prueba.
- **Explicar**: dice con palabras sencillas qué hace el script.

Ves lo que cambiaría en el script, y luego pulsas **Aceptar** o
**Rechazar**. Nunca ejecuta ni guarda un script, y nunca ve tus fotos.
Comete errores: una vez aceptado el cambio, prueba el script. Un modelo más
grande suele escribir mejores scripts: elígelo en **Configuración**, **IA**,
**Modelo para los scripts**.

### Preguntar al LLM sobre una foto

Un script puede hacer una pregunta sobre una foto, y usar la respuesta:

```lua
if image:ask("Is there a dog?", {"yes", "no"}) == "yes" then
    image:attach_tag("dog")
end
image.description = image:ask("Describe this photo in one sentence.") or image.description
```

- **Con una lista de respuestas**, la respuesta es siempre una de la lista.
  Da respuestas de las que solo una pueda ser cierta: para una casa en un
  campo, «edificio» y «paisaje» lo son las dos.
- **Sin lista**, la respuesta es un texto, en el idioma de la pregunta.
- **Para un vídeo**, la respuesta es `nil`, es decir, nada: no hay imagen
  que mostrar. En el ejemplo, `or image.description` deja entonces el pie de
  foto como está.

El LLM tiene que estar [activado](#elegir-qué-hace-la-ia). Con **Activar los
LLM, pero no para escribir textos**, solo obtienen respuesta las preguntas
con una lista.

Responde el modelo que mira las fotos. Recibe una copia pequeña de la foto.
Cada pregunta tarda unos segundos: con 1.000 fotos, media hora o más. Puedes
detener el script en cualquier momento en el panel Tareas. Si Ollama deja de
responder, el script se detiene, y no se escribe nada.

Un LLM comete errores: lee la lista de los cambios antes de aceptar.

### Ejecutar otros programas

Un script puede pedir que se ejecute otro programa, cuando has activado
**Permitirle ejecutar otros programas** para ese script:

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

El programa recibe una copia de la foto, nunca la foto misma, y la copia se
elimina después. *rangée* no puede impedir ni deshacer lo que un programa hace
en otro lugar del equipo: permíteselo solo a un script de confianza. En el
Flatpak, un script solo encuentra los programas que están dentro.

### Desde un terminal

Un script también se puede ejecutar sin la ventana:

```
rangee --run green-label --on "date:2026 stars:5"
```

Un script se indica por su archivo o por su nombre. Después de `--on` va una
búsqueda, como en [Buscar](#buscar). `--library FOLDER` toma otra fototeca que
la fototeca de importación. Se muestran los cambios, y se te pregunta antes de
hacer nada. *rangée* tiene que estar cerrado, y estos cambios no se pueden
deshacer en *rangée*.

## Dejar entrar a un asistente de IA

Un asistente de IA es un programa tuyo, con el que hablas. Puede mirar en
*rangée* para responderte: «enséñame mis mejores fotos del verano pasado».
Tiene que conocer MCP, el lenguaje común entre los asistentes y los demás
programas.

**MCP está desactivado por defecto.** Primero tienes que activarlo, en
**Configuración**, **IA**: hasta entonces, ningún asistente ve nada.

[Herramientas de IA para *rangée*](ai.md#configurar-mcp) explica cómo activar
MCP, qué puede ver y cambiar el asistente, qué preguntarle y cómo usar uno que
se queda en tu equipo.

## Compartir en Immich

*rangée* puede enviar fotos a un servidor [Immich](https://immich.app/)
tuyo. No se envía nada si no pulsas Compartir y lo confirmas.

Compartir es algo aparte de guardar. Un lugar donde se comparten fotos guarda
copias para mostrar: no es ni una de tus fototecas ni una copia de seguridad, y
*rangée* nunca recupera tus fotos desde allí.

### Prepararlo

En la configuración, en Cuentas, pulsa **Añadir una cuenta** y elige Immich.
Indica la dirección del servidor y una clave creada en Immich, en la
configuración de tu cuenta. Da a la clave estos permisos y ningún otro:

- `asset.upload`: pregunta al servidor qué archivos tiene ya, y envía los
  demás.
- `album.read`: encuentra el álbum que has indicado.
- `album.create`: crea ese álbum cuando ninguno tiene ese nombre.
- `albumAsset.create`: pone en el álbum las fotos enviadas.
- `stack.create`: apila el archivo RAW bajo su imagen.
- `asset.read`, `asset.view`, `asset.statistics`: opcionales, para que la
  página de inicio muestre las últimas fotos del servidor y las cuente.

*rangée* pregunta al servidor si acepta la clave, y luego la pone en el
depósito de claves del equipo, nunca en la fototeca de las fotos.

Puedes añadir varias cuentas, en varios servidores o en el mismo. Dos cuentas
en el mismo servidor necesitan nombres distintos, y *rangée* no puede saber
cuál de ellas recibió una foto. La página de inicio tiene una tarjeta para
cada cuenta. Lo que se propone al compartir se ajusta en Compartir, en
**Immich**.

### Compartir fotos

Selecciona unas fotos, pulsa **Compartir** y elige la cuenta en Immich. O haz
lo mismo desde **Compartir** en el menú de un álbum. Sin ninguna foto
seleccionada, compartir en Immich toma todas las fotos mostradas. La ventana
lista los álbumes de Immich, el último creado primero: elige uno, escribe el
nombre de uno nuevo, o «Ningún álbum» para que vayan solo a la cronología.
También pregunta si hay que enviar los archivos RAW: la configuración, en
Compartir, dice si esa casilla aparece marcada de entrada. Con cada archivo
va lo que has dicho de la foto: el pie de foto, las estrellas, las palabras
clave y los nombres de las personas.

Las fotos marcadas para la papelera, o que están en ella, nunca se
comparten.

Un archivo que el servidor ya tiene no se envía de nuevo. Con una marca de
agua, cada vez que las compartes se envían copias nuevas. Si has editado una
foto después de compartirla, la nueva versión se apila sobre la antigua, y no
se borra nada en el servidor. Una foto compartida lleva un «↑», y el panel
derecho enlaza con ella en el servidor. Se guardan todos los enlaces. Una foto
compartida en varios sitios, o varias veces en el mismo, los muestra todos en
el panel derecho, el más reciente primero.

Límites: los vídeos no se envían; el pie de foto, las estrellas, las
palabras clave y los nombres que cambias después de enviar una foto no se
envían de nuevo; una foto quitada en un lado no se quita en el otro.

## Compartir en Pixelfed

*rangée* puede compartir unas fotos en una publicación en
[Pixelfed](https://pixelfed.org/), donde cada uno sigue las fotos de los
demás. No se envía ninguna foto ni ningún texto hasta que pulsas Compartir y
confirmas. Solo el nombre de la ciudad sale al abrirse la ventana, para
buscarla en tu servidor.

### Conectar tu cuenta

En la configuración, en Cuentas, pulsa **Añadir una cuenta** y elige
Pixelfed. Escribe la dirección de tu servidor Pixelfed, como
`https://pixelfed.social`, y pulsa **Conectar**. Tu navegador se abre en ese
servidor. Acepta allí: *rangée* se conecta entonces solo. *rangée* nunca ve tu
contraseña. La clave que da el servidor se guarda en el depósito de claves
del ordenador. **Quitar**, en Cuentas, la quita de él.

Puedes añadir varias cuentas. Para una segunda en el mismo servidor, cierra
antes la sesión de la primera en tu navegador: si no, el servidor da otra
vez la misma cuenta, y *rangée* lo dice.

### Compartir fotos en una publicación

Selecciona fotos, pulsa **Compartir** y elige la cuenta en Pixelfed. Una
ventana pregunta:

- El texto. Un modelo escribe uno corto a partir de las descripciones de las
  fotos y el nombre de su álbum. Sin modelo, son sus títulos y
  descripciones. Tus palabras clave siguen como hashtags: desmarca las que
  no quieras.
- Una descripción de cada foto, para las personas ciegas. Empieza con la de
  la foto. Las flechas cambian el orden de las fotos.
- Con qué se hizo cada foto: cámara, objetivo, focal, apertura, velocidad,
  ISO, exposición, flash y programa de edición. Se rellena a partir del
  archivo. Cambia o vacía lo que quieras, o desmarca **Decir la cámara y sus
  ajustes**.
- El lugar. Cuando las fotos dicen dónde se hicieron, y *rangée* conoce el
  nombre de la ciudad, se busca en tu servidor y se rellena. Elige **Ningún
  lugar** para no decir nada.
- Quién puede ver la publicación: todo el mundo, quien tenga el enlace, o
  solo tus seguidores. Una publicación para quien tenga el enlace no es
  privada: se ve sin cuenta.
- Si la publicación se queda solo en tu servidor, su idioma, quién puede
  citarla, si es sensible, y si los comentarios están permitidos o
  protegidos. Los comentarios protegidos solo se muestran cuando los
  aceptas.

El modelo escribe el texto al abrirse la ventana. La **flecha en el sentido
de las agujas del reloj** le hace escribir otro, tantas veces como quieras.
La **flecha en sentido contrario** regresa al texto anterior, sin límite.
Después, la flecha en el sentido de las agujas del reloj recorre primero los
textos ya escritos, y solo pide uno nuevo después del último. El
**cuadrado** acaba la espera y deja los textos como están. Lee y corrige lo
que escribió un modelo antes de compartir.

La configuración, en Compartir, tiene un **Idioma de tus publicaciones**. Si
no es el de tus descripciones, el modelo traduce también las descripciones.
Elige otro idioma en la ventana y los textos se vuelven a escribir en él. Si
el modelo no responde, los textos quedan como están y la ventana dice por
qué. Tus fotos conservan sus descripciones.

El servidor recibe una copia JPEG de cada foto, reducida cuando pesa
demasiado para él. La copia no dice ni dónde, ni cuándo, ni quién, ni con
qué cámara: solo se envía lo que ves en la ventana, y tu nombre si lo pides.
A un servidor antiguo le faltan algunas de estas opciones: están en gris.
Tus archivos no cambian.

Cada servidor dice cuántas fotos y caracteres acepta por publicación: la
ventana te lo dice antes de enviar nada. Una publicación se hace con todas
sus fotos o no se hace.

Una foto compartida lleva un «↑», y el panel derecho enlaza con la
publicación. Se guardan todos los enlaces. Una foto compartida en varios
sitios, o varias veces en el mismo, los muestra todos en el panel derecho,
el más reciente primero.

Límites: los vídeos no se envían; *rangée* no cambia ni borra una publicación.
Por ahora solo se ha probado en un servidor Pixelfed real.

## Compartir un álbum como página web

*rangée* puede hacer una página web de un álbum, o de las fotos que elijas, y
darte un enlace para enviar. Quien lo abre ve las fotos en un navegador, sin
cuenta ni aplicación.

- **Quien tiene el enlace ve las fotos.** No hay contraseña. El enlace no se
  puede adivinar, salvo si le quitas las letras al azar. Pero quien lo tiene
  puede pasarlo a otros y guardar las fotos.
- **Estas fotos no están cifradas**, a diferencia de la copia de seguridad:
  la empresa que las guarda podría mirarlas.
- **El enlace funciona hasta que lo detienes.** Entonces se eliminan las
  copias que *rangée* puso en línea, no las que otros guardaron.

### Elegir adónde van los álbumes compartidos

No hay nada que elegir de antemano. **Compartir** muestra todos los sitios donde
puedes compartir, en Página web, Immich, Pixelfed y Wikimedia Commons: eliges
uno cada vez. Todas tus cuentas S3, SFTP, FTPS y FTP pueden contener álbumes
compartidos, también la de tu copia de seguridad. Las añades en Cuentas.

- **Tu S3**: los enlaces empiezan por la dirección que da la empresa. Lo mejor
  es un contenedor solo para los álbumes compartidos, con Versioning
  desactivado: lo que dejas de compartir se elimina entonces de verdad. Una
  copia de seguridad necesita Versioning activado: en el mismo contenedor, lo
  que dejas de compartir ya no se ve, pero se conserva y lo sigues pagando. En
  OVH, deja que el usuario de tus claves administre el contenedor: sin eso,
  nadie puede abrir las fotos. El nombre del contenedor se ve en los enlaces:
  elige uno que no diga nada privado.
- **SFTP, FTPS y FTP**: los enlaces empiezan por la dirección web de la
  cuenta. Para cambiarla, edita la cuenta.

Para probar una cuenta en un servidor, edítala y pulsa **Probar**: *rangée*
envía una página diminuta, la mira como lo haría cualquiera y la quita. Un
servidor no dice lo que permite tu suscripción: escríbelo en **Espacio que
permite tu suscripción**, por ejemplo 100 MB. *rangée* resta lo que él mismo ha
puesto allí, dice lo que queda, y avisa antes de una copia de seguridad o un
álbum compartido que no cabría. No cuenta los demás archivos de tu sitio web.

### Compartir un álbum o algunas fotos

En el menú de un álbum, abre **Compartir** y elige la cuenta en Página web. O
selecciona fotos y haz lo mismo con el botón **Compartir**: si no hay ninguna
foto seleccionada, se toman todas las fotos mostradas. Una ventana pregunta:

- El título de la página, y una línea de texto si quieres.
- La dirección de la página: las palabras de las que está hecho el enlace.
  **Añadir letras al azar** pone diez letras detrás, y está marcado al
  principio. Sin esas letras, cualquiera puede adivinar el enlace y ver las
  fotos.
- Lo que muestra la página: las fechas, los títulos y pies de foto, y los
  lugares. Todo está marcado al principio. Los lugares pueden mostrar dónde
  vives: quita la marca si lo prefieres.
- **Añadir un mapa**, para que se vea de un vistazo adónde fuiste. Va después
  de las fotos, con una chincheta por ciudad, y los nombres de las ciudades
  debajo. No está marcado al principio. Si la casilla está gris, ninguna foto
  dice dónde se hizo, o no hay ninguna ciudad cerca. La ventana muestra el mapa
  antes de que lo compartas.
- Si la página tiene botones para descargar una foto, o todas en un archivo
  ZIP. Ese archivo lo hace el navegador de quien la mira: no ocupa espacio en
  el sitio web. No está marcado al principio.
- La licencia, el texto, la marca de agua, el tamaño máximo y la calidad del
  JPEG: mira [Licencia, texto y marca de agua en las fotos
  compartidas](#licencia-texto-y-marca-de-agua-en-las-fotos-compartidas). La
  licencia también aparece al final de la página.

La ventana dice cuánto ocupan las copias, y cuánto espacio queda cuando has
escrito lo que permite tu suscripción, antes de que pulses **Compartir**.
Después *rangée* las envía y muestra el enlace, con un botón para copiarlo y
otro para abrirlo. Solo se envían copias JPEG. Los archivos no dicen ni dónde
ni cuándo se hicieron, ni con qué cámara: solo lo dice la página, si lo
pides.

En la página se puede abrir una foto en grande y reproducir un pase de
diapositivas. El título, el pie de foto, la fecha y el lugar de una foto
están ocultos al principio: el botón **i**, sobre la foto en grande, los
muestra, al pasar el ratón o con un clic. La página está en el idioma de
quien la mira si es uno de los seis de *rangée*, y si no en inglés. No carga
nada de otros sitios web y no cuenta sus visitas. Pide a los buscadores que
no la incluyan. Al pie, un enlace lleva al sitio web de *rangée*.

La página nunca dice el lugar exacto de una foto: solo el nombre de la ciudad, o
del país si no hay ninguna ciudad cerca. Las chinchetas del mapa están en el
centro de las ciudades. *rangée* dibuja el mapa por sí mismo, como una imagen
guardada junto a las fotos: nada viene de otro sitio web. Un clic en el mapa, o
en el nombre de una ciudad, abre OpenStreetMap. En la configuración, en
**Lugares**, puedes descargar un mapa detallado: la imagen muestra entonces más
carreteras y ciudades.

Límites: los vídeos y los archivos raw no se envían. Las fotos marcadas para
la papelera, o que están en ella, nunca se comparten.

### Actualizar un álbum, y dejar de compartirlo

Encuentras tus álbumes compartidos en tres sitios:

- En la página de inicio, cada cuenta que contiene álbumes compartidos tiene
  una tarjeta, con cuatro de sus fotos. Al pulsarla, se ve la lista de todos
  los álbumes compartidos allí, sea cual sea la fototeca que tiene sus fotos.
- El panel derecho de un álbum dice dónde está compartido, incluso cuando su
  fototeca no está conectada.
- La configuración, en Compartir, en **Página web**, muestra la lista de los
  álbumes compartidos desde las fototecas abiertas.

Otro equipo conoce estos álbumes cuando ha leído una fototeca en la que están
anotados. Hay tres botones:

- **Editar…** cambia el título, el texto, la dirección y lo que muestra la
  página, o quita fotos. No necesita la fototeca de las fotos. Tras un cambio
  de dirección, el enlace antiguo ya no muestra nada, salvo si marcas **Llevar
  del enlace antiguo al nuevo**.
- **Actualizar…** envía lo que ha cambiado desde entonces, como fotos nuevas, y
  permite cambiar la licencia, el texto, la marca de agua y el tamaño. Necesita
  la fototeca de las fotos. El enlace sigue siendo el mismo. Nada se actualiza
  por sí solo.
- **Dejar de compartir…** elimina la página y las copias en línea. El enlace
  ya no muestra nada.

Para las tres cosas, *rangée* tiene que poder llegar a la cuenta donde está el
álbum. Si has perdido tus claves o tu contraseña, elimina tú las fotos allí,
en el sitio web de la empresa.

## Licencia, texto y marca de agua en las fotos compartidas

Las fotos que compartes en Immich, en Pixelfed o como página web pueden decir
quién las hizo, qué pueden hacer los demás con ellas y dónde se compartió cada
copia. La configuración, en Compartir, tiene estas opciones para cada sitio. La
licencia, el texto y la marca de agua están desactivados al principio. Las
fotos conservan su tamaño, salvo en los álbumes compartidos como página web:
2048 píxeles. La ventana para compartir empieza con ellas, te deja cambiarlas
para esa vez y muestra la foto tal como se compartirá. Las fotos de tu fototeca
nunca se marcan.

- **Licencia**: todos los derechos reservados, CC0 o una de las seis
  licencias Creative Commons, con el nombre del autor. Se escribe en los
  archivos JPEG que se envían y, en Pixelfed, también al final del texto. Los
  sitios web suelen quitar lo que está escrito en los archivos. No puedes
  retirar una licencia de las copias ya compartidas.
- **Texto en la foto**: lo que escribas, como «Para Anna», «Borrador» o tu
  nombre. Déjalo vacío para no escribir nada. Todas las fotos compartidas
  juntas reciben el mismo texto.
- **Posición, tipo de letra, tamaño, color y opacidad** del texto. Hay seis
  posiciones, arriba o abajo. El tipo de letra es uno de los de tu equipo. El
  tamaño es el ancho del texto, en porcentaje del ancho de la foto. El color es
  automático al principio: claro sobre una foto oscura, oscuro sobre una clara.
  La foto de la ventana para compartir muestra cada cambio.
- **Marca de agua invisible**: nadie la ve, y dice dónde se compartió una
  copia. Sigue ahí en la mayoría de las copias reducidas, recortadas o tomadas
  como captura de pantalla. Cada foto recibe una nueva cada vez que se
  comparte.
- **Tamaño máximo**: el máximo de píxeles del lado más largo. Elige uno de
  la lista, u **Otro** para escribir el tuyo. Una foto más pequeña nunca se
  agranda.
- **Calidad del JPEG**, en porcentaje: una más baja ocupa menos y muestra
  más defectos. Al principio es 95 en Immich, 90 en Pixelfed y 88 para
  una página web. En Immich solo cuenta cuando se envían copias en lugar de tus
  archivos. Tras un cambio, la siguiente actualización de un álbum
  compartido envía de nuevo todas sus fotos.

El nombre que acompaña a la licencia es el que tu cámara u otra aplicación
escribió en cada foto. Una foto que no contiene ninguno recibe el nombre
escrito en la configuración, o en la ventana de compartir. Cuando las fotos
compartidas juntas tienen varios autores, la página web o el texto de la
publicación los nombra a todos. En Wikimedia Commons, el autor lo escribes tú.

Con un texto, una marca de agua o un tamaño menor, Immich recibe copias JPEG en
lugar de tus archivos, sin los archivos raw. Con una marca de agua, una foto
que se comparte otra vez se envía otra vez, como una copia nueva. En un álbum
compartido como página web, cada foto conserva su marca de agua.

### Comprobar una marca de agua

Encuentras una de tus fotos en un sitio web y te preguntas de dónde la tomaron.
Pulsa **Compartir** y luego **Comprobar una marca de agua…**.

Dale la imagen a *rangée*, o una captura de pantalla:

- suéltala en la ventana;
- o cópiala en otro sitio y pulsa **Pegar**;
- o guárdala y pulsa **Elegir una imagen…**.

*rangée* muestra qué foto es, dónde compartiste esa copia y cuándo. Todo ocurre
en tu equipo.

Límites: solo se busca entre las fotos compartidas desde las fototecas
abiertas. Una copia sin marca de agua también se reconoce, pero entonces
*rangée* solo puede decir todos los sitios donde compartiste la foto. Es
posible que no se reconozca un trozo muy pequeño de una foto o una copia muy
cambiada.

## Verificar, y la salud de los discos

### Verificar

**Verificar las fototecas**, en la página de inicio, lee de nuevo cada archivo
y lo compara con la suma de verificación registrada al importarlo. Elige todas
las fototecas abiertas, una de ellas o un álbum. Los archivos dañados, los que
faltan y los desconocidos aparecen en el Registro. Una fototeca entera tarda
horas; una comprobación se puede detener y reanudar.

### Salud de tu disco

Al abrir una fototeca, y después cada hora, *rangée* lee lo que su disco dice
de sí mismo y lo muestra en la ficha de la fototeca. Avisa cuando el disco
indica que está fallando, cuando tiene más zonas dañadas que antes, o cuando su
última autoprueba encontró un fallo, y avisa de nuevo antes de una importación
a esa fototeca.

### Informes de salud

**Informes de salud…**, en **Más** en la ficha de una fototeca, abre sus
informes y hace uno nuevo. Para una fototeca es el informe completo del disco
(el sistema pide la contraseña de administrador). Una tarjeta de memoria no da
datos de salud, así que en su lugar se lee: todos sus archivos, o la tarjeta
entera. El informe indica lo que no se pudo leer y la velocidad de lectura. No
se escribe nada en la tarjeta.

### Prueba de velocidad

**Prueba de velocidad**, en **Más** en la ficha de una fototeca o de una
tarjeta de memoria, mide su velocidad. Cada resultado se guarda con los
informes de salud y dice cuánto tardarían 64 GB de fotos. Cuando la velocidad
ha bajado a la mitad desde la primera prueba, el informe lo dice: puede que el
disco o la tarjeta se esté gastando.

- **Una fototeca**: *rangée* escribe un archivo temporal de 1 GB como máximo,
  lo lee y lo elimina, en 30 segundos como máximo. Tus fotos no se tocan. Hacen
  falta 5 GB libres. En un NAS, la red también cuenta.
- **Una tarjeta de memoria**: *rangée* solo lee fotos, durante 15 segundos
  como máximo. El lector de la tarjeta también cuenta: compara pruebas
  hechas con el mismo.
- **Escribir en una tarjeta de memoria**: **Probar también la escritura…**,
  en los informes de salud de la tarjeta, pregunta primero, después escribe
  un archivo temporal y lo elimina. No lo hagas si has eliminado fotos por
  error y aún esperas recuperarlas. El botón está gris cuando la tarjeta
  está bloqueada o demasiado llena.

Algunas tarjetas no tienen un número que permita reconocerlas. Sus informes
se guardan junto con los de otras tarjetas así del mismo tamaño.

## Cómo se guardan las fotos en la fototeca

![Cómo se organiza una fototeca](drive.svg)

Las fotos se guardan según la fecha en que se tomaron:

- Sin álbum: `2026/2026-06/2026-06-22/`
- Álbum tomado en un solo día: `2026/2026-06 Concert Paris/`
- Álbum de varios días de un mismo mes:
  `2026/2026-06 Concert Paris/2026-06-22/`
- Álbum de varios meses de un mismo año:
  `2026/Concert Paris/2026-06/2026-06-22/`
- Álbum de varios años: `Concert Paris/2026/2026-06/2026-06-22/`

Un nombre es un solo álbum en todas tus fototecas. Un álbum que gana un día, un
mes o un año cambia de carpeta por sí solo. Los nombres de archivo de la cámara
se conservan.

En cada carpeta, los archivos RAW van a una subcarpeta `raw/`, de modo que
la carpeta misma muestra los JPEG cuando se explora sin *rangée*:

```
2026/2026-06 Concert Paris/
    DSCF1234.JPG
    DSCF1234.xmp
    raw/
        DSCF1234.RAF
    .rangee/
        SHA256SUMS
```

### Sin *rangée*

Cada carpeta de fotos lleva una carpeta oculta `.rangee` con su propia
base de datos y un archivo `SHA256SUMS`. Una carpeta se puede comprobar
sin ninguna otra herramienta:

```
cd "2026/2026-06 Concert Paris/.rangee"
sha256sum -c SHA256SUMS
```

Cada carpeta se lee con herramientas corrientes. Todos los comandos de
abajo se ejecutan desde la carpeta de fotos; ninguno escribe nada.

Listar los archivos con su tamaño, su suma de comprobación y cuándo se
importaron. La base de datos es un archivo SQLite:

```
sqlite3 -readonly .rangee/folder.db "SELECT name, size, sha256, imported_at FROM files ORDER BY name"
```

Listar las fotos por la hora en que se tomaron, con el lugar:

```
sqlite3 -readonly .rangee/folder.db "SELECT stem, taken_at, latitude, longitude FROM photos ORDER BY taken_at"
```

Estrellas, etiqueta de color, título y pie de foto de las fotos con cuatro
estrellas o más, y luego las palabras clave de cada foto:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, a.stars, a.label, a.title, a.caption FROM annotations a JOIN photos p ON p.id = a.photo_id WHERE a.stars >= 4"
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, group_concat(k.word, ', ') FROM keywords k JOIN photos p ON p.id = k.photo_id GROUP BY p.stem"
```

Cámara, objetivo y ajustes de cada foto:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, h.camera, h.lens, h.focal_length, h.aperture, h.exposure_time, h.iso FROM how_taken h JOIN photos p ON p.id = h.photo_id"
```

Quién sale en cada foto, y lo que un modelo escribió de ella:

```
sqlite3 -readonly .rangee/folder.db "SELECT DISTINCT p.stem, f.person FROM faces f JOIN photos p ON p.id = f.photo_id WHERE f.person <> ''"
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, d.title, d.caption, d.keywords FROM described d JOIN photos p ON p.id = d.photo_id"
```

Nitidez y zonas quemadas o empastadas, la menos nítida primero:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, m.sharpness, m.blown, m.crushed FROM measures m JOIN photos p ON p.id = m.photo_id ORDER BY m.sharpness"
```

Dónde se compartió cada foto:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, s.service, s.at, s.link FROM published s JOIN photos p ON p.id = s.photo_id"
```

Lo que hay en la papelera de la carpeta, y desde cuándo. Los archivos
están en `.rangee/trash/`:

```
sqlite3 -readonly .rangee/folder.db "SELECT name, trashed_at FROM trashed ORDER BY name"
ls .rangee/trash
```

Escribir la miniatura de cada foto como archivos JPEG en `/tmp/small`:

```
mkdir -p /tmp/small
sqlite3 -readonly .rangee/thumbs.db "SELECT writefile('/tmp/small/' || stem || '.jpg', jpeg) FROM thumbs"
```

Lo que se dice de una foto está también en su archivo XMP, que muestra
cualquier programa que lea XMP. Con ExifTool:

```
exiftool -Rating -Label -Title -Description -Subject -PersonInImage *.xmp
```

Lo que dicen las propias fotos, para toda una carpeta:

```
exiftool -T -FileName -Model -LensModel -DateTimeOriginal .
```

No cambies `folder.db` a mano mientras *rangée* está en marcha. *rangée* anota
ahí lo que sabe; las fotos y los archivos XMP nunca dependen de él.

La carpeta `.rangee` de la raíz de la fototeca contiene un índice de todas las
carpetas. Es solo una copia: *rangée* lo reconstruye a partir de las carpetas
cuando difieren.

## La privacidad y la red

*rangée* funciona sin red, con estas excepciones:

- **El mapa y los nombres de lugares en línea**, solo si los activas. Las
  posiciones de las fotos, redondeadas a un kilómetro aproximadamente, se envían
  entonces a un servicio de nombres de lugares (OpenStreetMap Nominatim por
  defecto), que responde con el nombre de cada lugar. Cada lugar se consulta una
  sola vez. Las imágenes del mapa se descargan del servidor de teselas de
  OpenStreetMap, que así sabe qué zonas se miran.
- **Lo que descargas tú**, al pulsar su botón: el mapa detallado y la música,
  del sitio web de *rangée*; Ollama y sus modelos, de Ollama. Cada uno ve tu
  dirección de internet. No se envía nada sobre tus fotos.
- **Los mensajes de *rangée*.** Una vez al día se lee un archivo en el sitio
  web de *rangée*, que ve tu dirección de internet. No se envía nada. Un
  interruptor en la configuración lo desactiva.
- **El desafío fotográfico.** Una vez al día se lee una página en Wikimedia
  Commons, que ve tu dirección de internet. No se envía nada. Un interruptor
  en la configuración lo desactiva.
- **Compartir**, cuando lo pides.
- **La copia de seguridad**, cuando la pides: todo se cifra antes de
  enviarse.
- **Los costes en OVH**, solo si has añadido una cuenta para ello: una vez
  al día, *rangée* pregunta a OVH lo que cuestan tus almacenamientos. No se
  envía nada sobre tus fotos.
- **Describir**, solo si pones como dirección de Ollama la de otro equipo:
  en ese caso las fotos se envían allí, reducidas.
- **Un asistente de IA**, solo si dejas entrar a uno: lo que ve va adonde
  funciona, a menudo los equipos de una empresa. Consulta [Dejar entrar a un
  asistente de IA](#dejar-entrar-a-un-asistente-de-ia).

Las caras se encuentran, y el texto se lee, con modelos integrados en
*rangée*: no se envía nada a ningún sitio y no se descarga nada. Nunca se
envía ninguna foto para dar nombre a un lugar o dibujar un mapa.

## Configuración

- **General**: tema claro u oscuro; el color de acento, el del sistema o uno de
  nueve; si los botones muestran un icono, texto o ambos (los de la barra
  superior son siempre iconos; los de la barra inferior y los enlaces de la
  página de inicio muestran siempre ambos); el idioma (inglés, francés, alemán,
  español, italiano, neerlandés), que se aplica en el próximo inicio; qué hacer
  con lo que han escrito otros programas; qué hace un doble clic y qué programas
  abren las fotos; cómo se hace una imagen copiada; cuánto permanece cada foto
  de un pase de diapositivas, y la música para descargar; qué fototecas abiertas
  guardan todos los álbumes; qué mensajes da la campana, incluidos los del sitio
  web de *rangée* y el desafío fotográfico, y si el escritorio los muestra
  también; y un botón que reconstruye el índice de las fototecas abiertas.
- **Importar**: si una importación empieza conservando o eliminando los
  archivos del origen; sonidos cuando termina una importación o una tarea
  encuentra un problema.
- **Cuentas**: los lugares en línea a los que *rangée* puede llegar: tu S3,
  SFTP, FTPS, FTP, Immich, Pixelfed y Wikimedia Commons, con sus direcciones,
  claves y contraseñas, qué usa cada uno y, para la copia de seguridad, su frase
  de contraseña, si todos los álbumes van allí de forma predeterminada y, en tu
  S3, el tipo de almacenamiento y su precio; y un archivo para llevarlas todas a
  otro ordenador.
- **Compartir**: primero tu nombre; después, en la misma página, todo lo que se
  ajusta para **Página web**, **Immich**, **Pixelfed** y **Wikimedia Commons**:
  la licencia, el texto, la marca de agua, el tamaño máximo y la calidad del
  JPEG de las fotos compartidas. Página web tiene además la lista de los
  álbumes compartidos.
- **Lugares**: el mapa detallado para descargar; si el mapa y los nombres de
  lugares vienen de internet, desactivado al principio; luego el servicio de
  nombres de lugares, con un botón que vuelve a poner el habitual; si las fotos
  sin posición toman una prestada, y dentro de cuántos minutos.
- **Análisis**: qué casillas aparecen marcadas de entrada en la página
  Importar; cuánto deben parecerse las fotos para ir juntas; la tabla de
  objetivos anamórficos.
- **Recuerdos**: si vuelven las fotos antiguas, de qué tipos, cómo se abre
  un recuerdo, y si la campana avisa de ellos; si un modelo escribe su línea
  pequeña; lo que has ocultado.
- **Scripts**: tus scripts, y su editor; para cada uno, si se ejecuta
  después de cada importación, su tecla y si puede ejecutar otros programas.
- **IA**: qué puede hacer la IA; la dirección de Ollama, sus tres modelos, el
  idioma de los pies de foto, la temperatura, y lo que un asistente de IA
  puede ver y proponer.

### Empezar de cero

**Restablecer la configuración…**, al final de **General**, **nunca borra tus
fotos**. Tus fototecas, con sus álbumes, corazones, palabras clave y nombres, no
se tocan, ni tampoco tu copia de seguridad en línea ni lo que has compartido.

Borra lo que *rangée* guarda en tu equipo: tu configuración, tus mensajes, la
lista de tus fototecas, tus copias de seguridad con sus frases de contraseña, y
tus cuentas con sus claves y contraseñas.

**Exporta primero tus cuentas**, con **Exportar las cuentas…**: la ventana que
pregunta tiene un botón para ello. El archivo contiene tus cuentas y las frases
de contraseña de tus copias de seguridad, y puedes importarlo después. Sin su
frase de contraseña, nadie podrá volver a abrir tu copia de seguridad en línea.

*rangée* pregunta dos veces, y la segunda vez hay que escribir `RESET`. Después
se cierra, y vuelve a abrirse como el primer día.

## Teclado

- Ctrl+L: campo de ubicación.
- Alt+Izquierda, Alt+Derecha: atrás y adelante.
- Ctrl+I: el panel derecho.
- Ctrl+M: los mensajes.
- F11: la foto en toda la pantalla, y vuelta.
- Mayús+F11: reproducir las fotos de la página. Después, Espacio: pausa, o
  continuar. Izquierda, Derecha: foto anterior, siguiente. 1, 2, 3: fotos, fotos
  en movimiento, mosaico. M: la música, o no. Escape: volver a la página.
- Ctrl+Mayús+M: reunir las fotos de la página en un mosaico.
- 0 a 5: estrellas. F1 a F5: etiqueta de color.
- Supr o Retroceso: marcar para la papelera, o quitar la marca.
- P: fotos o no. V: vídeos o no. G: fotos parecidas juntas o separadas. Q:
  calidad en telaraña, en barras o no. F: el filtro. Mayús+F: quitarlo.
- C: comparar. A: analizar. E: versión siguiente de una foto editada.
- Ctrl+D: revelar el archivo RAW de la foto seleccionada.
- F7, F9, F12: los scripts a los que has dado estas teclas.
- Entre las fotos: Izquierda, Derecha: más pequeñas, más grandes. Arriba,
  Abajo: una fila más arriba, más abajo. Re Pág, Av Pág: foto anterior,
  siguiente.
- Una foto abierta: Izquierda, Derecha: foto anterior y siguiente.
- Esc: volver a la lista, o deseleccionar.
- Al comparar: `+`, `-` y `*`.

## Qué funciona y dónde

Hoy *rangée* solo funciona en Linux. Lo que puede hacer depende de cómo esté
instalado.

- **Compilado desde el código fuente o instalado desde el `.deb`**: todo
  lo descrito aquí, siempre que el sistema tenga aquello en lo que se
  apoya cada función: libgphoto2 para los teléfonos y las cámaras, un
  servicio de depósito de claves para compartir, `smartmontools` y `pkexec`
  para los informes de salud completos, darktable para renderizar, los
  complementos de GStreamer para los vídeos.
- **Flatpak**: se inicia y abre una fototeca. No puede importar desde un
  teléfono o una cámara, hacer informes de salud completos, leer una tarjeta de
  memoria entera, mostrar los programas del equipo, ni renderizar con
  darktable. Lo demás aún no se ha probado de esa manera.
- **macOS y Windows**: todavía no hay versión. Está prevista una
  adaptación.

## Lo que aún falta

![Tus fototecas, sus copias y dónde se comparten las fotos](copies.svg)

Esto está previsto y no está hecho:

- Compartir en Wikimedia Commons.

## Tu opinión

Tu opinión cuenta: el código abierto vive de lo que dice la gente que lo
usa. Pero este proyecto se hace gratis y nadie lo financia. Tenlo en cuenta
cuando escribas.

[Escribe tu mensaje en GitHub](https://github.com/benjaminbellamy/rangee/issues/new)

- Todas las ideas son bienvenidas: ninguna es mala.
- Puedes proponer una pull request cuando quieras.
- Los mensajes agresivos se eliminan sin ningún aviso.
- Los mensajes generados por una IA sobre un problema de seguridad se
  ignoran, salvo que traigan una solución completa, verificada por una
  persona.

## Nombres y marcas

*rangée* es un proyecto independiente. No tiene ninguna relación con las
empresas, los proyectos y las marcas que se nombran en su documentación.
Ninguno lo ha hecho, lo paga, lo aprueba ni responde de él. Sus nombres y
marcas pertenecen a sus propietarios, y solo se citan para decir con qué
funciona *rangée*, qué utiliza o en qué se ha probado:

- **Servicios en línea**: [OVHcloud](https://www.ovhcloud.com), [Amazon
  S3](https://aws.amazon.com/s3/), [Immich](https://immich.app),
  [Pixelfed](https://pixelfed.org), [Wikimedia
  Commons](https://commons.wikimedia.org), [Wikidata](https://www.wikidata.org),
  [Wikipedia](https://www.wikipedia.org),
  [WikiPortraits](https://wikiportraits.org),
  [OpenStreetMap](https://www.openstreetmap.org),
  [Nominatim](https://nominatim.org), [Protomaps](https://protomaps.com),
  [GeoNames](https://www.geonames.org), [Unicode](https://home.unicode.org),
  [GitHub](https://github.com), [Creative Commons](https://creativecommons.org).
- **IA**: [Ollama](https://ollama.com), [OpenCode](https://opencode.ai),
  [Model Context Protocol](https://modelcontextprotocol.io),
  [Qwen](https://qwen.ai),
  [Gemma](https://deepmind.google/models/gemma/),
  [Mistral AI](https://mistral.ai), [Prism ML](https://prismml.com),
  [Xiaomi MiMo](https://mimo.xiaomi.com), [Liquid AI](https://www.liquid.ai),
  [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR),
  [OpenCV](https://opencv.org),
  [MediaPipe](https://developers.google.com/edge/mediapipe/solutions/vision/face_landmarker),
  [Open Images](https://storage.googleapis.com/openimages/web/index.html),
  [Google](https://about.google).
- **Programas**: [darktable](https://www.darktable.org),
  [GIMP](https://www.gimp.org), [ExifTool](https://exiftool.org),
  [Lua](https://www.lua.org), [SQLite](https://www.sqlite.org),
  [GNOME](https://www.gnome.org), [GTK](https://www.gtk.org),
  [GStreamer](https://gstreamer.freedesktop.org),
  [Flatpak](https://flatpak.org), [Flathub](https://flathub.org).
- **Ordenadores y cámaras**: [Linux](https://www.kernel.org),
  [Ubuntu](https://ubuntu.com), [Debian](https://www.debian.org),
  [Windows](https://www.microsoft.com/windows),
  [macOS](https://www.apple.com/macos), [NVIDIA](https://www.nvidia.com),
  [AMD](https://www.amd.com), [Fujifilm](https://www.fujifilm.com),
  [Bluetooth](https://www.bluetooth.com).

*rangée* también usa recursos hechos por otras personas. Gracias a sus autores:

- **Tipo de letra**: [Montserrat](https://github.com/JulietaUla/Montserrat),
  para los títulos de los pases de diapositivas, los mosaicos y la nube de
  palabras clave ([SIL Open Font License 1.1](https://openfontlicense.org)).
- **Palabras clave**: las palabras de [Open
  Images](https://storage.googleapis.com/openimages/web/index.html), de Google
  (Apache 2.0 y [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), y
  sus traducciones de [Wikidata](https://www.wikidata.org)
  ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).
- **Modelos que encuentran las caras**:
  [MediaPipe](https://developers.google.com/edge/mediapipe/solutions/vision/face_landmarker),
  de Google, y SFace, de [OpenCV](https://opencv.org) (Apache 2.0).
- **Modelos que leen el texto**: PP-OCRv5, de
  [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) (Apache 2.0).
- **Mapas y nombres de lugares**: © los colaboradores de
  [OpenStreetMap](https://www.openstreetmap.org/copyright)
  ([ODbL](https://opendatacommons.org/licenses/odbl/)), en teselas de
  [Protomaps](https://protomaps.com). La lista de poblaciones es la de
  [GeoNames](https://www.geonames.org) ([CC BY
  4.0](https://creativecommons.org/licenses/by/4.0/)), y algunos nombres de
  países son los del [CLDR de Unicode](https://cldr.unicode.org).
- **Palabras de las frases de contraseña**: la lista inglesa de [BIP
  39](https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki).
