// Runs in every browser, also in those that cannot play, and when the page is opened as a file.
(function () {
  "use strict";
  var here = document.currentScript.src.replace(/[^/]*$/, "");
  var words = {
    en: {
      file: "A browser plays this game only from a web server. Upload this folder to a site.",
      old: "This browser is too old for the game. Update it, or try another one.",
      load: "The game could not be loaded. Look whether you are connected, and try again.",
      broke: "The game has stopped. What you reached was kept.",
      over: "The game is over.",
      again: "Play again",
      retry: "Try again",
    },
    tr: {
      file: "Tarayıcı bu oyunu yalnız bir web sunucusundan oynatır. Bu klasörü bir siteye yükle.",
      old: "Bu tarayıcı oyun için fazla eski. Güncelle ya da başka bir tarayıcı dene.",
      load: "Oyun yüklenemedi. Bağlantına bakıp yeniden dene.",
      broke: "Oyun durdu. Geldiğin yer saklandı.",
      over: "Oyun kapandı.",
      again: "Yeniden oyna",
      retry: "Yeniden dene",
    },
  };
  var language = (navigator.language || "en").slice(0, 2);
  var said = words[language] || words.en;
  var by = function (id) {
    return document.getElementById(id);
  };

  // Shows why there is no game, and what can be done.
  window.rowlSay = function (what, button) {
    by("cover").hidden = false;
    by("bar").hidden = true;
    by("text").hidden = false;
    by("text").textContent = said[what];
    by("again").hidden = !button;
    if (button) {
      by("again").textContent = said[button];
      by("again").focus();
    }
  };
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
  var script = document.createElement("script");
  script.type = "module";
  script.src = here + "rowl.js";
  script.onerror = function () {
    window.rowlSay("load", "retry");
  };
  document.body.append(script);
})();
