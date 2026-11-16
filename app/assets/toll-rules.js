/* National collection rules. Prices are published cells, never €/km guesses. */
(function (root) {
  'use strict';
  function parisTime(stamp) {
    const p = Object.fromEntries(
      new Intl.DateTimeFormat('en-GB', {
        timeZone: 'Europe/Paris',
        year: 'numeric',
        month: '2-digit',
        day: '2-digit',
        weekday: 'short',
        hour: '2-digit',
        minute: '2-digit',
        hourCycle: 'h23',
      })
        .formatToParts(new Date(stamp))
        .map((x) => [x.type, x.value]),
    );
    return {
      date: p.year + '-' + p.month + '-' + p.day,
      day: ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'].indexOf(p.weekday),
      minute: +p.hour * 60 + +p.minute,
      year: +p.year,
    };
  }
  function holidays(y) {
    const a = y % 19,
      b = Math.floor(y / 100),
      c = y % 100,
      d = Math.floor(b / 4),
      e = b % 4,
      f = Math.floor((b + 8) / 25),
      g = Math.floor((b - f + 1) / 3),
      h = (19 * a + b - d - g + 15) % 30,
      i = Math.floor(c / 4),
      k = c % 4,
      l = (32 + 2 * e + 2 * i - h - k) % 7,
      m = Math.floor((a + 11 * h + 22 * l) / 451),
      month = Math.floor((h + l - 7 * m + 114) / 31),
      day = ((h + l - 7 * m + 114) % 31) + 1,
      stamp = Date.UTC(y, month - 1, day),
      out = new Set(
        ['01-01', '05-01', '05-08', '07-14', '08-15', '11-01', '11-11', '12-25'].map((s) => y + '-' + s),
      );
    for (const n of [1, 39, 50]) out.add(new Date(stamp + n * 864e5).toISOString().slice(0, 10));
    return out;
  }
  const days = ['dimanche', 'lundi', 'mardi', 'mercredi', 'jeudi', 'vendredi', 'samedi'];
  function scheduleMatch(text, t) {
    text = text
      .toLowerCase()
      .replace(/\s+/g, ' ')
      .replace(/, (?=de \d)/g, ' ');
    const bank = holidays(t.year).has(t.date);
    for (const clause of text.split(/, | et (?=du |les |le )/)) {
      const parts = clause.split(' et de ');
      for (const [partIndex, fragment] of parts.entries()) {
        const part = partIndex ? clause.split(/de ?\d/)[0] + ' de ' + fragment : fragment;
        const match = /(\d{1,2})h(?:(\d{1,2}))?\s*[àa]\s*(\d{1,2})h(?:(\d{1,2}))?/.exec(part);
        if (!match) continue;
        let allowed = [];
        if (/tous les jours/.test(part)) allowed = [0, 1, 2, 3, 4, 5, 6];
        else {
          const range = /du (\w+) au (\w+)/.exec(part);
          if (range) {
            let a = days.indexOf(range[1]),
              b = days.indexOf(range[2]);
            for (let j = 0; j < 7; j++) if ((j - a + 7) % 7 <= (b - a + 7) % 7) allowed.push(j);
          } else for (let j = 0; j < 7; j++) if (part.includes(days[j])) allowed.push(j);
          if (bank && part.includes('féri')) allowed.push(t.day);
        }
        if (!allowed.includes(t.day)) continue;
        if (bank && !/féri|tous les jours|dimanche/.test(part)) continue;
        const from = +match[1] * 60 + +(match[2] || 0),
          to = +match[3] * 60 + +(match[4] || 0);
        if (t.minute >= from && t.minute <= to) return true;
      }
    }
    return false;
  }
  function evaluate(events, route, options, D) {
    const charges = [],
      covered = [],
      total = route.cumulative.at(-1),
      departure =
        options.departureTime ?? (options.asOf ? Date.parse(options.asOf + 'T10:00:00Z') : Date.now()),
      used = new Set();
    let entry = null;
    const source = (id) =>
      D.sources?.find((s) => s.id === id)?.url || (id?.startsWith('https://') ? id : D.priceSource);
    function add(label, cents, from, to, src, kind = 'closed', key = null, timeDependent = false) {
      if (!Number.isFinite(cents) || cents < 0) return false;
      charges.push({ label, cents, from, to, source: source(src), kind, key, timeDependent });
      covered.push([from - 650, to + 650]);
      return true;
    }
    function instant(e) {
      let fraction = e.distance / total;
      const segs = route.roads?.segments || [],
        sum = segs.reduce((v, s) => v + (s.baseSeconds || 0), 0);
      if (sum > 0) {
        const edgeDistance = e.distance * (segs.at(-1).to / total);
        let elapsed = 0;
        for (const s of segs) {
          if (edgeDistance >= s.to) elapsed += s.baseSeconds || 0;
          else if (edgeDistance > s.from) {
            elapsed += ((s.baseSeconds || 0) * (edgeDistance - s.from)) / (s.to - s.from || 1);
            break;
          } else break;
        }
        fraction = elapsed / sum;
      }
      return parisTime(departure + (route.seconds || 0) * fraction * 1000);
    }
    function rate(e) {
      const t = instant(e);
      if (e.schedule === 'A14')
        return t.day >= 1 &&
          t.day <= 5 &&
          !holidays(t.year).has(t.date) &&
          ((t.minute >= 600 && t.minute < 960) || t.minute >= 1260 || t.minute < 360)
          ? 660
          : 1080;
      if (e.schedule === 'A355') {
        const row = (D.timeSchedules?.A355 || []).find(
          (r) =>
            r.Trajet?.includes(e.scheduleFacility === 'lateral' ? 'Latérale' : 'Barrière') &&
            scheduleMatch(r['plage horaire'] || '', t),
        );
        return row ? Math.round(Number(row.Tarif_TTC.replace(',', '.')) * 100) : null;
      }
      if (e.schedule === 'PONT_RE') {
        const md = t.date.slice(5),
          special = [
            '2026-05-13',
            '2026-05-14',
            '2026-05-15',
            '2026-05-16',
            '2026-05-17',
            '2026-05-22',
            '2026-05-23',
            '2026-05-24',
            '2026-05-25',
          ];
        return (md >= '06-15' && md <= '09-15') || special.includes(t.date)
          ? 1600
          : md >= '11-15' || md <= '03-01'
            ? 400
            : 800;
      }
      return e.summerCents && t.date.slice(5) >= '06-15' && t.date.slice(5) <= '09-15'
        ? e.summerCents
        : e.cents;
    }
    for (let i = 0; i < events.length; i++) {
      if (used.has(i)) continue;
      const e = events[i];
      if (e.matrixNetwork) {
        const group = [e];
        let j = i + 1;
        while (j < events.length && events[j].matrixNetwork === e.matrixNetwork) {
          group.push(events[j]);
          j++;
        }
        const last = group.at(-1),
          key = [e.key, last.key].sort().join('~'),
          price =
            group.length > 1 && e.key !== last.key
              ? D.pricesCents[key]
              : group.find((x) => Number.isFinite(x.defaultCents))?.defaultCents;
        if (!Number.isFinite(price))
          return { error: 'Tarif du parcours de ce réseau à confirmer', charges, covered };
        add(
          e.label + (group.length > 1 ? ' → ' + last.label : ''),
          price,
          e.distance,
          last.distance,
          D.pairSources?.[key] || e.source || 'SAPN.pdf',
          'closed',
        );
        covered[covered.length - 1] = [
          e.distance - (e.barrier ? 5000 : 650),
          last.distance + (last.barrier ? 5000 : 650),
        ];
        i = j - 1;
        continue;
      }
      if (e.kind === 'zone') {
        const group = [];
        for (let j = i; j < events.length; j++)
          if (
            events[j].kind === 'zone' &&
            events[j].zone === e.zone &&
            events[j].distance - e.distance < 15000
          ) {
            group.push(events[j]);
            used.add(j);
          }
        const sides = new Set(group.map((x) => x.side)),
          price = sides.size > 1 ? e.transitCents : e.side === 'west' ? e.westCents : e.eastCents;
        add(e.label.split(' · ')[0], price, e.distance, group.at(-1).distance, e.source, 'closed');
        continue;
      }
      if (e.kind === 'duplex') {
        let end = i + 1;
        while (end < events.length && events[end].kind === 'duplex') end++;
        const last = events[end - 1];
        if (!last || end - i < 2 || last.duplexNode === e.duplexNode)
          return { error: 'Entrée ou sortie du Duplex A86 manquante', charges, covered };
        const t = instant(e),
          bank = holidays(t.year).has(t.date),
          day =
            bank || t.day === 0
              ? 'dimanches+fêtes'
              : holidays(t.year).has(
                    new Date(Date.parse(t.date + 'T12:00:00Z') + 864e5).toISOString().slice(0, 10),
                  )
                ? 'veilles de fêtes'
                : t.date.slice(5, 7) === '08' && t.day > 0 && t.day < 6
                  ? 'jours ouvrables août'
                  : days[t.day],
          column =
            { RUEIL: 'Rueil', VAUCRESSON: 'Vaucresson', VELIZY: 'Vélizy' }[e.duplexNode] +
            '_' +
            { RUEIL: 'Rueil', VAUCRESSON: 'Vaucresson', VELIZY: 'Vélizy' }[last.duplexNode],
          minute = (v) => {
            const m = /(\d+)H(\d+)?/.exec(v);
            return m ? +m[1] * 60 + +(m[2] || 0) : NaN;
          },
          row = (D.timeSchedules?.A86 || []).find(
            (r) =>
              r.Type_jour?.toLowerCase() === day &&
              r.paiement_badge === 'non' &&
              t.minute >= minute(r['Heure_début']) &&
              t.minute < minute(r.heure_fin),
          );
        const cents = row?.[column] ? Math.round(Number(row[column].replace(',', '.')) * 100) : null;
        if (cents == null) return { error: 'Tarif horaire du Duplex A86 indisponible', charges, covered };
        add(
          'Duplex A86 · ' + e.duplexNode + ' → ' + last.duplexNode,
          cents,
          e.distance,
          last.distance,
          e.source,
          'closed',
          e.key,
          true,
        );
        i = end - 1;
        continue;
      }
      if (e.kind === 'unsupported') return { error: 'Tarif de ce réseau indisponible', charges, covered };
      if (e.kind === 'open') {
        const cents = rate(e);
        if (!add(e.label, cents, e.distance, e.distance, e.source, 'open', e.key, !!e.schedule))
          return { error: 'Tarif horaire indisponible', charges, covered };
        continue;
      }
      if (e.kind === 'choice' && !entry) {
        add(e.label, e.openCents, e.distance, e.distance, 'Tarifs_ASF.txt', 'open', e.key);
        continue;
      }
      if (!entry) {
        if (e.kind === 'closedExit' && Number.isFinite(e.defaultCents)) {
          add(e.label, e.defaultCents, e.distance, e.distance, e.source, 'open', e.key);
          continue;
        }
        entry = e;
        continue;
      }
      const pairs = (entry.alternateKeys || [entry.key])
        .flatMap((a) => (e.alternateKeys || [e.key]).map((b) => [a, b].sort().join('~')))
        .filter((key) => Number.isFinite(D.pricesCents[key]));
      const key = pairs[0],
        price = D.pricesCents[key];
      if (pairs.length !== 1 || !Number.isFinite(price))
        return { error: 'Couple entrée / sortie non tarifé', charges, covered };
      add(entry.label + ' → ' + e.label, price, entry.distance, e.distance, D.pairSources?.[key]);
      entry = null;
    }
    return { error: entry ? 'Entrée ou sortie de péage manquante' : null, charges, covered };
  }
  root.HCTollRules = { evaluate, parisTime, holidays, scheduleMatch };
  if (typeof module !== 'undefined') module.exports = root.HCTollRules;
})(typeof window !== 'undefined' ? window : globalThis);
