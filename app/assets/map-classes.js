/*
 * Style de carte « routes classées » (docs/DESIGN.md §2.5) : chaque route prend la couleur de sa
 * catégorie, avec un liseré plus sombre de la même teinte, comme le mode éditeur de Waze mais avec la
 * palette Hypercruise. Le péage a sa couleur (ambre, comme dans l'interface) : on voit d'un coup d'œil
 * ce qui est payant. Le bleu électrique et la menthe restent réservés au tracé et à l'économie.
 *
 * Usage : HCClassedStyle(window.HCMapStyle, 'day' | 'night') renvoie un nouveau style MapLibre.
 */
(function (root) {
  'use strict';
  const PALETTES = {
    day: {
      ground: '#ECEFE9',
      water: '#A9CDEB',
      park: '#CFE8C9',
      building: '#DCDFE3',
      label: '#2B3440',
      halo: '#FFFFFF',
      toll: ['#F29100', '#9A5800'],
      freeway: ['#8A5CF0', '#4F2DAA'],
      primary: ['#F0525A', '#9E2129'],
      secondary: ['#F7C600', '#9C7C00'],
      tertiary: ['#FFE78A', '#B59A3A'],
      street: ['#FFFFFF', '#8E99A6'],
      service: ['#F4F5F7', '#B7BEC7'],
    },
    night: {
      ground: '#10161F',
      water: '#16304A',
      park: '#15261C',
      building: '#1B222C',
      label: '#C9D1DB',
      halo: '#10161F',
      toll: ['#E08600', '#2A1A00'],
      freeway: ['#8D66F2', '#1E1240'],
      primary: ['#E8545B', '#2C0A0D'],
      secondary: ['#D9AE00', '#2A2200'],
      tertiary: ['#8C7A3A', '#1C1808'],
      street: ['#3A4555', '#0B0F15'],
      service: ['#2A3340', '#0B0F15'],
    },
  };

  // Couleur d'une ligne de route selon sa classe ; i = 0 pour la chaussée, 1 pour le liseré.
  function roadColor(P, i) {
    return [
      'match',
      ['get', 'class'],
      'motorway',
      ['case', ['==', ['get', 'toll'], 1], P.toll[i], P.freeway[i]],
      'trunk',
      P.freeway[i],
      'primary',
      P.primary[i],
      'secondary',
      P.secondary[i],
      'tertiary',
      P.tertiary[i],
      ['minor', 'street', 'street_limited', 'residential'],
      P.street[i],
      P.service[i],
    ];
  }

  // Ajoute `extra` px à une largeur : nombre, ou paliers d'un « interpolate » sur le zoom (l'expression de
  // zoom doit rester à l'extérieur, MapLibre refuse ['+', interpolate, n]). Largeur nulle laissée à 0.
  function widen(width, extra) {
    if (typeof width === 'number') return width + extra;
    if (Array.isArray(width) && width[0] === 'interpolate')
      return width.map((v, i) => (i >= 4 && i % 2 === 0 && typeof v === 'number' && v > 0 ? v + extra : v));
    return width;
  }
  function HCClassedStyle(base, mode = 'day') {
    const P = PALETTES[mode] || PALETTES.day;
    const style = JSON.parse(JSON.stringify(base));
    for (const layer of style.layers) {
      const id = layer.id,
        paint = (layer.paint = layer.paint || {});
      if (layer.type === 'background') paint['background-color'] = P.ground;
      else if (layer['source-layer'] === 'water' && layer.type === 'fill') paint['fill-color'] = P.water;
      else if (layer['source-layer'] === 'park' || /landcover_(wood|grass)/.test(id)) {
        if (layer.type === 'fill') paint['fill-color'] = P.park;
      } else if (layer['source-layer'] === 'landuse' && layer.type === 'fill') paint['fill-color'] = P.ground;
      else if (layer['source-layer'] === 'building' && layer.type.startsWith('fill'))
        paint[layer.type === 'fill' ? 'fill-color' : 'fill-extrusion-color'] = P.building;
      else if (layer['source-layer'] === 'transportation' && layer.type === 'line') {
        if (/rail|path|pedestrian/.test(id)) continue;
        const casing = /casing/.test(id);
        paint['line-color'] = roadColor(P, casing ? 1 : 0);
        // Le style de base a des liserés à peine plus larges que la chaussée (< 1 px) et des rues
        // semi-transparentes : rien ne se détache. Liseré élargi de 2,5 px, chaussée opaque.
        if (casing && paint['line-width'] !== undefined)
          paint['line-width'] = widen(paint['line-width'], 2.5);
        if (paint['line-opacity'] !== undefined) paint['line-opacity'] = /tunnel/.test(id) ? 0.6 : 1;
      } else if (id === 'road_area_pattern') {
        // Zones piétonnes hachurées : inutiles au volant, et le motif blanc ressort la nuit.
        paint['fill-opacity'] = 0;
      } else if (layer.type === 'symbol' && layer.paint) {
        if (paint['text-color'] !== undefined) paint['text-color'] = P.label;
        if (paint['text-halo-color'] !== undefined) paint['text-halo-color'] = P.halo;
      }
    }
    return style;
  }

  root.HCClassedStyle = HCClassedStyle;
  // Styles de l'app : la carte prend le jour, et le mode nuit reprend les couleurs du style nuit.
  if (root.HCMapStyle) {
    root.HCMapStyleDay = HCClassedStyle(root.HCMapStyle, 'day');
    root.HCMapStyleNight = HCClassedStyle(root.HCMapStyle, 'night');
  }
  root.HCClassedPalettes = PALETTES;
})(typeof window !== 'undefined' ? window : globalThis);
