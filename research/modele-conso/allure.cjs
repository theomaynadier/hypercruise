// À quelle vitesse rouler selon la valeur du temps v (€/h) ?  Coût par km = p·f(V) + v/V.
// node research/modele-conso/allure.cjs
const p = 1.75, m = 1300, g = 9.81, Crr = 0.012, k = 0.39, Paux = 700, EL = 36e6;
const gears = [8, 15, 23, 31, 40], Vd = 1.9e-3, etaT = 0.92, rpmMin = 1250;
const fmep = (n) => (0.97 + 0.15 * n / 1000 + 0.05 * (n / 1000) ** 2) * 1e5;
const rpm = (V) => { for (let i = gears.length - 1; i >= 0; i--) { const r = V / gears[i] * 1000; if (r >= rpmMin) return r; } return rpmMin; };
function willans(B) {
  const raw = (V, e) => { const v = V / 3.6, n = rpm(V); return ((m * g * Crr + k * v * v) * v / etaT + Paux + fmep(n) * Vd * n / 120) / e / v / EL; };
  let lo = 0.05, hi = 0.95; for (let i = 0; i < 60; i++) { const mid = (lo + hi) / 2; raw(75, mid) * 1000 > B / 100 ? lo = mid : hi = mid; }
  const e = (lo + hi) / 2; return (V) => raw(V, e) * 1000; // L/km
}
function constant(B) {
  const vr = 75 / 3.6, eta = 1e5 * (m * g * Crr + k * vr * vr + Paux / vr) / (B * EL);
  return (V) => { const v = V / 3.6; return (m * g * Crr + k * v * v + Paux / v) * 1000 / (eta * EL); };
}
const best = (f, v, vmax) => { let b = [0, 1e9]; for (let V = 40; V <= vmax; V++) { const c = p * f(V) + v / V; if (c < b[1]) b = [V, c]; } return b[0]; };
for (const [name, mk] of [['Willans (régime)', willans], ['actuel (rendement constant)', constant]]) {
  for (const B of [3.5, 6]) {
    const f = mk(B);
    console.log(`\n${name}, ${B} L/100 à 75 km/h — vitesse rentable (km/h) selon la valeur du temps, sans limite légale :`);
    console.log('  v (€/h) : ' + [3, 5, 8, 10, 15, 20, 30, 50].map((v) => `${v}→${best(f, v, 130)}`).join('  '));
    console.log('  Rendement de chaque palier (€ gagnés par heure perdue, sur 100 km) :');
    for (const [a, b] of [[130, 120], [130, 110], [120, 110], [110, 100], [110, 90], [90, 80], [80, 70], [70, 60]]) {
      const euros = p * (f(a) - f(b)) * 100, h = 100 / b - 100 / a;
      console.log(`    ${a}→${b} : ${euros.toFixed(2)} € pour +${(h * 60).toFixed(1)} min = ${(euros / h).toFixed(1)} €/h`);
    }
  }
}
