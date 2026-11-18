/*
 * Source unique de la direction visuelle (docs/DESIGN.md) : un jeu de paramètres JSON produit à la
 * fois le style de carte MapLibre et les variables CSS de l'interface. Le laboratoire (lab/) et l'app
 * appellent les mêmes fonctions ; intégrer une variante validée = copier son JSON, pas réécrire du code.
 *
 *   HCStyleFromParams(baseStyle, params, 'day' | 'night')  → style MapLibre (fonction pure)
 *   HCTokensFromParams(params, 'day' | 'night')            → { '--hc-…': valeur } pour l'interface
 *   HCClassedStyle(baseStyle, mode)                         → style actuel de l'app (paramètres LEGACY)
 *
 * Schéma des paramètres : voir LEGACY ci-dessous et lab/variants/*.json.
 */
(function (root) {
  'use strict';

  // Paramètres de la carte « routes classées » de l'app (0.8.75, e30a983). HCClassedStyle doit rester
  // identique à cette version : tests/map-params.cjs le vérifie.
  const LEGACY = {
    name: 'Actuel (app 0.8.75)',
    map: {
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
      // Multiplicateurs de largeur par classe (1 = largeur du style de base).
      width: { motorway: 1, primary: 1, secondary: 1, street: 1, service: 1 },
      casing: 2.5, // px ajoutés au liseré
      labelScale: 1,
      pois: true,
      buildingOpacity: null, // null = celle du style de base
    },
  };

  // Couleur d'une ligne de route selon sa classe ; i = 0 pour la chaussée, 1 pour le liseré.
  // Clés facultatives (absentes des paramètres LEGACY, donc style de l'app inchangé) : `trunk` (voie
  // rapide distincte de l'autoroute) et `ramp` (bretelles, comme le gris du mode éditeur de Waze).
  function roadColor(P, i) {
    const byClass = [
      'match',
      ['get', 'class'],
      'motorway',
      ['case', ['==', ['get', 'toll'], 1], P.toll[i], P.freeway[i]],
      'trunk',
      (P.trunk || P.freeway)[i],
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
    return P.ramp ? ['case', ['==', ['get', 'ramp'], 1], P.ramp[i], byClass] : byClass;
  }

  // Applique f aux valeurs de sortie d'un nombre ou des paliers d'un « interpolate » sur le zoom
  // (l'expression de zoom doit rester à l'extérieur : MapLibre refuse ['+', interpolate, n]).
  function mapStops(value, f) {
    if (typeof value === 'number') return f(value);
    if (Array.isArray(value) && value[0] === 'interpolate')
      return value.map((v, i) => (i >= 4 && i % 2 === 0 && typeof v === 'number' ? f(v) : v));
    return value;
  }
  // Ajoute `extra` px à une largeur non nulle.
  function widen(width, extra) {
    return mapStops(width, (v) => (v > 0 ? v + extra : v));
  }
  // Groupe de largeur d'une couche de route, d'après son identifiant dans le style de base.
  function widthGroup(id) {
    if (/motorway/.test(id)) return 'motorway';
    if (/trunk|primary/.test(id)) return 'primary';
    if (/secondary|tertiary/.test(id)) return 'secondary';
    if (/service|track/.test(id)) return 'service';
    return 'street';
  }

  // Valeur d'une largeur au zoom z : nombre, ou « interpolate » linéaire / exponentiel sur le zoom.
  function widthAt(expr, z) {
    if (typeof expr === 'number') return expr;
    if (!Array.isArray(expr) || expr[0] !== 'interpolate') return NaN;
    const base = expr[1][0] === 'exponential' ? expr[1][1] : 1,
      stops = [];
    for (let i = 3; i < expr.length; i += 2) stops.push([expr[i], expr[i + 1]]);
    if (z <= stops[0][0]) return stops[0][1];
    for (let i = 1; i < stops.length; i++) {
      const [z0, v0] = stops[i - 1],
        [z1, v1] = stops[i];
      if (z > z1) continue;
      const t = base === 1 ? (z - z0) / (z1 - z0) : (base ** (z - z0) - 1) / (base ** (z1 - z0) - 1);
      return v0 + (v1 - v0) * t;
    }
    return stops.at(-1)[1];
  }
  // Courbe unique des largeurs liées au tracé (tracé de l'app, labo, routes élargies dessous, trafic) :
  // [zoom, part de l'épaisseur, part du bord]. Interpolation exponentielle 1,2 comme MapLibre.
  const ROUTE_CURVE = [
    [5, 0.08, 0.7],
    [9, 0.12, 0.9],
    [11, 0.19, 1],
    [12, 0.26, 1.2],
    [13, 0.38, 1.5],
    [14, 0.52, 1.8],
    [15, 0.7, 2.2],
    [16, 0.88, 2.7],
    [17, 1, 3],
    [20, 1.12, 3],
  ];
  // Largeur MapLibre d'un tracé d'épaisseur `weight` (px à z17) et de bord `extra` (px ajoutés : × 3 à z17).
  function HCRouteWidthExpr(weight, extra = 0) {
    const out = ['interpolate', ['exponential', 1.2], ['zoom']];
    for (const [z, f, g] of ROUTE_CURVE) out.push(z, weight * f + extra * g);
    return out;
  }
  function HCRouteWidthAt(weight, extra, z) {
    return widthAt(HCRouteWidthExpr(weight, extra), z);
  }
  // Ancienne courbe linéaire du labo, gardée pour les paramètres sans `route`.
  function routeAt(total, z) {
    const pts = [
      [8, 0.45],
      [14, 0.8],
      [17, 1],
      [19, 1.5],
      [22, 2.4],
    ];
    if (z <= pts[0][0]) return total * pts[0][1];
    for (let i = 1; i < pts.length; i++)
      if (z <= pts[i][0]) {
        const [z0, a] = pts[i - 1],
          [z1, b] = pts[i];
        return total * (a + ((b - a) * (z - z0)) / (z1 - z0));
      }
    return total * pts.at(-1)[1];
  }
  // params.map.underRoute = { minzoom, margin: { groupe: part du tracé ajoutée de chaque côté } }. Aux
  // zooms de guidage, la route mesure tracé × (1 + 2 × marge), le tracé étant calculé avec la même courbe
  // que dans l'app (params.route) : l'écart route / tracé reste le même à tous les zooms. On passe de la
  // largeur de base à cette largeur sur un niveau de zoom, sans saut ; les rues un niveau plus tard.
  function underRoute(expr, U, group, route) {
    const margin = U.margin?.[group] ?? 0;
    if (!(margin > 0) || (typeof expr !== 'number' && !Array.isArray(expr))) return expr;
    const from = (U.minzoom ?? 14) + (group === 'street' || group === 'service' ? 1 : 0),
      routeWidth = (z) =>
        route?.width
          ? HCRouteWidthAt(route.width, (2 * (route.casingWidth || 0)) / 3, z)
          : routeAt(U.route || 25, z),
      out = ['interpolate', ['linear'], ['zoom']];
    // Dès z5 : sans ces paliers, la largeur de z10 s'appliquait à toute la vue large (routes « boudins »).
    const zooms = [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 14.5, 15, 15.5, 16, 16.5, 17, 18, 19, 20, 22];
    for (const z of [...new Set([...zooms, from, from + 0.5, from + 1])].sort((a, b) => a - b)) {
      const t = Math.min(1, Math.max(0, z - from)),
        ramp = t * t * (3 - 2 * t),
        base = widthAt(expr, z) || 0,
        target = routeWidth(z) * (1 + 2 * margin);
      out.push(z, Math.round((base + ramp * (target - base)) * 100) / 100);
    }
    return out;
  }
  // Couleurs et largeurs du trafic (TomTom, Bison Futé, bande sur le tracé), accordées au tracé : même
  // courbe, épaisseur moitié de celle du tracé, bord de la même teinte (pas de noir).
  function HCTrafficStyle(params) {
    const T = params?.traffic || {},
      w = params?.route?.width || 12;
    return {
      slow: T.slow || '#f59e24',
      jam: T.jam || '#ed424d',
      slowEdge: T.slowEdge || '#b16d0c',
      jamEdge: T.jamEdge || '#a5202d',
      // Trafic hors tracé : même courbe que le tracé, un peu plus de la moitié de son épaisseur, bord fin
      // de la même teinte : il se lit comme une route colorée, pas comme un trait.
      line: params?.traffic ? HCRouteWidthExpr(w * 0.6, 0) : null,
      outline: params?.traffic ? HCRouteWidthExpr(w * 0.6, 0.5) : null,
      // TomTom (traffic.fit) : largeur selon le type de route couvert, pour rester dans la chaussée.
      tomtomLine: T.fit ? tomtomWidth(w, 0) : null,
      tomtomOutline: T.fit ? tomtomWidth(w, 0.4) : null,
      tomtomOffset: T.fit ? (side) => tomtomOffset(w, side) : null,
    };
  }
  // Part de l'épaisseur du tracé selon le type de route TomTom (propriété road_type des tuiles).
  const TOMTOM_SHARE = [
    'match',
    ['coalesce', ['get', 'road_type'], ''],
    ['Motorway', 'International road'],
    0.75,
    'Major road',
    0.62,
    ['Secondary road', 'Connecting road'],
    0.5,
    'Major local road',
    0.4,
    ['Local road', 'Minor local road', 'Non public road', 'Parking road'],
    0.3,
    0.55,
  ];
  function tomtomWidth(w, edge) {
    const out = ['interpolate', ['exponential', 1.2], ['zoom']];
    for (const [z, f, g] of ROUTE_CURVE) out.push(z, ['+', ['*', TOMTOM_SHARE, w * f], edge * g]);
    return out;
  }
  // Décalage selon le sens de circulation : seulement sur les grands axes à double sens, d'une demi-
  // largeur, pour que les deux sens se rangent côte à côte dans la chaussée sans en sortir.
  function tomtomOffset(w, side) {
    const major = [
        'match',
        ['coalesce', ['get', 'road_type'], ''],
        ['Motorway', 'International road', 'Major road'],
        1,
        0,
      ],
      out = ['interpolate', ['exponential', 1.2], ['zoom']];
    for (const [z, f] of ROUTE_CURVE) out.push(z, ['*', side, major, TOMTOM_SHARE, w * f * 0.5]);
    return out;
  }

  const smooth = (a, b, z) => {
    const t = Math.min(1, Math.max(0, (z - a) / (b - a)));
    return t * t * (3 - 2 * t);
  };
  // params.map.zoomShape : largeurs qui changent de nature avec le zoom, sans saut.
  //  - vue large (≤ z9) : routes fines, sans bord (le bord du style de base et le nôtre font des boudins) ;
  //    nationales plus fines que les autoroutes ;
  //  - le bord apparaît de z10 à z14, l'élargissement par catégorie de z10 à z13.
  // Les liserés sont recalculés depuis la chaussée : chaussée + bord progressif.
  function zoomShaped(expr, id, casing, factor, M, base) {
    const Z = M.zoomShape === true ? {} : M.zoomShape,
      fillId = casing ? id.replace('_casing', '') : id,
      fill = casing ? (base.layers.find((l) => l.id === fillId)?.paint?.['line-width'] ?? expr) : expr,
      group = widthGroup(id),
      lowThin =
        group === 'primary' ? (Z.primaryLow ?? 0.7) : group === 'secondary' ? (Z.secondaryLow ?? 0.7) : 1,
      out = ['interpolate', ['linear'], ['zoom']];
    for (const z of [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 20, 22]) {
      const core = widthAt(fill, z);
      if (!(core > 0) && !(group === 'motorway' && Z.motorwayMin)) {
        out.push(z, 0);
        continue;
      }
      // growFrom / edgeFrom : zoom où commencent l'élargissement et le bord ; boost : renfort des largeurs
      // en vue région (maximal jusqu'à z9, nul à z13), pour des routes franches sans bord en vue France.
      const gf = Z.growFrom ?? 10,
        ef = Z.edgeFrom ?? 10,
        boost = 1 + ((Z.boost ?? 1) - 1) * (1 - smooth(9, 13, z)) * smooth(5.5, 7.5, z),
        grow = (1 + (factor - 1) * smooth(gf, gf + 3, z)) * boost,
        thin = lowThin + (1 - lowThin) * smooth(8, 11, z),
        // motorwayMin : largeur plancher des autoroutes en vue large (sinon des fils de 0,2 px à z5).
        w = Math.max(
          core * grow * thin,
          group === 'motorway' ? (Z.motorwayMin ?? 0) * (1 - smooth(9, 11, z)) : 0,
        ),
        edge = casing
          ? (M.casing ?? 1) * smooth(10, 14, z) + Math.max(0, widthAt(expr, z) - core) * smooth(11, 14, z)
          : 0;
      out.push(z, Math.round((w + edge) * 100) / 100);
    }
    return out;
  }

  function HCStyleFromParams(base, params, mode = 'day') {
    const M = { ...LEGACY.map, ...(params?.map || {}) },
      P = M[mode] || M.day,
      widths = { ...LEGACY.map.width, ...(M.width || {}) };
    const style = JSON.parse(JSON.stringify(base));
    for (const layer of style.layers) {
      const id = layer.id,
        paint = (layer.paint = layer.paint || {});
      if (layer.type === 'background') paint['background-color'] = P.ground;
      else if (layer['source-layer'] === 'water' && layer.type === 'fill') paint['fill-color'] = P.water;
      else if (layer['source-layer'] === 'park' || /landcover_(wood|grass)/.test(id)) {
        if (layer.type === 'fill') paint['fill-color'] = P.park;
      } else if (layer['source-layer'] === 'landuse' && layer.type === 'fill') paint['fill-color'] = P.ground;
      else if (layer['source-layer'] === 'building' && layer.type.startsWith('fill')) {
        const fill = layer.type === 'fill';
        paint[fill ? 'fill-color' : 'fill-extrusion-color'] = P.building;
        if (M.buildingOpacity != null)
          paint[fill ? 'fill-opacity' : 'fill-extrusion-opacity'] = M.buildingOpacity;
      } else if (layer['source-layer'] === 'transportation' && layer.type === 'line') {
        if (/rail|path|pedestrian/.test(id)) continue;
        const casing = /casing/.test(id),
          factor = widths[widthGroup(id)] ?? 1;
        paint['line-color'] = roadColor(P, casing ? 1 : 0);
        if (paint['line-width'] !== undefined) {
          if (M.zoomShape) paint['line-width'] = zoomShaped(paint['line-width'], id, casing, factor, M, base);
          else {
            if (factor !== 1) paint['line-width'] = mapStops(paint['line-width'], (v) => v * factor);
          }
          // Route visible sous le tracé de guidage : largeur au moins égale à celle du tracé à ce zoom,
          // plus une marge proportionnelle au tracé (plus grande pour les grands axes).
          if (M.underRoute)
            paint['line-width'] = underRoute(
              paint['line-width'],
              M.underRoute,
              widthGroup(id),
              params?.route,
            );
          // Les liserés du style de base font moins de 1 px : rien ne se détache sans cet ajout.
          if (casing && !M.zoomShape) paint['line-width'] = widen(paint['line-width'], M.casing);
        }
        // Vue large : routes secondaires masquées, rues absentes (hiérarchie façon Waze / Apple Plans).
        if (M.zoomShape) {
          const group = widthGroup(id),
            from =
              group === 'secondary'
                ? (M.zoomShape.secondaryFrom ?? 9)
                : group === 'primary'
                  ? (M.zoomShape.primaryFrom ?? 6)
                  : null;
          if (from) layer.minzoom = Math.max(layer.minzoom ?? 0, from);
        }
        if (paint['line-opacity'] !== undefined) paint['line-opacity'] = /tunnel/.test(id) ? 0.6 : 1;
      } else if (id === 'road_area_pattern') {
        // Zones piétonnes hachurées : inutiles au volant, et le motif blanc ressort la nuit.
        paint['fill-opacity'] = 0;
      } else if (layer.type === 'symbol') {
        if (M.pois === false && layer['source-layer'] === 'poi') {
          layer.layout = { ...(layer.layout || {}), visibility: 'none' };
          continue;
        }
        if (paint['text-color'] !== undefined) paint['text-color'] = P.label;
        if (paint['text-halo-color'] !== undefined) paint['text-halo-color'] = P.halo;
        if (M.labelScale !== 1 && layer.layout?.['text-size'] !== undefined)
          layer.layout['text-size'] = mapStops(layer.layout['text-size'], (v) => v * M.labelScale);
      }
    }
    // Tirets blancs au centre des grands axes (marquage au sol, comme la carte éditeur de Waze) :
    // une couche ajoutée au-dessus de chaque chaussée d'autoroute, voie rapide ou nationale.
    if (M.laneDashes) {
      const D = M.laneDashes === true ? {} : M.laneDashes,
        color =
          (mode === 'night' ? D.night : D.day) ||
          (mode === 'night' ? 'rgba(255,255,255,0.35)' : 'rgba(255,255,255,0.9)');
      for (let i = style.layers.length - 1; i >= 0; i--) {
        const l = style.layers[i];
        if (
          l.type !== 'line' ||
          l['source-layer'] !== 'transportation' ||
          /casing|link|rail|tunnel/.test(l.id)
        )
          continue;
        // D.classes : classes qui portent des tirets (défaut : autoroutes, voies rapides, nationales).
        const classes = D.classes || ['motorway', 'trunk', 'primary'];
        if (
          !(
            /motorway|trunk_primary/.test(l.id) ||
            (classes.includes('secondary') && /secondary_tertiary/.test(l.id))
          )
        )
          continue;
        style.layers.splice(i + 1, 0, {
          id: l.id + '_dash',
          type: 'line',
          source: l.source,
          'source-layer': 'transportation',
          minzoom: D.minzoom ?? 13.5,
          filter: [
            'all',
            l.filter || true,
            ['!=', ['get', 'ramp'], 1],
            ['match', ['get', 'class'], classes, true, false],
          ],
          layout: { 'line-join': 'round' },
          paint: {
            'line-color': color,
            // D.width : épaisseur à z14 (défaut 1), doublée environ à z18.
            'line-width': [
              'interpolate',
              ['linear'],
              ['zoom'],
              11,
              (D.width ?? 1) * 0.6,
              14,
              D.width ?? 1,
              18,
              (D.width ?? 1) * 2.2,
            ],
            'line-dasharray': [3, 3],
            // D.fade : apparition en fondu sur ce nombre de niveaux de zoom après minzoom.
            ...(D.fade
              ? {
                  'line-opacity': [
                    'interpolate',
                    ['linear'],
                    ['zoom'],
                    D.minzoom ?? 13.5,
                    0,
                    (D.minzoom ?? 13.5) + D.fade,
                    1,
                  ],
                }
              : {}),
          },
        });
      }
    }
    return style;
  }

  function HCClassedStyle(base, mode = 'day') {
    return HCStyleFromParams(base, LEGACY, mode);
  }

  // Variables CSS de l'interface à partir de params.ui (jour ou nuit). Les clés absentes restent absentes :
  // la feuille de style garde alors ses valeurs par défaut.
  function HCTokensFromParams(params, mode = 'day') {
    const ui = params?.ui || {},
      colors = { ...(ui.day || {}), ...(mode === 'night' ? ui.night || {} : {}) },
      out = {};
    const kebab = (k) => k.replace(/[A-Z]/g, (c) => '-' + c.toLowerCase());
    for (const [k, v] of Object.entries(colors)) out['--hc-' + kebab(k)] = v;
    for (const k of [
      'font',
      'textScale',
      'radius',
      'radiusLarge',
      'shadow',
      'lift',
      'bannerBlur',
      'iconScale',
    ]) {
      if (ui[k] === undefined) continue;
      const unit = ['radius', 'radiusLarge', 'bannerBlur'].includes(k) ? 'px' : '';
      out['--hc-' + kebab(k)] = typeof ui[k] === 'number' ? ui[k] + unit : ui[k];
    }
    const route = params?.route?.[mode] || params?.route?.day;
    if (route) {
      out['--hc-route'] = route.color;
      out['--hc-route-casing'] = route.casing;
    }
    return out;
  }

  root.HCStyleFromParams = HCStyleFromParams;
  root.HCTokensFromParams = HCTokensFromParams;
  root.HCClassedStyle = HCClassedStyle;
  root.HCLegacyParams = LEGACY;
  root.HCClassedPalettes = { day: LEGACY.map.day, night: LEGACY.map.night };
  // Véhicule (position) : flèche posée sur la route, ou pastille en relief vue en perspective selon
  // l'inclinaison de la caméra (dessus aplati, tranche, ombre au sol, chevron couché). Partagé labo / app.
  function HCVehicleSvg(shape = 'pastille3d', size = 64, pitch = 50, accent = '#1F5BFF') {
    if (shape !== 'pastille3d')
      return `<svg width="${size}" height="${size}" viewBox="0 0 44 44"><path d="M22 4 L37 38 L22 30 L7 38 Z" fill="#fff" stroke="#0b0f17" stroke-width="3" stroke-linejoin="round"/><path d="M22 10 L32 33 L22 27 L12 33 Z" fill="${accent}"/></svg>`;
    const k = Math.cos((pitch * Math.PI) / 180),
      r = 26,
      ry = Math.max(8, r * k),
      t = 7 * Math.sin((pitch * Math.PI) / 180),
      cy = 30,
      tip = cy - ry * 0.73,
      base = cy + ry * 0.5,
      notch = cy + ry * 0.2;
    return `<svg width="${size}" height="${size}" viewBox="0 0 64 64" style="overflow:visible" aria-label="Position sur la route">
      <ellipse cx="32" cy="${cy + t + ry * 0.35}" rx="${r + 3}" ry="${ry * 0.8 + 3}" fill="rgba(8,16,32,.28)" style="filter:blur(3px)"/>
      <path d="M${32 - r} ${cy} v${t} a${r} ${ry} 0 0 0 ${2 * r} 0 v${-t} z" fill="#C9D3E3"/>
      <ellipse cx="32" cy="${cy}" rx="${r}" ry="${ry}" fill="#fff"/>
      <path d="M32 ${tip} L45 ${base} L32 ${notch} L19 ${base} Z" fill="${accent}" stroke-linejoin="round"/>
    </svg>`;
  }
  root.HCVehicleSvg = HCVehicleSvg;
  root.HCRouteWidthExpr = HCRouteWidthExpr;
  root.HCRouteWidthAt = HCRouteWidthAt;
  root.HCTrafficStyle = HCTrafficStyle;
  // Styles de l'app : paramètres validés au labo (hc-params.js, HCParams) ; à défaut, l'ancien style classé.
  if (root.HCMapStyle) {
    const P = root.HCParams;
    root.HCMapStyleDay = P
      ? HCStyleFromParams(root.HCMapStyle, P, 'day')
      : HCClassedStyle(root.HCMapStyle, 'day');
    root.HCMapStyleNight = P
      ? HCStyleFromParams(root.HCMapStyle, P, 'night')
      : HCClassedStyle(root.HCMapStyle, 'night');
  }
  if (typeof module !== 'undefined')
    module.exports = {
      HCStyleFromParams,
      HCTokensFromParams,
      HCClassedStyle,
      HCRouteWidthExpr,
      HCRouteWidthAt,
      HCTrafficStyle,
      LEGACY,
    };
})(typeof window !== 'undefined' ? window : globalThis);
