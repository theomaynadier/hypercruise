// Généré par tools/lab/to-app.cjs depuis lab/variants/hc-2027.json : ne pas modifier à la main.
window.HCParams = {
  "name": "Hypercruise 2027 · retenue",
  "description": "Assemblage des choix de Théo objet par objet (2026-11-17) : routes aux couleurs de la marque façon éditeur Waze, rues blanches à contour fin sur fond gris doux (4b), tirets centraux, péage de la même couleur que l'autoroute, voie rapide turquoise, bandeau bleu nuit profond, tracé à halo et véhicule en pastille en relief (suit l'inclinaison), interface en verre clair, police Jakarta, nuit bleutée. À valider dans le labo avant toute intégration. Routes élargies sous le tracé proportionnellement à sa largeur (autoroute 32 %, nationale 26 %, départementale 20 %, rue 22 % de chaque côté), nationales bleu ciel, halo réduit.",
  "map": {
    "day": {
      "ground": "#E8EBEF",
      "water": "#A9D6F2",
      "park": "#C9F0D1",
      "building": "#DDE1E6",
      "label": "#4A4F57",
      "halo": "#FFFFFF",
      "toll": [
        "#A98BFF",
        "#9677F2"
      ],
      "freeway": [
        "#A98BFF",
        "#9677F2"
      ],
      "trunk": [
        "#19C3C3",
        "#12B0B0"
      ],
      "primary": [
        "#62BEFF",
        "#4AAAF0"
      ],
      "secondary": [
        "#2EE6A0",
        "#22D190"
      ],
      "tertiary": [
        "#FFD45C",
        "#F0C24A"
      ],
      "street": [
        "#F7F8FA",
        "#C9CFD7"
      ],
      "service": [
        "#F1F3F5",
        "#D9DDE3"
      ],
      "ramp": [
        "#F7F8FA",
        "#C9CFD7"
      ]
    },
    "night": {
      "ground": "#121A26",
      "water": "#16324F",
      "park": "#13261E",
      "building": "#1A2230",
      "label": "#C3CDD9",
      "halo": "#121A26",
      "toll": [
        "#8C74E0",
        "#3A2F66"
      ],
      "freeway": [
        "#8C74E0",
        "#3A2F66"
      ],
      "trunk": [
        "#16A3A3",
        "#0B4848"
      ],
      "primary": [
        "#3388D6",
        "#173E66"
      ],
      "secondary": [
        "#1FA87A",
        "#0D4A36"
      ],
      "tertiary": [
        "#B39A3E",
        "#4A3F18"
      ],
      "street": [
        "#2C3746",
        "#1A222D"
      ],
      "service": [
        "#232C38",
        "#1A222D"
      ],
      "ramp": [
        "#3A4554",
        "#1A222D"
      ]
    },
    "width": {
      "motorway": 1.5,
      "primary": 1.35,
      "secondary": 1.25,
      "street": 1,
      "service": 0.7
    },
    "casing": 1.2,
    "labelScale": 1.15,
    "pois": false,
    "buildingOpacity": 0.7,
    "laneDashes": true,
    "underRoute": {
      "minzoom": 14,
      "margin": {
        "motorway": 0.32,
        "primary": 0.26,
        "secondary": 0.2,
        "street": 0.22
      }
    }
  },
  "route": {
    "day": {
      "color": "#1F5BFF",
      "casing": "#FFFFFF"
    },
    "night": {
      "color": "#4D8BFF",
      "casing": "#E8EEF8"
    },
    "width": 18,
    "casingWidth": 3.5,
    "glow": {
      "color": "rgba(31,91,255,0.28)",
      "width": 5
    }
  },
  "camera": {
    "pitch": 52,
    "zoomCity": 16.8,
    "zoomRoad": 15.4,
    "zoomMotorway": 14.2
  },
  "ui": {
    "day": {
      "bannerBg": "#0E1A2E",
      "bannerBg2": "#1B2B45",
      "bannerEdge": "rgba(255,255,255,0.12)",
      "bannerShadow": "0 14px 34px rgba(8,16,32,0.35)",
      "bannerFg": "#FFFFFF",
      "bannerSub": "#9FB0C8",
      "surface": "rgba(255,255,255,0.80)",
      "surface2": "#F3F6FA",
      "text": "#142337",
      "text2": "#66758C",
      "line": "#E9EEF5",
      "accent": "#0068ED",
      "accentDeep": "#0052BD",
      "accentFg": "#FFFFFF",
      "eco": "#00D991",
      "ecoInk": "#08795C",
      "toll": "#B26A00",
      "danger": "#E5484D",
      "surfaceBlur": "22px",
      "cardBorder": "rgba(20,35,55,0.08)",
      "cardSelectedBorder": "1.5px solid #00D991",
      "cardSelectedBg": "rgba(0,217,145,0.08)",
      "cardSelectedShadow": "0 8px 22px rgba(0,140,95,0.16)",
      "buttonRadius": "999px",
      "quickBg": "rgba(255,255,255,0.7)"
    },
    "night": {
      "bannerBg": "#0A1322",
      "bannerBg2": "#14223A",
      "surface": "rgba(20,28,40,0.82)",
      "surface2": "#1C2738",
      "text": "#EEF3FA",
      "text2": "#9AA8BC",
      "line": "#2A3648",
      "ecoInk": "#3BE3A6",
      "surfaceBlur": "22px",
      "cardBorder": "rgba(255,255,255,0.08)",
      "cardSelectedBg": "rgba(0,217,145,0.12)",
      "quickBg": "rgba(255,255,255,0.06)"
    },
    "font": "Jakarta",
    "textScale": 1,
    "radius": 20,
    "radiusLarge": 32,
    "shadow": "0 10px 30px rgba(20,35,55,0.14)",
    "lift": "0 0 0",
    "bannerBlur": 16,
    "vehicle": {
      "shape": "pastille3d",
      "size": 64
    }
  },
  "traffic": {
    "slow": "#FF7A1A",
    "jam": "#E5304A",
    "slowEdge": "#E0640C",
    "jamEdge": "#C21F3A"
  },
  "source": "lab/variants/hc-2027.json"
};
