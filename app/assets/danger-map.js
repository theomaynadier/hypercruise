/* Map badges are anchored to broad route zones, never to a device coordinate. */
(function (root) {
  'use strict';
  const camera =
    '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="4" y="10" width="7" height="10" rx="2"/><path d="M7.5 10V7m7-3a10 10 0 0 1 6 9m-6-5a6 6 0 0 1 2 5M6 15h3"/></svg>';
  function create(map) {
    const host = document.createElement('div');
    host.className = 'danger-map';
    host.setAttribute('aria-label', 'Zones radar sur le trajet');
    document.getElementById('map').append(host);
    let route = null,
      zones = [],
      nodes = [],
      progress = null,
      frame = 0;
    const project = (p) => (map.m ? map.m.project([p[1], p[0]]) : map.latLngToContainerPoint(p));
    function paint() {
      frame = 0;
      if (!route) return;
      const size = host.getBoundingClientRect(),
        placed = [],
        blocked = [
          ...document.querySelectorAll(
            '#searchPanel,#routePanel,#navTop,#navBottom,#mapControls,#dangerNotice,#menuButton,#bilanButton',
          ),
        ]
          .filter((e) => !e.hidden && getComputedStyle(e).display !== 'none')
          .map((e) => e.getBoundingClientRect());
      zones.forEach((z, i) => {
        const node = nodes[i];
        node.hidden = true;
        if (progress != null && progress > z.to) return;
        // A zone can extend beyond the view. Use a visible portion of that zone;
        // quantized boundaries and route positions never expose the source point.
        const from = progress == null ? z.from : Math.max(z.from, progress),
          anchors = [(from + z.to) / 2, from, z.to];
        let hit = null;
        for (const d of anchors) {
          const p = project(root.HC.pointAt(route, d));
          // La bulle est posée au-dessus de sa pointe (translate -50 %, -100 %) : on teste tout son
          // rectangle, pas seulement la pointe, sinon elle peut passer sous le menu ou un panneau.
          const w = node._w || 200,
            h = node._h || 56,
            box = {
              left: p.x + size.left - w / 2,
              right: p.x + size.left + w / 2,
              top: p.y + size.top - h,
              bottom: p.y + size.top,
            };
          if (
            blocked.some(
              (b) =>
                box.left < b.right + 6 &&
                box.right > b.left - 6 &&
                box.top < b.bottom + 6 &&
                box.bottom > b.top - 6,
            ) ||
            p.x < 26 ||
            p.x > size.width - 26 ||
            p.y < 30 ||
            p.y > size.height - 26 ||
            placed.some((q) => Math.hypot(q.x - p.x, q.y - p.y) < 90)
          )
            continue;
          hit = p;
          break;
        }
        if (!hit) return;
        placed.push(hit);
        node.hidden = false;
        node.style.transform = 'translate(' + hit.x + 'px,' + hit.y + 'px) translate(-50%,-100%)';
        // Taille réelle mémorisée pour les prochains placements (une bulle cachée mesure 0).
        node._w = node.offsetWidth || node._w;
        node._h = node.offsetHeight || node._h;
        const distance =
            progress == null ? z.to - z.from : Math.max(0, (progress >= z.from ? z.to : z.from) - progress),
          km = (Math.ceil(distance / 100) / 10).toLocaleString('fr-FR');
        node.querySelector('small').textContent =
          progress == null
            ? 'Zone radar · ' + km + ' km'
            : progress >= z.from
              ? km + ' km restants'
              : 'Dans ' + km + ' km';
        if (z.speed) node.querySelector('small').textContent += ' · ' + z.speed + ' km/h publiés';
        node.style.maxWidth = Math.min(340, size.width - 24) + 'px';
        const half = Math.min(node.offsetWidth, size.width - 16) / 2,
          x = Math.max(half + 8, Math.min(size.width - half - 8, hit.x)),
          y = Math.max(node.offsetHeight + 8, hit.y);
        node.style.transform = 'translate(' + x + 'px,' + y + 'px) translate(-50%,-100%)';
        node.setAttribute(
          'aria-label',
          'Zone radar · ' +
            node.querySelector('small').textContent +
            (z.approximate ? ' · localisation approximative' : ''),
        );
      });
    }
    function schedule() {
      if (!frame) frame = requestAnimationFrame(paint);
    }
    const events = map.m || map;
    events.on('move', schedule);
    events.on('resize', schedule);
    return {
      set(next, position = null) {
        progress = Number.isFinite(position) ? position : null;
        if (next !== route) {
          route = next;
          zones = route ? root.HCDangerZones.prepare(route) : [];
          host.replaceChildren();
          nodes = zones.map((z) => {
            const b = document.createElement('button');
            b.type = 'button';
            b.className = 'danger-map-badge';
            b.innerHTML =
              camera +
              '<span>Zone radar</span>' +
              (z.speed
                ? '<b class="radar-speed" title="Vitesse publiée dans la zone · pas une limite en direct">' +
                  z.speed +
                  '</b>'
                : '') +
              '<small></small>';
            b.onclick = (e) => {
              e.stopPropagation();
              b.classList.toggle('expanded');
            };
            host.append(b);
            return b;
          });
        }
        schedule();
      },
      clear() {
        this.set(null);
      },
    };
  }
  root.HCDangerMap = { create };
})(window);
