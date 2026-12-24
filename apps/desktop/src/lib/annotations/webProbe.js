(() => {
  const instances = new WeakMap();
  const key = "[id],[data-id],[data-key],[data-testid]";
  const root = document.documentElement;
  const instance = (node) => {
    if (!instances.has(node)) instances.set(node, crypto.getRandomValues(new Uint32Array(1))[0]);
    return instances.get(node);
  };

  function token(value) {
    let n = 2166136261;
    for (let i = 0; i < value.length; i++) n = Math.imul(n ^ value.charCodeAt(i), 16777619);
    return n >>> 0;
  }
  function route() {
    let fragment = location.hash;
    if (fragment && !fragment.startsWith("#/")) {
      let name;
      try {
        name = decodeURIComponent(fragment.slice(1));
      } catch {
        name = fragment.slice(1);
      }
      if (document.getElementById(name) || document.getElementsByName(name).length) fragment = "";
    }
    return token(location.pathname + location.search + fragment);
  }
  function label(node) {
    if (!node || node.isContentEditable || node.matches("input,textarea,select,script,style")) return "";
    let result = "";
    for (const child of node.childNodes) {
      if (child.nodeType === 3) result += child.data.slice(0, 128);
      if (result.length >= 128) break;
    }
    return result.trim().replace(/\s+/g, " ").slice(0, 128);
  }
  function identity(node) {
    const owner = node.closest(key);
    const parts = [node.localName, node.getAttribute("role"), node.getAttribute("type")];
    if (owner) {
      parts.push(
        owner.localName,
        owner.id,
        owner.getAttribute("data-id"),
        owner.getAttribute("data-key"),
        owner.getAttribute("data-testid"),
      );
    }
    if (owner !== node && node !== root && node !== document.body) {
      parts.push(
        label(node),
        label(node.parentElement),
        node.getAttribute("aria-label"),
        node.getAttribute("src")?.slice(-128),
      );
    }
    return token(JSON.stringify(parts));
  }
  function pathTo(node) {
    const path = [];
    while (node && path.length < 16) {
      const parent = node.parentElement;
      path.unshift([
        node.localName.toLowerCase(),
        parent ? Array.prototype.indexOf.call(parent.children, node) + 1 : 1,
      ]);
      node = parent;
    }
    return path;
  }

  function bounds(node, space) {
    if (space === "document") return { x: -scrollX, y: -scrollY, width: 1, height: 1 };
    const rect = node.getBoundingClientRect();
    if (space === "scroller") {
      return { x: rect.x - node.scrollLeft, y: rect.y - node.scrollTop, width: 1, height: 1 };
    }
    return rect;
  }
  function capture(area) {
    const { x, y, width, height } = area;
    let node = document.elementFromPoint(x + width / 2, y + height / 2);
    if (!node) return null;
    while (node !== root && node !== document.body) {
      const r = node.getBoundingClientRect();
      if (r.width && r.height && r.left <= x && r.top <= y && r.right >= x + width && r.bottom >= y + height) break;
      node = node.parentElement;
    }
    let space = "element";
    if (node === root || node === document.body) {
      node = root;
      space = "document";
    } else if (node.scrollHeight > node.clientHeight || node.scrollWidth > node.clientWidth) {
      const style = getComputedStyle(node);
      if (/(auto|scroll)/.test(style.overflowX + style.overflowY)) space = "scroller";
    }
    const box = bounds(node, space);
    const id = identity(node);
    const unique = !Array.from(document.getElementsByTagName(node.localName)).some(
      (other) => other !== node && identity(other) === id,
    );
    return {
      kind: "web",
      route: route(),
      identity: id,
      instance: instance(node),
      unique,
      path: pathTo(node),
      space,
      scroll: { x: Math.round(scrollX), y: Math.round(scrollY) },
      region: {
        x: (x - box.x) / box.width,
        y: (y - box.y) / box.height,
        width: width / box.width,
        height: height / box.height,
      },
    };
  }

  function resolve(anchor) {
    const tag = anchor.path.at(-1)[0];
    let match = null;
    let count = 0;
    for (const node of document.getElementsByTagName(tag)) {
      if (identity(node) !== anchor.identity) continue;
      if (instances.get(node) === anchor.instance) return node;
      match = node;
      count++;
    }
    return anchor.unique && count === 1 ? match : null;
  }

  function project(node, anchor) {
    if (!node?.isConnected) return null;
    if (node.checkVisibility?.({ opacityProperty: true, visibilityProperty: true }) === false) return null;
    const r = bounds(node, anchor.space);
    if (!r.width || !r.height) return null;
    const area = anchor.region;
    const width = area.width * r.width,
      height = area.height * r.height;
    const x = r.x + area.x * r.width,
      y = r.y + area.y * r.height;
    const cx = x + width / 2,
      cy = y + height / 2;
    if (cx < 0 || cy < 0 || cx >= innerWidth || cy >= innerHeight) return null;
    const hit = document.elementFromPoint(cx, cy);
    if (!hit || !node.contains(hit)) return null;
    return { x, y, width, height };
  }

  function watch(anchors, port) {
    const nodes = [];
    let dirty = true,
      last = "",
      frame,
      scene,
      url;
    let idle;
    function schedule() {
      clearTimeout(idle);
      if (!frame) frame = requestAnimationFrame(update);
    }
    const changes = new MutationObserver((records) => {
      dirty ||= records.some((record) => record.attributeName !== "style" && record.attributeName !== "class");
      schedule();
    });
    changes.observe(root, {
      subtree: true,
      childList: true,
      characterData: true,
      attributes: true,
      attributeFilter: [
        "style",
        "class",
        "hidden",
        "id",
        "data-id",
        "data-key",
        "data-testid",
        "src",
        "aria-label",
        "role",
        "type",
      ],
    });
    const events = ["scroll", "resize", "hashchange", "popstate", "load", "transitionrun", "animationstart"];
    for (const type of events) addEventListener(type, schedule, true);
    function update() {
      frame = 0;
      if (dirty || url !== location.href) {
        scene = route();
        url = location.href;
      }
      const regions = anchors.map((anchor, i) => {
        if (anchor.route !== scene) {
          nodes[i] = undefined;
          return null;
        }
        const node = nodes[i];
        if (
          node === undefined ||
          (dirty && (!node?.isConnected || instances.get(node) !== anchor.instance || identity(node) !== anchor.identity))
        ) {
          nodes[i] = resolve(anchor);
        }
        return project(nodes[i], anchor);
      });
      dirty = false;
      const state = { width: innerWidth, height: innerHeight, regions };
      const next = JSON.stringify(state);
      if (last !== next) {
        port.postMessage(state);
        last = next;
        schedule();
      } else {
        idle = setTimeout(schedule, 250);
      }
    }
    port.onmessage = () => {
      for (const type of events) removeEventListener(type, schedule, true);
      clearTimeout(idle);
      changes.disconnect();
      cancelAnimationFrame(frame);
      port.close();
    };
    update();
  }

  addEventListener("message", (event) => {
    const port = event.ports[0];
    if (event.source !== parent.parent || !port) return;
    const data = event.data;
    if (data?.type === "sdable-capture") {
      port.postMessage(capture(data.area));
      port.close();
    } else if (data?.type === "sdable-watch") {
      watch(data.anchors, port);
    }
  });
})();
