(() => {
  const $ = selector => document.querySelector(selector);
  const all = selector => Array.from(document.querySelectorAll(selector));
  const press = (button, active) => button.setAttribute("aria-pressed", active);

  function switcher(buttons, onSelect) {
    for (const button of buttons) {
      button.addEventListener("click", () => {
        buttons.forEach(other => press(other, other === button));
        onSelect(button);
      });
    }
  }

  function menu(open) {
    $("#menu").setAttribute("aria-expanded", open);
    $("#navigation").classList.toggle("open", open);
    if (open) $("#navigation a").focus();
  }
  $("#menu").onclick = () => menu(!$("#navigation").classList.contains("open"));
  document.addEventListener("focusin", event => {
    if (!event.target.closest("#navigation, #menu")) menu(false);
  });
  document.addEventListener("click", event => {
    if (!event.target.closest("#menu")) menu(false);
  });
  document.addEventListener("keydown", event => {
    if (event.key === "Escape" && $("#navigation").classList.contains("open")) {
      menu(false);
      $("#menu").focus();
    }
  });

  const screenshot = $("#screenshot");
  const zoom = $("#zoom");
  const captions = {
    draft: $("#screenshot img").alt,
    tierlist: "Champion tier list with roles and pick rates",
    champion: "Ahri’s runes, items and skill order",
    augments: "ARAM Mayhem augments ranked by tier",
  };
  switcher(all("[data-screen]"), button => {
    const name = button.dataset.screen;
    const image = $("#screenshot img");
    image.src = screenshot.href = "./img/" + name + ".webp";
    image.alt = captions[name];
    image.height = name === "draft" ? 994 : 860;
  });
  screenshot.onclick = event => {
    if (event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    $("#zoom img").src = screenshot.href;
    $("#zoom img").alt = $("#screenshot img").alt;
    zoom.showModal();
    zoom.scrollTo(0, 0);
  };
  zoom.onclick = event => {
    if (event.target === zoom || event.target.matches("img")) zoom.close();
  };

  // Illustrative snapshots only. No League access or client writes from the web.
  const picks = [
    { name: "Ahri", win: 54.3, physical: 56, magic: 37, rune: "Electrocute", spells: "Flash + Ignite", items: "Malignance → Shadowflame" },
    { name: "Annie", win: 53.6, physical: 55, magic: 39, rune: "Electrocute", spells: "Flash + Ignite", items: "Malignance → Stormsurge" },
    { name: "Ekko", win: 52.8, physical: 57, magic: 36, rune: "Hail of Blades", spells: "Flash + Ignite", items: "Hextech Rocketbelt → Lich Bane" },
    { name: "Yone", win: 48.6, physical: 74, magic: 19, rune: "Lethal Tempo", spells: "Flash + Teleport", items: "Blade of the Ruined King → Immortal Shieldbow" },
    { name: "Yasuo", win: 45.9, physical: 86, magic: 8, rune: "Lethal Tempo", spells: "Flash + Ignite", items: "Blade of the Ruined King → Infinity Edge" },
  ];
  const sync = $("#sync");
  function pickChampion(index) {
    const { name, win, physical, magic, rune, spells, items } = picks[index];
    $("#pick").textContent = name;
    $("#estimate").textContent = win + "% win estimate";
    $(".bar i").style.width = physical + "%";
    $(".bar i + i").style.width = magic + "%";
    const labels = all(".legend span");
    labels[0].textContent = physical + "% physical";
    labels[1].textContent = magic + "% magic";
    labels[2].textContent = 100 - physical - magic + "% true";
    $("#build").replaceChildren(rune + " · " + spells, document.createElement("br"), items);
    sync.textContent = "Simulate sync";
    sync.onclick = () => {
      sync.textContent = "✓ " + name + " loadout synced in demo";
    };
  }
  const buttons = picks.map(({ name }) => {
    const button = document.createElement("button");
    const icon = new Image();
    icon.src = "./img/champ-" + name.toLowerCase() + ".png";
    icon.alt = "";
    button.append(icon, name);
    $("#picks").append(button);
    return button;
  });
  switcher(buttons, button => pickChampion(buttons.indexOf(button)));
  buttons[0].click();
  $(".draft-board").hidden = false;

  // Tab keeps its browser navigation behavior. Pin is a persistent alternative
  // for keyboard and touch users who cannot hold the peek control.
  const lane = $(".lane");
  const peek = $("#peek");
  const pin = $("#pin");
  let pinned = false;
  function showHud(held) {
    lane.classList.toggle("active", held || pinned);
    $(".hud-card").setAttribute("aria-hidden", !held && !pinned);
  }
  pin.onclick = () => {
    pinned = !pinned;
    pin.textContent = pinned ? "Unpin HUD" : "Pin HUD";
    press(pin, pinned);
    showHud(false);
  };
  peek.onpointerdown = event => {
    peek.setPointerCapture(event.pointerId);
    showHud(true);
  };
  peek.onlostpointercapture = peek.onpointercancel = () => showHud(false);
  peek.oncontextmenu = event => event.preventDefault();
  peek.onkeydown = event => {
    if (event.key === " " || event.key === "Enter") showHud(true);
  };
  window.addEventListener("keydown", event => {
    if (event.key === "Tab" && !event.repeat && !event.altKey && !event.ctrlKey &&
        (lane.matches(":hover") || lane.contains(document.activeElement))) showHud(true);
  });
  window.addEventListener("keyup", event => {
    if (["Tab", " ", "Enter"].includes(event.key)) showHud(false);
  });
  window.addEventListener("blur", () => showHud(false));
  $(".peek-controls").hidden = false;
  showHud(false);

  const offers = [
    // Name, rarity, sample win rate, difference from the sample baseline (points).
    ["Weapon of Destiny", "gold", 52.4, 2.4], ["Blunt Force", "silver", 51.2, 1.2], ["Goliath", "prismatic", 52, 2],
    ["Eureka", "prismatic", 50.8, 0.8], ["The Boom and the Bass", "gold", 53.8, 3.8], ["Transmute: Prismatic", "gold", 49.9, -0.1],
    ["Mind to Matter", "silver", 51.4, 1.4], ["Phenomenal Evil", "gold", 52.7, 2.7], ["Jeweled Gauntlet", "prismatic", 54.1, 4.1],
  ];
  let offset = 0;
  function deal() {
    const hand = offers.slice(offset, offset + 3);
    const best = hand.reduce((a, b) => a[2] > b[2] ? a : b);
    $("#choices").replaceChildren();
    for (const offer of hand) {
      const [name, rarity, rate, delta] = offer;
      const button = document.createElement("button");
      button.dataset.color = rarity;
      const icon = new Image();
      icon.alt = rarity;
      icon.src = "./img/aug-" + ({ gold: 1, silver: 2, prismatic: 3 })[rarity] + ".png";
      const title = document.createElement("strong");
      title.textContent = name;
      const info = document.createElement("span");
      info.textContent = rate.toFixed(1) + "% WR";
      button.append(icon, title, info);
      $("#choices").append(button);
      button.onclick = () => {
        all("#choices button").forEach(other => press(other, other === button));
        $("#advice").textContent = name + " · " + (delta > 0 ? "+" : "") + delta.toFixed(1) +
          " pp vs. baseline. " + (offer === best ? "Best in this roll." : "Best pick: " + best[0] + ".");
      };
    }
    $("#choices").children[hand.indexOf(best)].click();
    offset = (offset + 3) % offers.length;
  }
  deal();
  $("#reroll").hidden = $(".augments").hidden = false;
  $("#reroll").onclick = deal;

  const desktop = $("#toggle-desktop");
  desktop.hidden = false;
  desktop.onclick = () => {
    const closed = $(".diagram").classList.toggle("off");
    press(desktop, closed);
    desktop.textContent = closed ? "Reopen desktop" : "Close desktop";
    $("#desktop small").textContent = closed ? "Closed" : "GPUI";
  };

  const commands = {
    PowerShell: $(".command code").textContent,
    Scoop: "scoop bucket add diff https://github.com/xKrysti4n/diff; scoop install diff",
    WinGet: "winget install --id xKrysti4n.diff -e",
  };
  const code = $(".command code");
  const copy = $("#copy");
  let restore;
  copy.hidden = false;
  copy.onclick = async () => {
    const command = code.textContent;
    try {
      await navigator.clipboard.writeText(command);
      if (command === code.textContent) copy.textContent = "Copied!";
    } catch {
      const range = document.createRange();
      range.selectNodeContents(code);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      copy.textContent = "Selected";
    }
    clearTimeout(restore);
    restore = setTimeout(() => { copy.textContent = "Copy"; }, 2000);
  };
  switcher(all(".install button[aria-pressed]"), button => {
    code.textContent = commands[button.textContent];
    copy.textContent = "Copy";
  });
  all(".switcher").forEach(group => { group.hidden = false; });

  const palette = $("#palette");
  const search = $("#palette input");
  const destinations = [
    ["Desktop preview", "#screens"], ["Try the draft", "#draft"],
    ["In-game HUD", "#hud"], ["ARAM Mayhem", "#mayhem"],
    ["How diff works", "#engine"], ["Download for Windows", "#download"],
    ["Champions", "/champions"], ["Profiles", "/summoners"], ["Wrapped", "/wrapped"],
    ...picks.map(({ name }) => [name, "/champions/" + name.toLowerCase()]),
  ];
  for (const [label, href] of destinations) {
    const link = document.createElement("a");
    link.href = href;
    link.textContent = label;
    link.onclick = () => palette.close();
    $("#palette nav").append(link);
  }
  search.oninput = () => {
    const query = search.value.toLowerCase().trim();
    for (const link of all("#palette a")) {
      link.hidden = !link.textContent.toLowerCase().includes(query);
    }
    $("#palette p").hidden = !!$("#palette a:not([hidden])");
  };
  function openPalette() {
    search.value = "";
    search.oninput();
    palette.showModal();
    search.focus();
    $("#palette nav").scrollTop = 0;
  }
  $("#shortcuts").hidden = false;
  $("#shortcuts").onclick = openPalette;
  window.addEventListener("keydown", event => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k" && !zoom.open) {
      event.preventDefault();
      if (palette.open) palette.close();
      else openPalette();
    }
  });
  palette.onkeydown = event => {
    const links = all("#palette a:not([hidden])");
    if (event.key === "Enter" && event.target === search) {
      event.preventDefault();
      links[0]?.click();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const index = links.indexOf(document.activeElement);
      const next = index + (event.key === "ArrowDown" ? 1 : -1);
      (links[next] || search).focus();
    }
  };

  // Release labels are optional. Keep the stable GitHub asset links usable offline.
  async function release() {
    if (!location.protocol.startsWith("http")) return;
    for (const url of ["/latest", "https://api.github.com/repos/xKrysti4n/diff/releases/latest"]) {
      try {
        const response = await fetch(url, { signal: AbortSignal.timeout(4500) });
        if (!response.ok) continue;
        const data = await response.json();
        const version = String(data.version || data.tag_name || "").replace(/^v/, "");
        if (!/^\d+\.\d+\.\d+([-+][\w.-]+)?$/.test(version)) continue;
        $("#version").textContent = "v" + version;
        return;
      } catch {
        // Network errors must not block downloads.
      }
    }
  }
  release();
})();
