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
  name("close", words.close, "Esc");
  name("previous", words.previous, "←");
  name("next", words.next, "→");
  name("full", words.full, "F");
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
  viewer.addEventListener("cancel", (event) => {
    event.preventDefault();
    close();
  });
  addEventListener("popstate", () => {
    const index = named();
    if (index < 0) shut();
    else open(index, false);
  });

  const keys = {
    ArrowLeft: () => show(shown - 1),
    ArrowRight: () => show(shown + 1),
    Home: () => show(0),
    End: () => show(photos.length - 1),
    " ": () => play(!playing),
    f: full,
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
