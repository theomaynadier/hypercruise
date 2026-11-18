/*
 * Jeu d'icônes de la direction unifiée : trait de 2 px, extrémités rondes, grille 24, une seule épaisseur
 * partout (remplace les caractères Unicode et émojis des maquettes, de style inégal selon le système).
 * Dessins originaux, géométrie simple. Usage : HCIco('home') → <svg class="ico">…</svg> (couleur = currentColor).
 */
(function (root) {
  'use strict';
  const P = {
    home: '<path d="M3.5 10.5 12 3.5l8.5 7V19a1.5 1.5 0 0 1-1.5 1.5h-4.5v-6h-5v6H5A1.5 1.5 0 0 1 3.5 19Z"/>',
    work: '<rect x="3" y="7.5" width="18" height="12.5" rx="2.5"/><path d="M8.5 7.5V5.5a2 2 0 0 1 2-2h3a2 2 0 0 1 2 2v2M3 13h18"/>',
    history: '<path d="M3.5 12a8.5 8.5 0 1 0 2.6-6.1"/><path d="M3.5 4v4.5H8M12 8v4.2l3 1.8"/>',
    sliders:
      '<path d="M4 6h9M17 6h3M4 12h3M11 12h9M4 18h11M19 18h1"/><circle cx="15" cy="6" r="2"/><circle cx="9" cy="12" r="2"/><circle cx="17" cy="18" r="2"/>',
    route:
      '<circle cx="6" cy="18.5" r="2"/><circle cx="18" cy="5.5" r="2"/><path d="M8 18.5h8.5a3.5 3.5 0 0 0 0-7h-9a3.5 3.5 0 0 1 0-7H16"/>',
    download: '<path d="M12 3.5v11M7 10l5 5 5-5M4.5 20h15"/>',
    info: '<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5.5M12 7.8v.2"/>',
    sound:
      '<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4Z"/><path d="M15.5 9a4 4 0 0 1 0 6M18.5 6.5a7.5 7.5 0 0 1 0 11"/>',
    refresh: '<path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3"/><path d="M19.5 4v4.5H15"/>',
    camera: '<rect x="3" y="7" width="13" height="10" rx="2.5"/><path d="m16 11 5-3v8l-5-3"/>',
    toll: '<circle cx="12" cy="12" r="8.5"/><path d="M15 9.2a3.6 3.6 0 1 0 0 5.6M7.8 11h5.4M7.8 13.2h5.4"/>',
    list: '<path d="M9 6.5h11M9 12h11M9 17.5h11"/><circle cx="4.8" cy="6.5" r=".6"/><circle cx="4.8" cy="12" r=".6"/><circle cx="4.8" cy="17.5" r=".6"/>',
    pulse: '<path d="M3 12h4l2.5-6 5 12 2.5-6h4"/>',
    car: '<path d="M4.5 16.5V12l1.8-4.3A2 2 0 0 1 8.1 6.5h7.8a2 2 0 0 1 1.8 1.2l1.8 4.3v4.5"/><path d="M3.5 12h17M3.5 16.5h17v1.5a1 1 0 0 1-1 1h-2a1 1 0 0 1-1-1v-1.5M7.5 16.5V18a1 1 0 0 1-1 1h-2a1 1 0 0 1-1-1v-1.5"/><circle cx="7.5" cy="14" r=".6"/><circle cx="16.5" cy="14" r=".6"/>',
    fuel: '<rect x="4" y="3.5" width="9" height="17" rx="2"/><path d="M4 10h9M13 8h2.5l2.5 2.5v7a1.8 1.8 0 0 1-3.6 0V14H13"/>',
    flame:
      '<path d="M12 3c.8 3.4 5.5 5.4 5.5 10.2a5.5 5.5 0 0 1-11 0c0-2.4 1.4-3.6 2-5.3.9 1.6 1.9 2.1 2.8 2.1C11 7.6 11 5.2 12 3Z"/>',
    leaf: '<path d="M5 19c0-8.5 5.5-14 15-14 0 9.5-5.5 15-13.5 15"/><path d="M5 19l7.5-7.5"/>',
    road: '<path d="M8.5 3.5 5 20.5M15.5 3.5 19 20.5M12 4.5v2.5M12 10.5v3M12 17v2.5"/>',
    pin: '<path d="M12 21s-6.8-6.2-6.8-11.5a6.8 6.8 0 0 1 13.6 0C18.8 14.8 12 21 12 21Z"/><circle cx="12" cy="9.5" r="2.4"/>',
    search: '<circle cx="11" cy="11" r="6.5"/><path d="m20 20-4.4-4.4"/>',
    swap: '<path d="M7.5 4v16M4 7.5 7.5 4 11 7.5M16.5 20V4M20 16.5 16.5 20 13 16.5"/>',
    chevron: '<path d="m9.5 6 6 6-6 6"/>',
    back: '<path d="m14.5 6-6 6 6 6"/>',
    target:
      '<circle cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="4.5"/><circle cx="12" cy="12" r=".8"/>',
    stop: '<rect x="6" y="6" width="12" height="12" rx="2.5"/>',
    left: '<path d="M17 20v-8.5A3.5 3.5 0 0 0 13.5 8H6.5M10 4 6 8l4 4"/>',
    right: '<path d="M7 20v-8.5A3.5 3.5 0 0 1 10.5 8h7M14 4l4 4-4 4"/>',
    straight: '<path d="M12 20.5V4M7 9l5-5 5 5"/>',
    roundabout: '<circle cx="12" cy="9" r="4"/><path d="M12 13v7.5M15 6l3.5-3.5M18.5 6.5v-4h-4"/>',
    rampRight: '<path d="M8 20.5V14l8.5-8.5M11 5.5h5.5V11"/>',
    exitRight: '<path d="M8 3.5V10l8.5 8.5M16.5 13v5.5H11"/>',
    co2: '<path d="M7 18.5h10a4 4 0 0 0 .6-8 5.5 5.5 0 0 0-10.7 1A3.5 3.5 0 0 0 7 18.5Z"/>',
    moon: '<path d="M19 14.5A7.5 7.5 0 0 1 9.5 5a7.5 7.5 0 1 0 9.5 9.5Z"/>',
    tunnel: '<path d="M3.5 20V12a8.5 8.5 0 0 1 17 0v8M8 20v-7a4 4 0 0 1 8 0v7"/>',
    motorway: '<path d="M6 20.5 9 3.5M18 20.5 15 3.5M12 5v2M12 10.5v3M12 17v3"/><path d="M3 9h18"/>',
  };
  root.HCIco = (name, cls = '') =>
    `<svg class="ico ${cls}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${P[name] || ''}</svg>`;
})(window);
