// Rendement (€ gagnés par heure perdue) entre les points du banc 0.8.75 et le choix selon la valeur du temps.
// node research/modele-conso/rendement-banc.cjs   (durées = modèle actuel, pessimistes sur petites routes)
const trips = {
  'pau-biarritz': [[75.5, 24.48, 10.9, 'Rapide'], [91.5, 21.77, 8.5, 'Compromis'], [106.3, 20.15, 6.8, 'Compromis'],
    [120.0, 18.17, 5.2, 'Compromis'], [135.7, 15.85, 3.2, 'Compromis'], [147.4, 9.90, 0, 'gratuit'],
    [150.7, 9.56, 0, 'Éco'], [161.8, 8.89, 0, 'Extremiling']],
  'pau-valdurenque': [[184.3, 46.14, 15.5, 'Rapide'], [191.4, 42.27, 13.8, 'Compromis'], [263.7, 25.02, 1.7, 'Compromis'],
    [268.4, 23.02, 0, 'Éco'], [318.1, 21.08, 0, 'Extremiling']],
};
for (const [name, pts] of Object.entries(trips)) {
  console.log('\n' + name);
  for (let i = pts.length - 1; i > 0; i--) {
    const [t1, c1] = pts[i], [t0, c0, , l0] = pts[i - 1];
    console.log(`  ${pts[i][3]} ${t1} min → ${l0} ${t0} min : payer ${(c0 - c1).toFixed(2)} € pour gagner ${(t1 - t0).toFixed(1)} min = ${((c0 - c1) / ((t1 - t0) / 60)).toFixed(1)} €/h`);
  }
  for (const v of [5, 10, 15, 20, 30]) {
    const best = pts.reduce((b, p) => (p[1] + v * p[0] / 60 < b[1] + v * b[0] / 60 ? p : b));
    console.log(`  temps à ${v} €/h → ${best[3]} ${best[0]} min, ${best[1]} € (péage ${best[2]} €)`);
  }
}
