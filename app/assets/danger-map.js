/* Map badges are anchored to broad route zones, never to a device coordinate. */
(function (root) {
  'use strict';
  // Radar : boîtier arrondi et deux ondes (trait fin), lisible à 14 px. Pas de vitesse affichée sur la
  // carte (elle reste dans le détail au toucher et pour les lecteurs d'écran).
  const camera =
    '<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="8" width="11" height="8" rx="2.5"/><circle cx="8.5" cy="12" r="1.6"/><path d="M17.5 9.5a4 4 0 0 1 0 5M20 7.5a7 7 0 0 1 0 9"/></svg>';
  // Fin de zone : même radar, barré.
  const endIcon =
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="8" width="11" height="8" rx="2.5"/><path d="M17.5 9.5a4 4 0 0 1 0 5"/><path d="M3 4l18 16"/></svg>';
  function create(map) {
    const host = document.createElement('div');
    host.className = 'danger-map';
    host.setAttribute('aria-label', 'Zones radar sur le trajet');
    document.getElementById('map').append(host);
    let route = null,
      zones = [],
      nodes = [],
      ends = [],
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
      // Repères FIXES sur le tracé (Théo : la bulle ne doit pas suivre la flèche) : la pastille radar
      // au début de la zone, un repère « fin de zone » à la fin. Un repère dépassé disparaît. Deux
      // pastilles trop proches à l'écran se regroupent (petit chiffre) et se séparent au zoom.
      const gap = 44,
        visible = (p) => {
          const r = 18,
            box = {
              left: p.x + size.left - r,
              right: p.x + size.left + r,
              top: p.y + size.top - r,
              bottom: p.y + size.top + r,
            };
          return (
            p.x >= 14 &&
            p.x <= size.width - 14 &&
            p.y >= 14 &&
            p.y <= size.height - 14 &&
            !blocked.some(
              (b) => box.left < b.right && box.right > b.left && box.top < b.bottom && box.bottom > b.top,
            )
          );
        };
      zones.forEach((z, i) => {
        const node = nodes[i],
          end = ends[i];
        node.hidden = true;
        end.hidden = true;
        node._count = 1;
        // Début : fixe au début de la zone, jusqu'à la sortie de la zone (derrière toi une fois entré).
        if (progress == null || progress <= z.to) {
          const p = project(root.HC.pointAt(route, z.from));
          if (visible(p)) {
            const near = placed.find((q) => q.node && Math.hypot(q.x - p.x, q.y - p.y) < gap);
            if (near) {
              near.node._count++;
              near.node.querySelector('.danger-count').textContent = String(near.node._count);
            } else {
              placed.push({ x: p.x, y: p.y, node });
              node.hidden = false;
              node.querySelector('.danger-count').textContent = '';
              node.style.transform = 'translate(' + p.x + 'px,' + p.y + 'px) translate(-50%,-50%)';
            }
          }
        }
        // Fin : en guidage seulement (sur l'aperçu, la pastille suffit), tant qu'elle n'est pas dépassée.
        if (progress != null && progress <= z.to) {
          const p = project(root.HC.pointAt(route, z.to));
          if (visible(p) && !placed.some((q) => Math.hypot(q.x - p.x, q.y - p.y) < 28)) {
            placed.push({ x: p.x, y: p.y, node: null });
            end.hidden = false;
            end.style.transform = 'translate(' + p.x + 'px,' + p.y + 'px) translate(-50%,-50%)';
          }
        }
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
              '<i class="danger-dot">' +
              camera +
              '</i><span class="danger-count" aria-hidden="true"></span><span class="danger-label">Zone radar</span>' +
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
          ends = zones.map(() => {
            const e = document.createElement('span');
            e.className = 'danger-end';
            e.setAttribute('aria-hidden', 'true');
            e.innerHTML = endIcon;
            e.hidden = true;
            host.append(e);
            return e;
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
