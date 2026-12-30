// Runs in every browser, also in those that cannot play, and when the page is opened as a file.
(function () {
  "use strict";
  var here = document.currentScript.src.replace(/[^/]*$/, "");
  var words = {
    en: {
      file: "A browser plays this game only from a web server. Upload this folder to a site.",
      old: "This browser is too old for the game. Update it, or try another one.",
      draw: "This browser cannot use the graphics card. Turn on hardware acceleration in its settings, or try another browser.",
      load: "The game could not be loaded. Look whether you are connected, and try again.",
      broke: "The game has stopped. What you reached was kept.",
      over: "The game is over.",
      again: "Play again",
      retry: "Try again",
      tell: "Save a report",
    },
    tr: {
      file: "Tarayıcı bu oyunu yalnız bir web sunucusundan oynatır. Bu klasörü bir siteye yükle.",
      old: "Bu tarayıcı oyun için fazla eski. Güncelle ya da başka bir tarayıcı dene.",
      draw: "Bu tarayıcı ekran kartını kullanamıyor. Ayarlarından donanım hızlandırmayı aç ya da başka bir tarayıcı dene.",
      load: "Oyun yüklenemedi. Bağlantına bakıp yeniden dene.",
      broke: "Oyun durdu. Geldiğin yer saklandı.",
      over: "Oyun kapandı.",
      again: "Yeniden oyna",
      retry: "Yeniden dene",
      tell: "Raporu kaydet",
    },
  };
  var language = (navigator.language || "en").slice(0, 2);
  var said = words[language] || words.en;
  var by = function (id) {
    return document.getElementById(id);
  };

  // The last things that the game wrote, for whoever has to find out what went wrong.
  var log = [];
  ["log", "info", "warn", "error"].forEach(function (kind) {
    var write = console[kind];
    console[kind] = function () {
      var line = Array.prototype.map.call(arguments, function (part) {
        try {
          return String(part) + ((part && part.stack && "\n" + part.stack) || "");
        } catch (error) {
          return "?";
        }
      });
      log.push(new Date().toISOString() + " " + kind + " " + line.join(" "));
      if (log.length > 400) log.splice(20, 1);
      write.apply(console, arguments);
    };
  });
  function report() {
    var text = [document.title, navigator.userAgent].concat(log).join("\n");
    var link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
    link.download = "report.txt";
    link.click();
    setTimeout(function () {
      URL.revokeObjectURL(link.href);
    }, 10000);
  }

  // Shows why there is no game, and what can be done.
  window.rowlSay = function (what, button) {
    by("cover").hidden = false;
    by("bar").hidden = true;
    by("text").hidden = false;
    by("text").textContent = said[what];
    by("again").hidden = !button;
    if (by("tell")) {
      by("tell").hidden = what !== "broke" && what !== "load";
      by("tell").textContent = said.tell;
    }
    if (button) {
      by("again").textContent = said[button];
      by("again").focus();
    }
  };
  // A page of an author may have no place for it.
  if (by("tell")) by("tell").onclick = report;
  by("again").onclick = function () {
    location.reload();
  };

  if (location.protocol === "file:") {
    window.rowlSay("file");
    return;
  }
  // A module with the way in which the game tells of errors; browsers without it cannot play.
  var needed = new Uint8Array([
    0, 97, 115, 109, 1, 0, 0, 0, 1, 4, 1, 96, 0, 0, 3, 2, 1, 0, 10, 8, 1, 6, 0, 31, 64, 0, 11, 11,
  ]);
  var plays =
    typeof WebAssembly === "object" &&
    WebAssembly.validate(needed) &&
    typeof WebGL2RenderingContext !== "undefined";
  if (!plays) {
    window.rowlSay("old");
    return;
  }
  // It knows how to draw, but may not on this device.
  var card = document.createElement("canvas").getContext("webgl2");
  if (!card) {
    window.rowlSay("draw", "retry");
    return;
  }
  var free = card.getExtension("WEBGL_lose_context");
  if (free) free.loseContext();
  var script = document.createElement("script");
  script.type = "module";
  script.src = here + "rowl.js";
  script.onerror = function () {
    window.rowlSay("load", "retry");
  };
  document.body.append(script);
})();
