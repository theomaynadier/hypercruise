#!/usr/bin/env node
/*
 * Outil ponctuel (refonte 2027) : remplace les couleurs de nuit écrites en dur dans les règles
 * `body[data-theme='night']` de design.css par les jetons de la palette (--hc-*), classées par teinte
 * et luminosité. Les ambres (radars, alertes) et les couleurs avec transparence sont gardés.
 *   node tools/screens/night-tokens.cjs app/assets/design.css
 */
'use strict';
const fs = require('fs');
const file = process.argv[2];
const css = fs.readFileSync(file, 'utf8');

function hsl(hex) {
  let h = hex.slice(1);
  if (h.length === 3) h = [...h].map((c) => c + c).join('');
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
  const max = Math.max(r, g, b),
    min = Math.min(r, g, b),
    l = (max + min) / 2,
    d = max - min;
  const s = d === 0 ? 0 : d / (1 - Math.abs(2 * l - 1));
  let hue = 0;
  if (d) {
    if (max === r) hue = 60 * (((g - b) / d) % 6);
    else if (max === g) hue = 60 * ((b - r) / d + 2);
    else hue = 60 * ((r - g) / d + 4);
  }
  return { h: (hue + 360) % 360, s, l };
}

function token(hex, prop) {
  if (hex.length !== 4 && hex.length !== 7) return null;
  if (/^#fff(fff)?$/i.test(hex)) return null;
  const { h, s, l } = hsl(hex);
  const background = /background|^border|box-shadow|fill/.test(prop);
  if (h >= 20 && h <= 60 && s > 0.25) return null; // ambres : alertes, radars
  if (h >= 330 || h < 20) return null; // rouges : danger
  if (h >= 140 && h <= 180 && s > 0.3) {
    if (l < 0.35) return 'color-mix(in srgb, var(--hc-eco) 16%, transparent)';
    return 'var(--hc-eco-ink)';
  }
  if (s > 0.55 && h >= 190 && h <= 225 && l > 0.35 && l < 0.85) return background ? 'var(--hc-accent)' : 'var(--hc-accent)';
  if (l < 0.14) return 'var(--hc-page, #0d0a1d)';
  if (l < 0.21) return 'var(--hc-surface)';
  if (l < 0.33) return background ? 'var(--hc-surface2)' : 'var(--hc-text2)';
  if (l < 0.5) return background && !/^border/.test(prop) ? 'var(--hc-surface2)' : 'var(--hc-line)';
  if (l < 0.78) return 'var(--hc-text2)';
  return 'var(--hc-text)';
}

let changed = 0;
const out = css.replace(/([^{}]+)\{([^{}]*)\}/g, (rule, selector, body) => {
  if (!selector.includes("data-theme='night'")) return rule;
  const next = body.replace(/([\w-]+)\s*:\s*([^;]+);/g, (decl, prop, value) => {
    const v = value.replace(/#[0-9a-fA-F]{3,8}\b/g, (hex) => {
      const t = token(hex, prop);
      if (t) changed++;
      return t || hex;
    });
    return prop + ': ' + v + ';';
  });
  return selector + '{' + next + '}';
});
fs.writeFileSync(file, out);
console.log(changed + ' couleurs de nuit remplacées par des jetons dans ' + file);
