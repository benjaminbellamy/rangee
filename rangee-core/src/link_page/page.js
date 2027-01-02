"use strict";
{
  const EACH = 4000;
  const QUIET_AFTER = 2500;
  const SWIPE = 50;

  const at = (id) => document.getElementById(id);
  const asked = navigator.languages.map((tag) => tag.slice(0, 2).toLowerCase());
  const language = asked.find((tag) => Object.hasOwn(WORDS, tag)) ?? "en";
  const words = WORDS[language];
  document.documentElement.lang = language;

  const photos = [...document.querySelectorAll("main figure > a")].map((link) => ({
    link,
    large: link.href,
    small: link.firstElementChild.src,
    alt: link.firstElementChild.alt,
    said: link.nextElementSibling,
  }));
  for (const { link } of photos) {
    const [width, height] = link.dataset.size.split("x");
    link.parentElement.style.setProperty("--shape", width / height);
  }
  document.querySelector("main").classList.add("shaped");

  // The clock of the camera, whatever the time is where the page is read.
  const times = [...document.querySelectorAll("time")];
  const inWords = new Intl.DateTimeFormat(language, { dateStyle: "long", timeStyle: "short" });
  for (const time of times) time.textContent = inWords.format(new Date(time.dateTime));
  if (times.length) {
    const days = new Intl.DateTimeFormat(language, { dateStyle: "long" });
    const dates = times.map((time) => new Date(time.dateTime)).sort((a, b) => a - b);
    at("when").textContent = days.formatRange(dates[0], dates[dates.length - 1]);
    at("when").hidden = false;
  }

  const viewer = at("viewer");
  const layers = [...viewer.querySelectorAll("img")];
  const save = at("save");
  let shown = -1;
  let playing = false;
  let next;
  let quiet;
  // Whether opening a photo added a step for the Back button to undo.
  let stepped = false;

  const name = (id, text, key) => {
    at(id).ariaLabel = text;
    at(id).title = key ? `${text} (${key})` : text;
  };
  at("total").textContent =
    `${photos.length} ${photos.length === 1 ? words.photo : words.photos}`;
  at("start-word").textContent = words.slideshow;
  at("cookies").textContent = words.cookies;
  at("made").textContent = words.made;
  if (at("map")) {
    at("world").title = words.world;
    at("drawn").textContent = words.drawn;
  }
  name("close", words.close, "Esc");
  name("previous", words.previous, "←");
  name("next", words.next, "→");
  name("full", words.full, "F");
  name("about", words.about, "I");
  if (save) name("save", words.download, "D");
  at("full").hidden = !document.fullscreenEnabled;
  at("start").hidden = false;

  const wake = () => {
    viewer.classList.remove("alone");
    clearTimeout(quiet);
    if (playing) quiet = setTimeout(() => viewer.classList.add("alone"), QUIET_AFTER);
  };

  const wrapped = (index) => (index + photos.length) % photos.length;

  const show = async (index) => {
    clearTimeout(next);
    shown = wrapped(index);
    const mine = shown;
    const photo = photos[mine];
    const [back, front] = layers[0].classList.contains("on") ? [layers[0], layers[1]] : [layers[1], layers[0]];
    // The small picture is there already; the large one takes its place.
    front.src = photo.small;
    front.alt = photo.alt;
    front.classList.add("on");
    back.classList.remove("on");
    at("count").textContent = `${mine + 1} / ${photos.length}`;
    const said = photo.said ? [...photo.said.cloneNode(true).childNodes] : [];
    at("caption").replaceChildren(...said);
    at("about").hidden = !said.length;
    // Once the button is gone, the mouse can no longer leave it.
    if (!said.length) viewer.classList.remove("peeked");
    viewer.querySelector(".bottom").hidden = !said.length;
    if (save) {
      save.href = photo.large;
      save.download = `${document.title} ${mine + 1}.jpg`;
    }
    history.replaceState(null, "", `#${mine + 1}`);

    const large = new Image();
    large.src = photo.large;
    // One that does not come leaves the small one in place.
    await large.decode().catch(() => {});
    if (shown !== mine) return;
    if (large.naturalWidth) front.src = photo.large;
    new Image().src = photos[wrapped(mine + 1)].large;
    if (playing) {
      clearTimeout(next);
      next = setTimeout(() => show(mine + 1), EACH);
    }
  };

  const play = (on) => {
    playing = on;
    clearTimeout(next);
    if (on) next = setTimeout(() => show(shown + 1), EACH);
    at("play-icon").toggleAttribute("hidden", on);
    at("pause-icon").toggleAttribute("hidden", !on);
    name("play", on ? words.pause : words.play, "Space");
    wake();
  };

  // Stays for the next photos, until it is asked for no more.
  const tell = () => {
    const told = viewer.classList.toggle("told");
    at("about").ariaPressed = told;
    if (!told) viewer.classList.remove("peeked");
  };

  const open = (index, step) => {
    if (!viewer.open) play(false);
    stepped = step;
    if (step) history.pushState(null, "", `#${index + 1}`);
    if (!viewer.open) viewer.showModal();
    show(index);
    wake();
  };

  const shut = () => {
    if (!viewer.open) return;
    play(false);
    const { link } = photos[shown];
    shown = -1;
    for (const layer of layers) layer.classList.remove("on");
    if (document.fullscreenElement) document.exitFullscreen();
    viewer.close();
    link.focus({ preventScroll: true });
    link.scrollIntoView({ block: "nearest" });
  };

  const close = () => {
    if (stepped) history.back();
    else history.replaceState(null, "", location.pathname + location.search);
    shut();
  };

  const full = () => {
    if (document.fullscreenElement) document.exitFullscreen();
    else if (document.fullscreenEnabled) viewer.requestFullscreen();
  };

  const named = () => {
    const number = Number(location.hash.slice(1));
    return Number.isInteger(number) && number >= 1 && number <= photos.length ? number - 1 : -1;
  };

  photos.forEach(({ link }, index) => {
    link.addEventListener("click", (event) => {
      if (event.ctrlKey || event.metaKey || event.shiftKey) return;
      event.preventDefault();
      open(index, true);
    });
  });
  at("start").addEventListener("click", () => {
    open(0, true);
    play(true);
  });
  at("close").addEventListener("click", close);
  at("previous").addEventListener("click", () => show(shown - 1));
  at("next").addEventListener("click", () => show(shown + 1));
  at("play").addEventListener("click", () => play(!playing));
  at("full").addEventListener("click", full);
  at("about").addEventListener("click", tell);
  at("about").addEventListener("pointerenter", (event) => {
    if (event.pointerType === "mouse") viewer.classList.add("peeked");
  });
  at("about").addEventListener("pointerleave", () => viewer.classList.remove("peeked"));
  viewer.addEventListener("cancel", (event) => {
    event.preventDefault();
    close();
  });
  addEventListener("popstate", () => {
    const index = named();
    if (index < 0) shut();
    else open(index, false);
  });

  // All the photos in one ZIP file, made here: made beforehand, it would
  // take as much room again on the website. JPEG files do not get smaller:
  // they are stored as they are.
  const CRCS = Uint32Array.from({ length: 256 }, (_, crc) => {
    for (let bit = 0; bit < 8; bit++) crc = crc & 1 ? 0xedb88320 ^ (crc >>> 1) : crc >>> 1;
    return crc;
  });
  const crcOf = (bytes) => {
    let crc = -1;
    for (const byte of bytes) crc = CRCS[(crc ^ byte) & 255] ^ (crc >>> 8);
    return ~crc >>> 0;
  };
  // Little-endian numbers, each with how many bytes it takes.
  const packed = (...fields) =>
    Uint8Array.from(
      fields.flatMap(([size, value]) =>
        Array.from({ length: size }, (_, at) => Math.floor(value / 256 ** at) & 255),
      ),
    );
  const clean = (title) => title.replace(/[\\/:*?"<>|\p{Cc}]/gu, "_").replace(/^\.+/, "").trim() || "photos";

  const zipped = async (each) => {
    const now = new Date();
    const time = (now.getHours() << 11) | (now.getMinutes() << 5) | (now.getSeconds() >> 1);
    const day = ((now.getFullYear() - 1980) << 9) | ((now.getMonth() + 1) << 5) | now.getDate();
    const digits = String(photos.length).length;
    const [files, index] = [[], []];
    let [at, indexed] = [0, 0];
    for (const [place, { large }] of photos.entries()) {
      each(place);
      const answer = await fetch(large);
      if (!answer.ok) throw new Error(`${large}: ${answer.status}`);
      const body = await answer.blob();
      const crc = crcOf(new Uint8Array(await body.arrayBuffer()));
      const called = `${clean(document.title)} ${String(place + 1).padStart(digits, "0")}.jpg`;
      const name = new TextEncoder().encode(called);
      // Version 2.0, a name in UTF-8, stored; then what the file is.
      const said = [[2, 20], [2, 0x800], [2, 0], [2, time], [2, day], [4, crc]];
      said.push([4, body.size], [4, body.size], [2, name.length], [2, 0]);
      files.push(packed([4, 0x04034b50], ...said), name, body);
      index.push(packed([4, 0x02014b50], [2, 20], ...said, [2, 0], [2, 0], [2, 0], [4, 0], [4, at]), name);
      at += 30 + name.length + body.size;
      indexed += 46 + name.length;
      if (at > 0xffffffff) throw new Error("too large for a ZIP file");
    }
    const count = photos.length;
    const end = packed([4, 0x06054b50], [2, 0], [2, 0], [2, count], [2, count], [4, indexed], [4, at], [2, 0]);
    return new Blob([...files, ...index, end], { type: "application/zip" });
  };

  const all = at("all");
  if (all) {
    all.hidden = false;
    at("all-word").textContent = words.all;
    all.addEventListener("click", async () => {
      all.disabled = true;
      try {
        const zip = await zipped((place) => {
          at("all-word").textContent = `${words.preparing} ${place + 1} / ${photos.length}`;
        });
        const link = document.createElement("a");
        link.href = URL.createObjectURL(zip);
        link.download = `${clean(document.title)}.zip`;
        link.click();
        // The browser may still be reading it.
        setTimeout(() => URL.revokeObjectURL(link.href), 60000);
        at("all-word").textContent = words.all;
      } catch (error) {
        console.error(error);
        at("all-word").textContent = words.failed;
      }
      all.disabled = false;
    });
  }

  const keys = {
    ArrowLeft: () => show(shown - 1),
    ArrowRight: () => show(shown + 1),
    Home: () => show(0),
    End: () => show(photos.length - 1),
    " ": () => play(!playing),
    f: full,
    i: () => at("about").hidden || tell(),
    d: () => save?.click(),
  };
  viewer.addEventListener("keydown", (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const act = keys[event.key.length === 1 ? event.key.toLowerCase() : event.key];
    if (!act) return;
    event.preventDefault();
    act();
    wake();
  });

  let from;
  viewer.addEventListener("pointermove", wake);
  viewer.addEventListener("pointerdown", (event) => {
    wake();
    from = event.isPrimary && event.pointerType !== "mouse" ? event : undefined;
  });
  viewer.addEventListener("pointerup", (event) => {
    // On a photo made larger with two fingers, one finger moves it.
    if (!from || visualViewport.scale > 1.01) return;
    const [across, down] = [event.clientX - from.clientX, event.clientY - from.clientY];
    from = undefined;
    if (Math.abs(across) > SWIPE && Math.abs(across) > 2 * Math.abs(down)) {
      show(shown + (across < 0 ? 1 : -1));
    }
  });

  if (named() >= 0) open(named(), false);
}
