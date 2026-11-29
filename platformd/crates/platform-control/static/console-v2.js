(function () {
  "use strict";

  function ready(fn) {
    if (document.readyState !== "loading") {
      fn();
    } else {
      document.addEventListener("DOMContentLoaded", fn);
    }
  }

  function handoffPolling() {
    if (!window.htmx) return;
    var meta = document.querySelector('meta[http-equiv="refresh"]');
    if (meta) meta.remove();
    document.addEventListener("htmx:beforeRequest", function (event) {
      if (document.hidden) event.preventDefault();
    });
  }

  function palette() {
    var overlay = document.getElementById("palette");
    var input = document.getElementById("palette-input");
    var list = document.getElementById("palette-list");
    if (!overlay || !input || !list) return;

    function open() {
      overlay.hidden = false;
      input.value = "";
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.focus();
    }

    function close() {
      overlay.hidden = true;
      input.blur();
    }

    function options() {
      return Array.prototype.slice.call(
        list.querySelectorAll('[role="option"]')
      );
    }

    function active() {
      return list.querySelector('[role="option"].active');
    }

    function move(delta) {
      var items = options();
      if (!items.length) return;
      var index = items.indexOf(active());
      index = (index + delta + items.length) % items.length;
      items.forEach(function (item) {
        item.classList.remove("active");
        item.setAttribute("aria-selected", "false");
      });
      items[index].classList.add("active");
      items[index].setAttribute("aria-selected", "true");
      items[index].scrollIntoView({ block: "nearest" });
    }

    var brand = document.querySelector("aside.sidebar .brand");
    if (brand && !document.querySelector(".palette-trigger")) {
      var trigger = document.createElement("button");
      trigger.type = "button";
      trigger.className = "palette-trigger";
      trigger.setAttribute("aria-label", "Search");
      var glyph = document.createElementNS("http://www.w3.org/2000/svg", "svg");
      glyph.setAttribute("aria-hidden", "true");
      var use = document.createElementNS("http://www.w3.org/2000/svg", "use");
      use.setAttribute("href", "#i-search");
      glyph.appendChild(use);
      var label = document.createElement("span");
      label.textContent = "Search";
      var hint = document.createElement("kbd");
      hint.textContent = "⌘K";
      trigger.appendChild(glyph);
      trigger.appendChild(label);
      trigger.appendChild(hint);
      trigger.addEventListener("click", open);
      brand.insertAdjacentElement("afterend", trigger);
    }

    document.body.addEventListener("htmx:afterSwap", function (event) {
      if (event.target !== list) return;
      var first = options()[0];
      if (first) {
        first.classList.add("active");
        first.setAttribute("aria-selected", "true");
      }
    });

    document.addEventListener("keydown", function (event) {
      var toggle =
        (event.metaKey || event.ctrlKey) &&
        event.key.toLowerCase() === "k";
      if (toggle) {
        event.preventDefault();
        if (overlay.hidden) open();
        else close();
        return;
      }
      if (overlay.hidden) return;
      if (event.key === "Escape") {
        event.preventDefault();
        close();
      } else if (event.key === "ArrowDown") {
        event.preventDefault();
        move(1);
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        move(-1);
      } else if (event.key === "Enter") {
        var current = active() || options()[0];
        if (current) {
          event.preventDefault();
          current.click();
        }
      }
    });

    overlay.addEventListener("click", function (event) {
      if (event.target === overlay) close();
    });
    overlay.addEventListener("keydown", function (event) {
      if (event.key !== "Tab") return;
      var focusables = overlay.querySelectorAll("input, a[href], button");
      if (!focusables.length) return;
      var first = focusables[0];
      var last = focusables[focusables.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    });
  }

  function toasts() {
    function dismiss(toast) {
      toast.classList.add("leaving");
      window.setTimeout(function () {
        toast.remove();
      }, 150);
    }

    function arm(host) {
      host
        .querySelectorAll(".toast:not([data-armed])")
        .forEach(function (toast) {
          toast.setAttribute("data-armed", "true");
          window.setTimeout(function () {
            if (toast.isConnected) dismiss(toast);
          }, 6000);
          var button = toast.querySelector("[data-close]");
          if (button) {
            button.addEventListener("click", function () {
              dismiss(toast);
            });
          }
        });
    }

    var host = document.getElementById("toasts");
    if (!host) return;
    arm(host);
    var stickies = {};
    function showSticky(key, text) {
      var live = document.getElementById("toasts");
      if (!live || stickies[key]) return;
      var toast = document.createElement("div");
      toast.className = "toast toast-error";
      toast.setAttribute("role", "alert");
      var label = document.createElement("span");
      label.textContent = text;
      toast.appendChild(label);
      live.appendChild(toast);
      stickies[key] = toast;
    }
    function hideSticky(key) {
      if (stickies[key]) {
        stickies[key].remove();
        delete stickies[key];
      }
    }
    function showOffline() {
      showSticky("offline", "Lost connection. Showing last known state.");
    }
    document.body.addEventListener("htmx:afterSwap", function () {
      var current = document.getElementById("toasts");
      if (current) arm(current);
      hideSticky("offline");
    });
    document.body.addEventListener("htmx:responseError", showOffline);
    document.body.addEventListener("htmx:sendError", showOffline);
    if (
      !window.htmx &&
      document.querySelector("[hx-get],[hx-post],[hx-boost]")
    ) {
      showSticky("static", "Live updates unavailable.");
    }
  }
  function shortcuts() {
    document.addEventListener("keydown", function (event) {
      if (!((event.metaKey || event.ctrlKey) && event.key === "Enter")) return;
      var field = event.target.closest("input, select, textarea");
      if (!field || field.id === "palette-input") return;
      var form = field.closest("form");
      if (!form) return;
      event.preventDefault();
      if (form.requestSubmit) form.requestSubmit();
      else form.submit();
    });
  }
  function menu() {
    document.body.classList.add("js");
    var sidebar = document.querySelector("aside.sidebar");
    var brand = document.querySelector("aside.sidebar .brand");
    if (!sidebar || !brand || document.querySelector(".menu-toggle")) return;
    var toggle = document.createElement("button");
    toggle.type = "button";
    toggle.className = "menu-toggle";
    toggle.setAttribute("aria-label", "Menu");
    toggle.setAttribute("aria-expanded", "false");
    var burger = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    burger.setAttribute("class", "burger");
    burger.setAttribute("aria-hidden", "true");
    var burgerUse = document.createElementNS("http://www.w3.org/2000/svg", "use");
    burgerUse.setAttribute("href", "#i-menu");
    burger.appendChild(burgerUse);
    var x = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    x.setAttribute("class", "x");
    x.setAttribute("aria-hidden", "true");
    var xUse = document.createElementNS("http://www.w3.org/2000/svg", "use");
    xUse.setAttribute("href", "#i-x");
    x.appendChild(xUse);
    toggle.appendChild(burger);
    toggle.appendChild(x);
    var anchor = document.querySelector(".palette-trigger") || brand;
    anchor.insertAdjacentElement("afterend", toggle);
    function set(open) {
      sidebar.classList.toggle("open", open);
      toggle.setAttribute("aria-expanded", open ? "true" : "false");
    }
    toggle.addEventListener("click", function () {
      set(!sidebar.classList.contains("open"));
    });
    document.addEventListener("keydown", function (event) {
      if (event.key === "Escape" && sidebar.classList.contains("open")) set(false);
    });
    sidebar.addEventListener("click", function (event) {
      if (event.target.closest("nav a")) set(false);
    });
  }

  function guardSubmit() {
    document.addEventListener(
      "submit",
      function (event) {
        var form = event.target;
        if (form.dataset.noguard) return;
        if (form.dataset.submitted) {
          event.preventDefault();
          event.stopPropagation();
          return;
        }
        form.dataset.submitted = "true";
        var button = form.querySelector("button[type=submit]");
        if (button) button.disabled = true;
      },
      true
    );
  }

  function picker() {
    var form = document.querySelector('form[action="/deployments/members"]');
    if (!form || form.dataset.bound) return;
    form.dataset.bound = "true";
    form.dataset.noguard = "true";
    var update = document.getElementById("members-update");
    var foot = update && update.closest(".form-foot");
    if (foot) foot.hidden = true;
    else if (update) update.hidden = true;
    var seq = 0;
    function refresh() {
      var mine = ++seq;
      var target = document.getElementById("members");
      var create = document.getElementById("create-form");
      if (!target || !create) return;
      var params = new URLSearchParams(new FormData(form));
      create.querySelectorAll("input, select, textarea").forEach(function (el) {
        if (!el.name || el.disabled) return;
        if (
          (el.type === "checkbox" || el.type === "radio") &&
          !el.checked
        ) {
          return;
        }
        params.append(el.name, el.value);
      });
      fetch(form.action, {
        method: "POST",
        headers: { "Content-Type": "application/x-www-form-urlencoded" },
        body: params,
      })
        .then(function (response) {
          return response.text().then(function (html) {
            return { status: response.status, html: html };
          });
        })
        .then(function (result) {
          if (mine !== seq || result.status !== 200) return;
          var fresh = new DOMParser()
            .parseFromString(result.html, "text/html")
            .getElementById("members");
          if (!fresh) return;
          document.getElementById("members").replaceWith(fresh);
          var prev = form.querySelector('[name="prev_name"]');
          var name = form.querySelector('[name="name"]');
          if (prev && name) prev.value = name.value.trim();
          rebind(fresh);
        })
        .catch(function () {
          if (foot) foot.hidden = false;
          else if (update) update.hidden = false;
        });
    }
    form.addEventListener("change", refresh);
    form.addEventListener("submit", function (event) {
      event.preventDefault();
      refresh();
    });
  }

  function bindImages(root) {
    function clearResolveError(input) {
      var stale = input.parentElement.querySelector("[data-resolve-error]");
      if (stale) stale.remove();
    }
    function showResolveError(input, message) {
      var note = input.parentElement.querySelector("[data-resolve-error]");
      if (!note) {
        note = document.createElement("p");
        note.className = "field-error";
        note.setAttribute("data-resolve-error", "true");
        input.insertAdjacentElement("afterend", note);
      }
      note.textContent = message;
    }
    var inputs = root.querySelectorAll(
      'input[name="image"], input[name$="[image]"]'
    );
    inputs.forEach(function (input) {
      if (input.dataset.imageBound) return;
      input.dataset.imageBound = "true";
      input.addEventListener("blur", function () {
        var value = input.value.trim();
        if (!value || value.indexOf("@sha256:") !== -1 || input.dataset.resolving) {
          return;
        }
        var form = input.closest("form");
        var token = form && form.querySelector('input[name="csrf"]');
        if (!form || !token) return;
        input.dataset.resolving = "true";
        var placeholder = input.placeholder;
        input.placeholder = "Resolving digest…";
        input.readOnly = true;
        fetch("/images/resolve", {
          method: "POST",
          headers: { "Content-Type": "application/x-www-form-urlencoded" },
          body:
            "csrf=" +
            encodeURIComponent(token.value) +
            "&image=" +
            encodeURIComponent(value),
        })
          .then(function (response) {
            return response.json().then(function (data) {
              return { status: response.status, data: data };
            });
          })
          .then(function (result) {
            if (result.status === 200 && result.data.pinned) {
              input.value = result.data.pinned;
              clearResolveError(input);
            } else {
              showResolveError(
                input,
                (result.data && result.data.error) ||
                  "Could not resolve this image."
              );
            }
          })
          .catch(function () {
            showResolveError(input, "Could not reach the console. Try again.");
          })
          .finally(function () {
            delete input.dataset.resolving;
            input.placeholder = placeholder;
            input.readOnly = false;
          });
      });
      input.addEventListener("input", function () {
        clearResolveError(input);
      });
    });
  }

  function liveFields(root) {
    root.querySelectorAll("input[data-domain]").forEach(function (input) {
      if (input.dataset.urlBound) return;
      input.dataset.urlBound = "true";
      var field = input.closest(".field");
      var form = input.closest("form");
      var scope = input.closest(".section") || form;
      var kind = scope.querySelector('[name="kind"], [name$="[kind]"]');
      var prefix = field.querySelector("[data-url-prefix]");
      var name = field.querySelector("[data-url-name]");
      var code = name.parentElement;
      var suffix = field.querySelector("[data-url-suffix]");
      function render() {
        name.textContent = input.value.trim() || "<name>";
        var isWeb = !kind || kind.value === "web";
        prefix.textContent = isWeb
          ? "Live at"
          : "No public URL for " + kind.value + " components.";
        code.hidden = !isWeb;
        suffix.hidden = !isWeb;
      }
      input.addEventListener("input", render);
      if (kind) kind.addEventListener("change", render);
      render();
    });
    root.querySelectorAll("select").forEach(function (select) {
      if (select.dataset.floorBound) return;
      if (!select.querySelector("option[data-floor]")) return;
      select.dataset.floorBound = "true";
      var hint = select.closest(".field").querySelector(".hint");
      function render() {
        var current = select.options[select.selectedIndex];
        hint.textContent =
          "Runtime preset. Minimum memory: " +
          current.getAttribute("data-floor") +
          "MiB for " +
          current.value +
          ".";
      }
      select.addEventListener("change", render);
      render();
    });
    root.querySelectorAll("[data-link-picks]").forEach(function (box) {
      if (box.dataset.bound) return;
      box.dataset.bound = "true";
      box.hidden = false;
      var text = box
        .closest(".field")
        .querySelector('input[name$="[links]"]');
      if (!text) return;
      var known = Array.prototype.map.call(
        box.querySelectorAll("[data-link-pick]"),
        function (picked) {
          return picked.value;
        }
      );
      function parse() {
        return text.value
          .split(",")
          .map(function (name) {
            return name.trim();
          })
          .filter(function (name) {
            return name !== "";
          });
      }
      function sync() {
        var names = parse();
        box.querySelectorAll("[data-link-pick]").forEach(function (picked) {
          picked.checked = names.indexOf(picked.value) !== -1;
        });
      }
      box.addEventListener("change", function () {
        var picked = [];
        box.querySelectorAll("[data-link-pick]").forEach(function (option) {
          if (option.checked) picked.push(option.value);
        });
        parse()
          .filter(function (name) {
            return known.indexOf(name) === -1 && picked.indexOf(name) === -1;
          })
          .forEach(function (name) {
            picked.push(name);
          });
        text.value = picked.join(", ");
      });
      text.addEventListener("input", sync);
      sync();
    });
  }

  function liveValidate() {
    var fields = ["name", "kind", "health", "deployment", "links", "profile", "port", "health_path", "image", "mem", "cpu", "idle_timeout", "cold_start_budget", "backup_hour", "backup_keep"];
    document.querySelectorAll("form[data-validate]").forEach(function (form) {
      if (form.dataset.validateBound) return;
      form.dataset.validateBound = "true";
      var url = form.getAttribute("data-validate");
      function slotId(name) {
        var m = name.match(/^members\[(\d+)\]\[([a-z_]+)\]$/);
        if (m) return "member-" + m[1] + "-" + m[2] + "-error";
        return name + "-error";
      }
      function target(input) {
        if (!input || !input.name || input.readOnly || input.disabled) return false;
        if (fields.indexOf(input.name) !== -1) return true;
        var m = input.name.match(/^members\[(\d+)\]\[([a-z_]+)\]$/);
        return !!m && +m[1] < 8 && fields.indexOf(m[2]) !== -1;
      }
      function check(input) {
        if (!target(input)) return;
        var seq = parseInt(input.dataset.validateSeq || "0", 10) + 1;
        input.dataset.validateSeq = String(seq);
        var params = new URLSearchParams(new FormData(form));
        params.append("field", input.name);
        fetch(url, { method: "POST", body: params, credentials: "same-origin" }).then(function (resp) {
          if (!resp.ok) return null;
          return resp.text();
        }).then(function (text) {
          if (text === null) return;
          if (input.dataset.validateSeq !== String(seq)) return;
          var id = slotId(input.name);
          var slot = document.getElementById(id);
          if (text) {
            if (!slot) {
              slot = document.createElement("p");
              slot.className = "field-error";
              slot.id = id;
              input.insertAdjacentElement("afterend", slot);
            }
            slot.textContent = text;
            input.classList.add("input-error");
            input.setAttribute("aria-invalid", "true");
            input.setAttribute("aria-describedby", id);
          } else {
            if (slot) slot.remove();
            input.classList.remove("input-error");
            input.removeAttribute("aria-invalid");
            input.removeAttribute("aria-describedby");
          }
        }).catch(function () {});
      }
      var timer = null;
      form.addEventListener("input", function (event) {
        var input = event.target;
        if (!target(input)) return;
        if (!document.getElementById(slotId(input.name))) return;
        clearTimeout(timer);
        timer = setTimeout(function () { check(input); }, 400);
      });
      form.addEventListener("change", function (event) { check(event.target); });
      form.addEventListener("focusout", function (event) {
        if (event.target.tagName === "SELECT") return;
        check(event.target);
      });
    });
  }

  function rebind(root) {
    bindImages(root);
    liveFields(root);
  }

  ready(function () {
    handoffPolling();
    palette();
    toasts();
    menu();
    shortcuts();
    guardSubmit();
    picker();
    liveValidate();
    rebind(document);
    document.body.addEventListener("htmx:afterSwap", function (event) {
      rebind(event.target);
    });
  });
})();
