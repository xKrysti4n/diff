// Patyna Valley shares the desktop's clock, but the visitor can pick another sky.
(() => {
  const hero = document.querySelector(".hero");
  const landscape = hero.querySelector(".landscape");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const narrow = matchMedia("(max-width: 700px)");
  const motion = hero.querySelector("#motion");
  const view = hero.querySelector("#view");
  const wallpaper = hero.querySelector("#wallpaper");
  const time = hero.querySelector("#time");
  const skies = ["morning", "sunset", "night"];
  let paused = reduced.matches;
  let current = 1;
  let manual = false;

  function setIcon(button, icon, title) {
    button.querySelector("use").setAttribute("href", "#" + icon);
    button.title = title;
    button.setAttribute("aria-label", title);
  }

  async function changeSky(index) {
    current = (index + skies.length) % skies.length;
    const name = skies[current];
    if (hero.dataset.sky === name) return;
    if (name !== "sunset" || hero.dataset.sky) {
      const next = new Image();
      next.alt = "";
      next.className = "vista";
      next.src = "./img/" + name + ".webp";
      try {
        await next.decode();
      } catch {
        if (skies[current] === name) current = skies.indexOf(hero.dataset.sky || "sunset");
        return;
      }
      if (skies[current] !== name) return;
      const previous = landscape.querySelector(".vista");
      previous.before(next);
      if (paused) previous.remove();
      else {
        const fade = previous.animate({ opacity: [1, 0] }, { duration: 600, fill: "forwards" });
        fade.onfinish = () => previous.remove();
      }
    }
    hero.dataset.sky = name;
    wallpaper.href = "./img/" + name + ".webp";
    wallpaper.download = "diff-" + name + ".webp";
    time.querySelector("use").setAttribute("href", "#" + name);
    time.querySelector("span").textContent = name[0].toUpperCase() + name.slice(1);
  }

  function localSky() {
    const hour = new Date().getHours();
    if (!manual) changeSky(hour < 5 || hour >= 21 ? 2 : hour < 11 ? 0 : 1);
  }
  for (const id of ["prev", "next-time", "time"]) {
    document.getElementById(id).addEventListener("click", () => {
      manual = true;
      changeSky(current + (id === "prev" ? -1 : 1));
    });
  }

  function scenery(enabled) {
    hero.classList.toggle("scenery", enabled);
    wallpaper.hidden = !enabled;
    setIcon(view, enabled ? "close" : "expand", enabled ? "Show page" : "View scenery");
    if (enabled) window.scrollTo({ top: 0, behavior: "instant" });
  }
  view.addEventListener("click", () => scenery(!hero.classList.contains("scenery")));
  window.addEventListener("keydown", event => {
    if (event.key === "Escape" && hero.classList.contains("scenery")) scenery(false);
  });

  // Match the gallery screenshot's header strip as the window comes into view.
  // Never intercept scrolling or pin the page. Only the artwork moves.
  const screen = document.querySelector("#screenshot");
  let queued = false;
  let finished = false;
  function fit() {
    queued = false;
    const y = Math.max(0, window.scrollY);
    if (y > 8 && hero.classList.contains("scenery")) scenery(false);
    hero.classList.toggle("departing", !paused && !narrow.matches && y > 115);
    if (paused || narrow.matches || y === 0) {
      finished = false;
      landscape.removeAttribute("style");
      return;
    }
    const progress = Math.min(1, y / (hero.offsetHeight * 0.9));
    if (finished && progress === 1) return;
    finished = progress === 1;
    const rect = screen.getBoundingClientRect();
    const travel = Math.min(1, progress / 0.92);
    const t = travel * travel * (2 - travel);
    const scale = 1 - t * (1 - rect.width / hero.offsetWidth);
    const targetHeight = rect.width * 0.115;
    const center = (rect.top + y) + rect.width * 0.096;
    const h = hero.offsetHeight;
    const cut = Math.max(0, (h - (h * (1 - t) + targetHeight * t) / scale) / 2);
    const top = t * (center - targetHeight / 2) - cut * scale;
    landscape.style.transform = "translate(" + rect.left * t + "px," + top + "px) scale(" + scale + ")";
    landscape.style.clipPath = "inset(" + cut + "px 0 round " + 14 * Math.sin(Math.PI * t) + "px)";
    landscape.style.opacity = Math.min(1, (1 - progress) * 6);
  }
  function queueFit() {
    if (queued) return;
    queued = true;
    requestAnimationFrame(fit);
  }
  window.addEventListener("scroll", queueFit, { passive: true });

  // Only transient pixels need repainting. The full-resolution scene stays static.
  const canvas = hero.querySelector("canvas");
  const ctx = canvas.getContext("2d");
  const motes = Array.from({ length: 60 }, () => ({
    x: Math.random(), y: 0.33 + Math.random() * 0.67,
    phase: Math.random() * Math.PI * 2, speed: 0.3 + Math.random() * 0.7,
  }));
  const sparks = [];
  // Every third burst draws a tiny "GG" out of the same pixels as the fireflies.
  const glyph = ["11111", "10000", "10111", "10001", "11111"];
  let bursts = 0;
  let greeting;
  let tick = 0;
  let timer;
  let visible = true;
  function resize() {
    canvas.width = Math.round(hero.offsetWidth / 2);
    canvas.height = Math.round(hero.offsetHeight / 2);
    queueFit();
  }
  new ResizeObserver(resize).observe(hero);
  new ResizeObserver(queueFit).observe(screen);

  function light(x, y, alpha, color) {
    x = Math.round(x);
    y = Math.round(y);
    ctx.fillStyle = color;
    ctx.globalAlpha = alpha * 0.12;
    ctx.fillRect(x - 2, y - 2, 6, 6);
    ctx.globalAlpha = alpha;
    ctx.fillRect(x, y, 2, 2);
  }

  // A short, irregular flock crosses the sun. At night a single meteor
  // follows the same part of the sky. All positions are in half-size pixels.
  function skyEvent(w, h) {
    const mobile = narrow.matches && !hero.classList.contains("scenery");
    const skyHeight = mobile ? h * 0.58 : h;
    if (current === 2) {
      const t = (tick + 10) % 14;
      if (t > 1.4) return;
      for (let i = 0; i < 26; i++) {
        const x = w * 0.79 - t * 108 + i * 2;
        const y = skyHeight * 0.09 + t * 54 - i;
        light(x, y, Math.sin(Math.PI * t / 1.4) * (1 - i / 26), "#b0ffed");
      }
      return;
    }
    const t = (tick % 23) / 11;
    if (t > 1) return;
    ctx.fillStyle = "#06232c";
    ctx.globalAlpha = Math.min(0.9, t * 6, (1 - t) * 6);
    for (let i = 0; i < 5; i++) {
      const x = Math.round(w * ((mobile ? 0.24 : 0.47) + t * 0.3) - i * 7);
      const y = Math.round(skyHeight * (0.32 - t * 0.13) + Math.sin(i * 5 + t * 6) * 7 + i * 2);
      const wing = Math.round(Math.sin(i * 2 + tick * 8));
      ctx.fillRect(x, y, 2, 1);
      ctx.fillRect(x - 2, y + wing, 2, 1);
      ctx.fillRect(x + 2, y + wing, 2, 1);
    }
  }

  function frame() {
    tick += 0.05;
    const w = canvas.width, h = canvas.height;
    const color = current === 0 ? "#ffc4d8" : current === 1 ? "#ffed92" : "#7fffc1";
    ctx.clearRect(0, 0, w, h);
    skyEvent(w, h);
    for (const mote of motes) {
      const t = mote.phase + tick * mote.speed;
      const x = mote.x * w + Math.sin(t) * 11;
      const y = mote.y * h * (narrow.matches && !hero.classList.contains("scenery") ? 0.52 : 1) + Math.cos(t * 0.8) * 9;
      light(x, y, Math.max(0, Math.sin(2 * t)) * 0.85, color);
    }
    for (let i = sparks.length - 1; i >= 0; i--) {
      const s = sparks[i];
      s.y += s.dy;
      s.x += s.dx;
      s.dy += 0.13;
      s.life -= 0.034;
      if (s.life <= 0) sparks.splice(i, 1);
      else light(s.x, s.y, s.life, i % 2 ? color : "#e4fff2");
    }
    if (greeting) {
      const age = tick - greeting.start;
      const alpha = Math.min(1, (2 - age) * 2);
      if (alpha <= 0) greeting = null;
      else {
        glyph.forEach((row, y) => {
          for (let x = 0; x < row.length; x++) {
            if (row[x] === "0") continue;
            const left = greeting.x + (x - 5) * 3;
            const top = greeting.y + y * 3 - age * 10;
            light(left, top, alpha, "#76ffc0");
            light(left + 18, top, alpha, "#76ffc0");
          }
        });
      }
    }
  }

  hero.addEventListener("pointerdown", event => {
    if (paused || event.target.closest("a, button, header, .intro, .controls")) return;
    const rect = canvas.getBoundingClientRect();
    const x = (event.clientX - rect.left) / 2;
    const y = (event.clientY - rect.top) / 2;
    if (++bursts % 3 === 0) {
      greeting = { x: Math.max(19, Math.min(canvas.width - 19, x)), y: Math.max(40, y - 16), start: tick };
    }
    for (let i = 0; i < 20; i++) {
      sparks.push({
        x, y,
        dx: Math.random() * 5 - 2.5, dy: -Math.random() * 4, life: 1,
      });
    }
  });
  function animate() {
    clearInterval(timer);
    if (ctx && !paused && visible && !document.hidden) timer = setInterval(frame, 50);
    else ctx?.clearRect(0, 0, canvas.width, canvas.height);
  }
  function setPaused(value) {
    paused = value;
    document.documentElement.classList.toggle("paused", paused);
    setIcon(motion, paused ? "play" : "pause", paused ? "Play animation" : "Pause animation");
    animate();
    queueFit();
  }
  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting;
    animate();
  }).observe(hero);
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) localSky();
    animate();
  });
  motion.addEventListener("click", () => setPaused(!paused));
  reduced.addEventListener("change", () => setPaused(reduced.matches));
  localSky();
  setInterval(localSky, 60000);
  setPaused(paused);
  hero.querySelector(".controls").hidden = false;
})();
