// Folio runtime: page routing, navigation, scroll tracking, copy buttons and search.
// Plain ES5-style JavaScript with no dependencies; everything degrades gracefully.
(function () {
  "use strict";

  var doc = document;
  var root = doc.documentElement;
  var isSite = root.getAttribute("data-mode") === "site";

  function $(selector, scope) {
    return (scope || doc).querySelector(selector);
  }
  function $$(selector, scope) {
    return Array.prototype.slice.call((scope || doc).querySelectorAll(selector));
  }

  var pages = $$(".page");
  var siteTitle = doc.title;
  var navLinks = $$(".sidebar a");
  var progress = $(".progress");

  function activePage() {
    return $(".page.active") || pages[0];
  }

  // ---- Routing (documentation sites) -------------------------------------
  // Every page lives in this one file. The URL hash names a page ("#/guide")
  // or a heading inside a page ("#/guide:install").

  function findById(id, scope) {
    var escaped = id.replace(/["\\]/g, "\\$&");
    try {
      return (scope || doc).querySelector('[id="' + escaped + '"]');
    } catch (error) {
      return null;
    }
  }

  function showPage(page) {
    if (page.classList.contains("active")) return false;
    pages.forEach(function (candidate) {
      candidate.classList.toggle("active", candidate === page);
    });
    return true;
  }

  function syncNavigation(page) {
    var href = "#" + page.id;
    navLinks.forEach(function (link) {
      var current = link.getAttribute("href") === href;
      link.classList.toggle("active", current);
      if (current) {
        link.setAttribute("aria-current", "page");
        if (link.scrollIntoView) link.scrollIntoView({ block: "nearest" });
      } else {
        link.removeAttribute("aria-current");
      }
    });
    var title = page.getAttribute("data-title");
    doc.title = title && title !== siteTitle ? title + " · " + siteTitle : siteTitle;
  }

  function route() {
    var id = "";
    try {
      id = decodeURIComponent(location.hash.slice(1));
    } catch (error) {
      id = location.hash.slice(1);
    }
    // Prefer a match on the current page: footnote ids repeat across pages.
    var target = id ? findById(id, activePage()) || findById(id) : pages[0];
    var page = target && target.closest(".page");
    if (!page) {
      syncNavigation(activePage());
      return;
    }
    var changed = showPage(page);
    syncNavigation(page);
    closeNavigation();
    if (target === page) {
      if (changed) window.scrollTo(0, 0);
    } else {
      target.scrollIntoView();
    }
    onScroll();
  }

  // ---- Mobile navigation drawer -----------------------------------------

  var menuButton = $(".menu-btn");

  function closeNavigation() {
    root.classList.remove("nav-open");
    if (menuButton) menuButton.setAttribute("aria-expanded", "false");
  }

  if (menuButton) {
    menuButton.addEventListener("click", function () {
      var open = root.classList.toggle("nav-open");
      menuButton.setAttribute("aria-expanded", open ? "true" : "false");
    });
    var scrim = $(".scrim");
    if (scrim) scrim.addEventListener("click", closeNavigation);
  }

  // ---- Scroll tracking: reading progress and the active TOC entry --------

  var ticking = false;

  function updateScroll() {
    ticking = false;
    var scrollable = root.scrollHeight - window.innerHeight;
    if (progress) {
      var ratio = scrollable > 0 ? Math.min(1, window.scrollY / scrollable) : 0;
      progress.style.transform = "scaleX(" + ratio + ")";
    }

    var page = activePage();
    var links = page ? $$(".toc a", page) : [];
    if (!links.length) return;
    var offset = 96;
    var current = null;
    // At the very bottom the last heading may never reach the top: select it anyway.
    var atBottom = scrollable > 0 && window.scrollY >= scrollable - 2;
    links.forEach(function (link) {
      var heading = findById(decodeURIComponent(link.getAttribute("href").slice(1)), page);
      if (heading && (atBottom || heading.getBoundingClientRect().top <= offset)) current = link;
    });
    links.forEach(function (link) {
      link.classList.toggle("active", link === current);
    });
  }

  function onScroll() {
    if (ticking) return;
    ticking = true;
    window.requestAnimationFrame(updateScroll);
  }

  window.addEventListener("scroll", onScroll, { passive: true });
  window.addEventListener("resize", onScroll);

  // ---- Copy buttons ------------------------------------------------------

  function copyText(text) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      return navigator.clipboard.writeText(text);
    }
    return new Promise(function (resolve, reject) {
      var area = doc.createElement("textarea");
      area.value = text;
      area.setAttribute("readonly", "");
      area.style.position = "fixed";
      area.style.opacity = "0";
      doc.body.appendChild(area);
      area.select();
      var ok = false;
      try {
        ok = doc.execCommand("copy");
      } catch (error) {
        ok = false;
      }
      doc.body.removeChild(area);
      if (ok) resolve();
      else reject(new Error("copy failed"));
    });
  }

  doc.addEventListener("click", function (event) {
    var button = event.target.closest(".code-copy");
    if (!button) return;
    var code = $("pre code", button.closest(".code-block"));
    if (!code) return;
    copyText(code.textContent.replace(/\n$/, "")).then(
      function () {
        button.textContent = "Copied";
        button.classList.add("copied");
        window.setTimeout(function () {
          button.textContent = "Copy";
          button.classList.remove("copied");
        }, 1600);
      },
      function () {
        button.textContent = "Press Ctrl+C";
      }
    );
  });

  // ---- Search --------------------------------------------------------------

  var searchBox = $(".search");
  var searchData = doc.getElementById("folio-search-index");

  if (searchBox && searchData) {
    var input = $(".search-input", searchBox);
    var list = $(".search-results", searchBox);
    var hint = $(".search-hint", searchBox);
    var openButton = $(".search-btn");
    var index = null;
    var selected = 0;
    var lastFocus = null;
    var MAX_RESULTS = 12;

    var loadIndex = function () {
      if (index) return index;
      try {
        index = JSON.parse(searchData.textContent).map(function (record) {
          record.lh = record.h.toLowerCase();
          record.lp = record.p.toLowerCase();
          record.lt = record.t.toLowerCase();
          return record;
        });
      } catch (error) {
        index = [];
      }
      return index;
    };

    var escapeHtml = function (text) {
      return text.replace(/[&<>"]/g, function (c) {
        return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c];
      });
    };

    // Escape the text and wrap every occurrence of a search term in <mark>.
    var highlight = function (text, terms) {
      var pattern = terms
        .map(function (term) {
          return term.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
        })
        .join("|");
      var regex = new RegExp(pattern, "gi");
      var out = "";
      var last = 0;
      var match;
      while ((match = regex.exec(text))) {
        if (!match[0]) break;
        out += escapeHtml(text.slice(last, match.index)) + "<mark>" + escapeHtml(match[0]) + "</mark>";
        last = match.index + match[0].length;
      }
      return out + escapeHtml(text.slice(last));
    };

    var snippet = function (record, terms) {
      var at = -1;
      terms.forEach(function (term) {
        var found = record.lt.indexOf(term);
        if (found >= 0 && (at < 0 || found < at)) at = found;
      });
      var start = Math.max(0, at - 48);
      if (start > 0) {
        var space = record.t.indexOf(" ", start);
        if (space >= 0 && space < at) start = space + 1;
      }
      var text = record.t.slice(start, start + 180);
      return (start > 0 ? "… " : "") + text;
    };

    // Every term must match somewhere; heading matches outrank body matches.
    var search = function (query) {
      var terms = query.toLowerCase().split(/\s+/).filter(Boolean);
      if (!terms.length) return { terms: terms, results: [] };
      var results = [];
      loadIndex().forEach(function (record, position) {
        var score = 0;
        for (var i = 0; i < terms.length; i++) {
          var term = terms[i];
          var points = 0;
          var inHeading = record.lh.indexOf(term);
          if (inHeading === 0) points += 16;
          else if (inHeading > 0) points += /\W/.test(record.lh.charAt(inHeading - 1)) ? 12 : 8;
          if (record.lh === term) points += 8;
          if (record.lp.indexOf(term) >= 0) points += 3;
          var inText = record.lt.indexOf(term);
          if (inText >= 0) {
            points += 2;
            if (record.lt.indexOf(term, inText + term.length) >= 0) points += 1;
          }
          if (!points) return;
          score += points;
        }
        results.push({ record: record, score: score, position: position });
      });
      results.sort(function (a, b) {
        return b.score - a.score || a.position - b.position;
      });
      return { terms: terms, results: results.slice(0, MAX_RESULTS) };
    };

    var select = function (position) {
      var items = $$("a", list);
      if (!items.length) return;
      selected = (position + items.length) % items.length;
      items.forEach(function (item, i) {
        var on = i === selected;
        item.classList.toggle("selected", on);
        item.setAttribute("aria-selected", on ? "true" : "false");
        if (on) item.scrollIntoView({ block: "nearest" });
      });
    };

    var render = function () {
      var found = search(input.value);
      list.innerHTML = found.results
        .map(function (result) {
          var record = result.record;
          var page = record.p !== record.h ? '<span class="result-page">' + escapeHtml(record.p) + "</span>" : "";
          var text = record.t ? '<span class="result-text">' + highlight(snippet(record, found.terms), found.terms) + "</span>" : "";
          return (
            '<li role="presentation"><a role="option" href="#' + escapeHtml(encodeURI(record.id)) + '">' +
            '<span class="result-title">' + highlight(record.h, found.terms) + page + "</span>" + text + "</a></li>"
          );
        })
        .join("");
      if (!found.terms.length) {
        hint.textContent = "Type to search headings and text.";
        hint.hidden = false;
      } else if (!found.results.length) {
        hint.textContent = "No results for “" + input.value.trim() + "”.";
        hint.hidden = false;
      } else {
        hint.hidden = true;
      }
      select(0);
    };

    var openSearch = function () {
      if (!searchBox.hidden) return;
      lastFocus = doc.activeElement;
      searchBox.hidden = false;
      closeNavigation();
      input.select();
      input.focus();
      render();
    };

    var closeSearch = function () {
      if (searchBox.hidden) return;
      searchBox.hidden = true;
      if (lastFocus && lastFocus.focus) lastFocus.focus();
    };

    if (openButton) openButton.addEventListener("click", openSearch);
    input.addEventListener("input", render);

    searchBox.addEventListener("click", function (event) {
      if (event.target === searchBox) {
        closeSearch();
        return;
      }
      var link = event.target.closest("a");
      if (!link) return;
      lastFocus = null;
      closeSearch();
      if (link.getAttribute("href") === "#") {
        event.preventDefault();
        window.scrollTo(0, 0);
      } else if (isSite && link.getAttribute("href") === location.hash) {
        // Same hash as now: no hashchange will fire, so route by hand.
        route();
      }
    });

    list.addEventListener("mousemove", function (event) {
      var link = event.target.closest("a");
      var position = link ? $$("a", list).indexOf(link) : -1;
      if (position >= 0 && position !== selected) select(position);
    });

    doc.addEventListener("keydown", function (event) {
      var typing = /^(INPUT|TEXTAREA|SELECT)$/.test(event.target.tagName) || event.target.isContentEditable;
      if ((event.key === "k" || event.key === "K") && (event.metaKey || event.ctrlKey)) {
        event.preventDefault();
        if (searchBox.hidden) openSearch();
        else closeSearch();
        return;
      }
      if (searchBox.hidden) {
        if (event.key === "/" && !typing && !event.metaKey && !event.ctrlKey && !event.altKey) {
          event.preventDefault();
          openSearch();
        }
        return;
      }
      if (event.key === "Escape") {
        event.preventDefault();
        closeSearch();
      } else if (event.key === "ArrowDown") {
        event.preventDefault();
        select(selected + 1);
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        select(selected - 1);
      } else if (event.key === "Enter") {
        var current = $("a.selected", list);
        if (current) {
          event.preventDefault();
          current.click();
        }
      } else if (event.key === "Tab") {
        // Keep focus inside the dialog.
        event.preventDefault();
        input.focus();
      }
    });
  }

  // ---- Start ---------------------------------------------------------------

  if (isSite) {
    window.addEventListener("hashchange", route);
    route();
  } else {
    doc.addEventListener("keydown", function (event) {
      if (event.key === "Escape") closeNavigation();
    });
  }
  onScroll();
})();
