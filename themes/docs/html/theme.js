/* MarkPlus `docs` theme: sidebar TOC behaviour.
   - highlights the entry of the section currently in view;
   - entries with deeper entries below them get a collapse toggle; levels
     deeper than `data-collapse-depth` start collapsed, and the branch of the
     current section is always expanded;
   - on narrow screens, the toggle button opens the sidebar as a drawer.
   No dependencies; does nothing if the page has no sidebar TOC. */
(function () {
  "use strict";

  var nav = document.querySelector(".mp-docs .mp-toc");
  if (!nav) return;

  var items = Array.prototype.slice.call(nav.querySelectorAll(".mp-toc-item"));
  var collapseDepth = parseInt(nav.getAttribute("data-collapse-depth"), 10);
  if (isNaN(collapseDepth)) collapseDepth = 2;

  var entries = items.map(function (li) {
    var link = li.querySelector(".mp-toc-link");
    var id = decodeURIComponent((link.getAttribute("href") || "").slice(1));
    return {
      li: li,
      link: link,
      level: parseInt(li.getAttribute("data-level"), 10) || 1,
      target: id ? document.getElementById(id) : null,
      parent: null,
      children: [],
      toggle: null,
      expanded: true
    };
  });

  // Build the tree from the flat, ordered list of levels.
  var stack = [];
  entries.forEach(function (e) {
    while (stack.length && stack[stack.length - 1].level >= e.level) stack.pop();
    if (stack.length) {
      e.parent = stack[stack.length - 1];
      e.parent.children.push(e);
    }
    stack.push(e);
  });

  function setHidden(e, hidden) {
    e.children.forEach(function (c) {
      c.li.hidden = hidden;
      // A collapsed child keeps its own subtree hidden.
      setHidden(c, hidden || !c.expanded);
    });
  }

  function setExpanded(e, expanded) {
    e.expanded = expanded;
    if (e.toggle) e.toggle.setAttribute("aria-expanded", String(expanded));
    var hiddenByAncestor = false;
    for (var p = e.parent; p; p = p.parent) if (!p.expanded) hiddenByAncestor = true;
    setHidden(e, hiddenByAncestor || !expanded);
  }

  entries.forEach(function (e) {
    if (!e.children.length) return;
    var button = document.createElement("button");
    button.type = "button";
    button.className = "mp-toc-toggle";
    button.setAttribute("aria-label", "Toggle " + e.link.textContent);
    button.addEventListener("click", function () {
      setExpanded(e, !e.expanded);
    });
    e.toggle = button;
    e.li.insertBefore(button, e.link);
  });

  // Initial state: collapse below `collapseDepth`, parents first.
  entries.forEach(function (e) {
    if (e.children.length) setExpanded(e, e.level < collapseDepth);
  });

  var current = null;
  function activate(e) {
    if (e === current) return;
    if (current) {
      current.link.classList.remove("is-active");
      current.link.removeAttribute("aria-current");
    }
    current = e;
    if (!e) return;
    e.link.classList.add("is-active");
    e.link.setAttribute("aria-current", "location");
    var chain = [];
    for (var p = e.parent; p; p = p.parent) chain.unshift(p);
    chain.forEach(function (p) {
      if (!p.expanded) setExpanded(p, true);
    });
  }

  // Highlight: the last heading whose top has scrolled past 30% of the viewport.
  var targets = entries.filter(function (e) { return e.target; });
  var ticking = false;
  function update() {
    ticking = false;
    var line = window.innerHeight * 0.3;
    var found = targets.length ? targets[0] : null;
    for (var i = 0; i < targets.length; i++) {
      if (targets[i].target.getBoundingClientRect().top <= line) found = targets[i];
      else break;
    }
    activate(found);
  }
  function onScroll() {
    if (!ticking) {
      ticking = true;
      window.requestAnimationFrame(update);
    }
  }
  window.addEventListener("scroll", onScroll, { passive: true });
  window.addEventListener("resize", onScroll);
  update();

  // Mobile drawer.
  var body = document.body;
  var drawerButton = document.querySelector(".mp-sidebar-toggle");
  function setDrawer(open) {
    body.classList.toggle("mp-sidebar-open", open);
    if (drawerButton) drawerButton.setAttribute("aria-expanded", String(open));
  }
  if (drawerButton) {
    drawerButton.addEventListener("click", function () {
      setDrawer(!body.classList.contains("mp-sidebar-open"));
    });
  }
  nav.addEventListener("click", function (ev) {
    if (ev.target.closest && ev.target.closest(".mp-toc-link")) setDrawer(false);
  });
  document.addEventListener("keydown", function (ev) {
    if (ev.key === "Escape") setDrawer(false);
  });
})();
