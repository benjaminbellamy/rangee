# Herramientas de IA para *rangée*

*rangée* puede trabajar con programas de IA hechos por otros. Este documento
explica cómo instalarlos y configurarlos. Lo que *rangée* hace con ellos se
explica en [el manual](rangee.md#elegir-qué-hace-la-ia).

![La mascota de rangée](../../bowerbird.svg)

## Índice

- [Lo que necesitas](#lo-que-necesitas)
- [Instalar Ollama](#instalar-ollama)
- [Elegir un modelo](#elegir-un-modelo)
- [Configurar MCP](#configurar-mcp)
- [OpenCode con Ollama](#opencode-con-ollama)

## Lo que necesitas

- **Para reconocer las caras y leer el texto de las fotos**: nada. Forma parte
  de *rangée*.
- **Para las palabras clave, los pies de foto, las publicaciones, las frases en
  la barra de direcciones y la ayuda con los scripts**:
  [Ollama](#instalar-ollama) y [un modelo](#elegir-un-modelo).
- **Para hablar de tus fotos con un asistente de IA**: un asistente que conozca
  [MCP](#configurar-mcp). Puede ser [OpenCode con
  Ollama](#opencode-con-ollama): así todo se queda en tu equipo.

Nada de esto hace falta para importar, ordenar, compartir y respaldar tus
fotos. Los comandos de abajo son para Linux. Escríbelos en un terminal. Vienen
de la documentación de [Ollama](https://docs.ollama.com/linux) y de
[OpenCode](https://opencode.ai/docs/), a 1 de enero de 2027: si alguno ya no
funciona, mira allí.

## Instalar Ollama

[Ollama](https://ollama.com) ejecuta modelos en tu equipo. Es gratuito y no
necesita cuenta.

Lo más fácil es **Primeros pasos** en *rangée*, en el menú de arriba a la
derecha: su botón descarga el instalador oficial y lo ejecuta, y el sistema te
pide la contraseña. Si tu ordenador tiene una tarjeta gráfica NVIDIA sin su
controlador, el instalador añade también el controlador.

La versión Flatpak, y *rangée* en un Mac, no pueden instalarlo por ti. En ese
caso, o si prefieres un terminal, sigue lo que hay a continuación.

Esta línea descarga su instalador y lo ejecuta:

```
curl -fsSL https://ollama.com/install.sh | sh
```

Después comprueba que está ahí. Esto debe mostrar su versión:

```
ollama -v
```

Si dice que no puede conectarse a Ollama, inícialo:

```
sudo systemctl start ollama
```

- **Para actualizarlo**, escribe de nuevo la primera línea.
- **Para quitarlo**, sigue [su
  documentación](https://docs.ollama.com/linux#uninstall).

## Elegir un modelo

Se pueden elegir tres modelos de Ollama: uno mira las fotos, otro escribe los
textos y otro es para los scripts. Al principio, los dos primeros son
[`qwen3.5:4b`](https://huggingface.co/Qwen/Qwen3.5-4B), y los scripts usan el
que escribe los textos hasta que elijas otro. Cuando uno no está instalado, la
configuración muestra el comando que hay que escribir.

**Primeros pasos** muestra ocho modelos que hemos medido, cada uno con un botón
para descargarlo. Pulsa “Usar este modelo” para que uno haga los tres trabajos.
En la configuración, en IA, puedes elegir otros.

Lo que cada trabajo pide a un modelo, y los modelos entre los que elegir:

![Qué modelo de Ollama para qué trabajo](models.svg)

El modelo que cometió menos errores va primero. Si dos están más o menos
igualados, va primero el más rápido.

Las capacidades son las que muestra la página de un modelo en
[Ollama](https://ollama.com/search): «vision», «tools». Para mirar las fotos,
la configuración solo ofrece modelos que tienen visión.

- **Un solo modelo para todo:** `qwen3.5:4b`. Lo hizo más o menos tan bien como
  [`qwen3.5:9b`](https://huggingface.co/Qwen/Qwen3.5-9B), que es más grande,
  pero más rápido y con menos memoria.
- **La memoria:** para ser rápido, un modelo debe caber en la tarjeta gráfica.
  La primera tabla de abajo dice cuánta necesita cada uno, desde las fotos hasta
  un asistente.

### Ocho modelos probados

El 1 de enero de 2027, ocho modelos hicieron todo el trabajo que *rangée* puede
pedirles, en un portátil. **No es una comparativa completa:** solo sirve para
dar una idea. Salen modelos nuevos muy a menudo, así que probablemente ya está
anticuada.

![Lo que saben hacer los modelos: autor, tamaño, memoria, capacidades, idiomas y licencia](abilities.svg)

![Los resultados de los modelos: velocidad, energía, errores y memoria, el mejor de cada fila en verde](results.svg)

- **Menos errores con las fotos:** `qwen3.5:9b`,
  [`qwen3-vl:4b-instruct`](https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct) y
  `qwen3.5:4b`. El segundo es el que más cosas encuentra, pero a menudo responde
  otra cosa si se le pregunta de nuevo.
- **El más rápido:** [`lfm3-vl:2b`](https://huggingface.co/LiquidAI/LFM3-VL-2B),
  solo para el inglés. Escribe mal los demás idiomas, y falla con la barra de
  direcciones y los scripts.
- **Las mejores traducciones:**
  [`ministral-3:8b`](https://huggingface.co/mistralai/Ministral-3-8B-Instruct-2512),
  y después
  [`gemma4:e4b-it-qat`](https://huggingface.co/google/gemma-4-E4B-it-qat-q4_0-gguf).
  Los dos cometen más errores con las fotos.
- **Muy comprimido:**
  [`bonsai-2:9b`](https://huggingface.co/prism-ml/Ternary-Bonsai-2-9B-gguf)
  necesita poca memoria y se le dan bien los scripts, pero no las traducciones.
- **El asistente:**
  [`mimo-v2.6:9b`](https://huggingface.co/XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B)
  dio más respuestas correctas, pero es el más lento.
- **El equipo:** un portátil con un procesador AMD Ryzen AI 7 350, 32 GB de
  memoria y una tarjeta gráfica pequeña, una NVIDIA GeForce RTX 5050 de 8 GB.
  La energía es solo la de la tarjeta gráfica. Los modelos demasiado grandes
  para una tarjeta así no se han probado.
- **El modo de energía:** era «equilibrado». En el modo «rendimiento», las mismas
  respuestas llegan más o menos el doble de rápido, con entre un 6 y un 22 % más
  de energía.
- **La memoria del equipo:** además de la tarjeta gráfica, Ollama ocupó hasta
  10 GB después de muchas preguntas.

[Todos los resultados, los errores y cómo se midió, en
inglés](https://github.com/benjaminbellamy/rangee/blob/main/docs/benchmark.md)

### Instalar un modelo

Esto descarga `qwen3.5:4b`, que se propone hasta que elijas otro:

```
ollama pull qwen3.5:4b
```

Después, en **Configuración**, **IA**, pulsa el botón que está junto a la
dirección de Ollama: la lista de modelos se lee de nuevo. Elige allí el tuyo.

Estas dos muestran los modelos que tienes, y quitan uno:

```
ollama ls
ollama rm qwen3.5:4b
```

**¿Va lento?** Escribe esto mientras el modelo trabaja:

```
ollama ps
```

«100% GPU» significa que el modelo está entero en la tarjeta gráfica: no puede
ir más rápido. Si no, es demasiado grande para ella: elige uno más pequeño.

### Los idiomas que escribe

Los pies de foto pueden estar en 15 idiomas: inglés, francés, alemán,
español, italiano, neerlandés, catalán, chino, indonesio, japonés,
portugués, ruso, sueco, tailandés y vietnamita. Dos modelos se probaron
en 36 idiomas, y estos son los que escriben bastante bien. Aun así cometen
errores: lee lo que escriben. Las publicaciones pueden estar en los mismos
idiomas. Los hashtags solo se traducen a los seis primeros, y en los demás
están en inglés.

### La temperatura

La **temperatura** dice con cuánta libertad elige el modelo sus palabras
cuando pides otro texto. Más baja: textos prudentes y sencillos, que se
parecen cada vez; a 0, siempre el mismo. Más alta: textos más variados y
sorprendentes, pero con más errores y más cosas que no son ciertas. 1 es un
buen comienzo.

### Ollama en otro equipo

Si otro de tus equipos es más rápido, instala Ollama en él y escribe su
dirección en **Configuración**, **IA**. Entonces se envían a ese equipo copias
pequeñas de tus fotos. Al principio, Ollama solo responde al equipo en el que
funciona: [su documentación](https://docs.ollama.com/faq) explica cómo abrirlo
a tu red.

## Configurar MCP

Un asistente de IA es un programa tuyo, con el que hablas. Puede mirar en
*rangée* para responderte: «enséñame mis mejores fotos del verano pasado».
Tiene que conocer MCP, el lenguaje común entre los asistentes y los demás
programas.

**MCP está desactivado por defecto.** Primero tienes que activarlo, en
**Configuración**, **IA**: hasta entonces, ningún asistente ve nada.

![Cómo trabaja tu asistente de IA con rangée, por MCP](mcp.svg)

**Piensa adónde van tus fotos.** Muchos asistentes funcionan en los equipos
de una empresa, no en el tuyo. Lo que *rangée* muestra al tuyo se envía
entonces allí. Por eso eliges lo que ve.

### Permitirle mirar

1. En **Configuración**, **IA**, activa **Permitir que un asistente de IA
   mire tus fotos (MCP)**.
2. Elige qué más puede ver. Estas cuatro cosas están desactivadas al
   principio: quién sale en las fotos, dónde se hicieron, el texto leído en
   ellas y las fotos mismas, en copias pequeñas.
3. Pulsa **Copiar** junto a las líneas que se muestran allí y pégalas en la
   configuración de tu asistente, donde enumera sus servidores MCP. Su
   propia documentación dice dónde está.
4. Reinicia tu asistente.

Las líneas son como estas. Copia las de tu *rangée*: la ruta del programa
puede ser distinta.

```
{
  "mcpServers": {
    "rangee": {
      "command": "/usr/bin/rangee",
      "args": ["--mcp"]
    }
  }
}
```

Tu asistente tiene que ser un programa en tu equipo que pueda iniciar
servidores MCP. Una página web por sí sola no puede llegar a *rangée*.

El asistente inicia entonces *rangée* por sí solo, sin ventana. Nada escucha en
la red. Mira tu fototeca de importación, que tiene que estar conectada.

Siempre ve tus álbumes, fechas, corazones, etiquetas, títulos, pies de foto,
palabras clave, cámaras y objetivos. Si has escrito un nombre o un lugar en
un título, también lo ve.

### Permitirle proponer cambios

El interruptor **Permitirle proponer cambios** también está desactivado al
principio. El asistente puede entonces proponer corazones, etiquetas,
títulos, pies de foto, palabras clave, otro álbum o una marca para la
papelera.

- *rangée* tiene que estar abierto. Te muestra la lista de los cambios cada
  vez, y tú aceptas o no. Antes no se escribe nada.
- **Deshacer** los quita, como con un script.
- Nunca elimina una foto ni la mueve a la papelera: eso solo lo haces tú.

### Qué preguntarle

Habla como siempre. Por ejemplo:

- «¿Qué álbumes tengo del año pasado?»
- «Busca mis fotos con cinco corazones hechas en julio».
- «¿Qué fotos hice con mi objetivo de 23 mm?»
- «¿Dónde hice fotos en Italia?» Tiene que poder ver los lugares.
- «Pon un título a cada foto de este álbum». Tiene que poder proponer
  cambios, y lo hace mejor si ve las fotos mismas.

### Si no funciona

- **No conoce *rangée*.** Revisa las líneas y reinicia el asistente.
- **Dice que no tiene permiso.** Activa lo que le falta en
  **Configuración**, **IA**.
- **Dice que la fototeca no está conectada.** Conecta tu fototeca de
  importación.
- **No puede proponer cambios.** Abre *rangée*: es allí donde aceptas.

**Desactivar toda la IA** también le cierra la puerta al asistente.

## OpenCode con Ollama

[OpenCode](https://opencode.ai) es un asistente gratuito que funciona en un
terminal y conoce MCP. Con un modelo de [Ollama](https://ollama.com) en tu
equipo, nada sobre tus fotos sale de él. Ollama solo no basta: no conoce
MCP.

### Instalar OpenCode

Esta línea descarga su instalador y lo ejecuta:

```
curl -fsSL https://opencode.ai/v2/install | bash
```

Abre un terminal nuevo y comprueba que está ahí. Esto debe mostrar su versión:

```
opencode --version
```

El ejemplo de abajo se probó con la versión 1.14. La versión 2, que es la que
se instala ahora, lee los mismos archivos según su documentación. Aquí no se ha
probado.

- **Para quitarlo**, escribe `opencode uninstall`.

### Configurar OpenCode

Primero [instala Ollama](#instalar-ollama) y [activa MCP](#configurar-mcp) en
*rangée*. Después crea una carpeta vacía, por ejemplo **photo-chat**, con dos
archivos dentro.

El primer archivo se llama **Modelfile**. OpenCode necesita un modelo que
recuerde mucho a la vez, y Ollama a menudo le da muy poco espacio:

```
FROM qwen3.5:9b
PARAMETER num_ctx 32000
```

El segundo archivo se llama **opencode.json**. Sustituye la ruta de *rangée*
por la que muestra en **Configuración**, **IA**. La línea que empieza por
"permission" impide que OpenCode inicie programas y cambie archivos:

```
{
  "$schema": "https://opencode.ai/config.json",
  "model": "ollama/photos",
  "enabled_providers": ["ollama"],
  "provider": {
    "ollama": {
      "npm": "@ai-sdk/openai-compatible",
      "name": "Ollama",
      "options": { "baseURL": "http://localhost:11434/v1" },
      "models": {
        "photos": {
          "limit": { "context": 32000, "output": 8000 },
          "options": { "reasoningEffort": "none" }
        }
      }
    }
  },
  "agent": { "title": { "disable": true } },
  "permission": { "bash": "deny", "edit": "deny", "webfetch": "deny" },
  "mcp": {
    "rangee": {
      "type": "local",
      "command": ["/usr/bin/rangee", "--mcp"]
    }
  }
}
```

La línea con "reasoningEffort" y la que empieza por "agent" evitan que el
modelo piense durante minutos antes de responder.

Abre un terminal en esa carpeta y escribe esto una sola vez. Descarga el
modelo, varios gigabytes, y crea el tuyo, llamado photos:

```
ollama pull qwen3.5:9b
ollama create photos -f Modelfile
```

Después, cada vez, con tu fototeca de importación conectada:

```
opencode mcp list
opencode
```

La primera línea tiene que decir que rangee está conectado («connected»). La
segunda abre OpenCode: haz allí tu pregunta. *rangée* solo tiene que estar
abierto para los cambios que dejes proponer al asistente.

- **Es muy lento.** Quizá el modelo sea demasiado grande para tu tarjeta
  gráfica. En el primer archivo, escribe qwen3.5:4b en lugar de qwen3.5:9b y
  vuelve a escribir la línea con "create". Este modelo más pequeño es más
  rápido, pero se equivoca más: comprueba sus respuestas.
- **Responde sin mirar tus fotos.** Nombra *rangée* en tu pregunta: «Con
  *rangée*, ¿qué álbumes tengo del año pasado?»
