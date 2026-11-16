/* Posted limits are display metadata, separate from target driving speeds. */
(function (root) {
  'use strict';
  function tagMap(text) {
    const out = {};
    if (typeof text !== 'string') return out;
    const re = /(?:^|\s)([\w:.-]+)=([^=]*?)(?=\s+[\w:.-]+=|$)/g;
    let m;
    while ((m = re.exec(text))) out[m[1]] = m[2].trim();
    return out;
  }
  function number(value) {
    if (typeof value !== 'string') return null;
    const symbolic = { 'FR:urban': 50, 'FR:zone30': 30, 'FR:zone20': 20 };
    if (symbolic[value] != null) return symbolic[value];
    const m = /^(\d+(?:\.\d+)?)\s*(?:_?)(km\/h|kmh|kph|mph)?$/i.exec(value);
    if (!m) return null;
    const n = +m[1] * (m[2]?.toLowerCase() === 'mph' ? 1.609344 : 1);
    return n >= 5 && n <= 150 ? Math.round(n) : null;
  }
  function resolve(text) {
    const t = tagMap(text),
      direction = t.reversedirection === 'yes' ? 'backward' : 'forward',
      unknown = (reason) => ({ value: null, source: 'osm-rd5', reason, direction });
    if (t['maxspeed:variable'] && t['maxspeed:variable'] !== 'no') return unknown('variable');
    if (
      t['maxspeed:conditional'] ||
      t['maxspeed:' + direction + ':conditional'] ||
      t['maxspeed:lanes:conditional'] ||
      t['maxspeed:lanes:' + direction + ':conditional']
    )
      return unknown('conditional');
    const lanes = t['maxspeed:lanes:' + direction] ?? t['maxspeed:lanes'];
    if (lanes) {
      const values = lanes.split('|').map((v) => number(v.trim()));
      if (values.some((v) => v === null) || new Set(values).size !== 1) return unknown('different-lanes');
      return { value: values[0], source: 'osm-rd5', direction, rule: 'lanes' };
    }
    const keys = [
      'maxspeed:motorcar:' + direction,
      'maxspeed:motor_vehicle:' + direction,
      'maxspeed:' + direction,
      'maxspeed:motorcar',
      'maxspeed:motor_vehicle',
      'maxspeed',
    ];
    for (const key of keys)
      if (t[key] != null) {
        const value = number(t[key]);
        return value === null
          ? unknown('unresolved-value')
          : { value, source: 'osm-rd5', direction, rule: key };
      }
    const zone = t['zone:maxspeed'];
    if (zone) {
      const value = number(zone.replace(/^FR:(?=\d)/, ''));
      if (value !== null) return { value, source: 'osm-rd5', direction, rule: 'zone:maxspeed' };
    }
    for (const key of ['maxspeed:type', 'source:maxspeed'])
      if (['FR:urban', 'FR:zone30', 'FR:zone20'].includes(t[key]))
        return { value: number(t[key]), source: 'osm-rd5', direction, rule: key };
    return unknown('missing');
  }
  function parse(tags) {
    return resolve(tags).value;
  }
  function comfort(tags) {
    let cap = Infinity;
    if (/(?:^|\s)junction=(?:roundabout|circular)(?:\s|$)/.test(tags)) cap = 25;
    else if (/(?:^|\s)(?:highway=living_street|living_street=yes)(?:\s|$)/.test(tags)) cap = 20;
    else if (
      /(?:^|\s)lanes=(?:1|1\.5)(?:\s|$)/.test(tags) &&
      !/(?:^|\s)oneway=(?:yes|true|1|-1|reversible)(?:\s|$)/.test(tags) &&
      !/(?:^|\s)highway=motorway(?:_link)?(?:\s|$)/.test(tags)
    )
      cap = 30;
    else if (/(?:^|\s)route=ferry(?:\s|$)/.test(tags)) cap = 10;
    if (
      /(?:^|\s)(?:smoothness=(?:bad|poor|rough)|surface=(?:paving_stones|cobblestone|sett))(?:\s|$)/.test(
        tags,
      )
    )
      cap = Math.min(cap, 30);
    return Number.isFinite(cap) ? cap : null;
  }
  function segments(raw, cumulative, messages) {
    if (!Array.isArray(messages) || !messages.length) return [];
    const headers = messages[0],
      lon = headers.indexOf('Longitude'),
      lat = headers.indexOf('Latitude'),
      tags = headers.indexOf('WayTags');
    if (lon < 0 || lat < 0 || tags < 0) return [];
    const key = (x, y) => Math.round(x) + ':' + Math.round(y),
      indices = new Map();
    raw.forEach((p, i) => {
      const k = key(p[0] * 1e6, p[1] * 1e6);
      if (!indices.has(k)) indices.set(k, []);
      indices.get(k).push(i);
    });
    let cursor = 0,
      known = true,
      out = [];
    for (const row of messages.slice(1)) {
      const list = indices.get(key(Number(row[lon]), Number(row[lat]))) || [];
      let lo = 0,
        hi = list.length;
      while (lo < hi) {
        const mid = (lo + hi) >> 1;
        if (list[mid] < cursor) lo = mid + 1;
        else hi = mid;
      }
      const end = list[lo];
      if (end == null) {
        known = false;
        continue;
      }
      if (known && end > cursor)
        out.push({
          from: cumulative[cursor],
          to: cumulative[end],
          ...resolve(row[tags]),
          tunnel: /^(?:yes|true|1)$/.test(tagMap(row[tags]).tunnel || ''),
          comfortCap: comfort(row[tags]),
        });
      cursor = end;
      known = true;
    }
    return out;
  }
  function at(route, p, match, now = Date.now()) {
    if (
      !match ||
      !p ||
      !Number.isFinite(p.accuracy) ||
      p.accuracy > 25 ||
      !Number.isFinite(p.time) ||
      now - p.time > 6000 ||
      p.time - now > 2000 ||
      match.meters > Math.max(10, Math.min(25, p.accuracy * 1.5))
    )
      return null;
    const heading = Number.isFinite(p.travelHeading) ? p.travelHeading : p.bearing,
      index = match.index,
      coords = route?.coordinates;
    if (
      p.speed >= 8 &&
      Number.isFinite(heading) &&
      Number.isInteger(index) &&
      coords?.[index + 1] &&
      root.HC &&
      Math.abs(root.HC.angleDelta(heading, root.HC.bearing(coords[index], coords[index + 1]))) > 60
    )
      return null;
    if (match.meters > Math.max(6, Math.min(15, p.accuracy))) return null;
    const rows = route?.speedLimits;
    if (!Array.isArray(rows) || !rows.length) return null;
    let lo = 0,
      hi = rows.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (rows[mid].to <= match.progress) lo = mid + 1;
      else hi = mid;
    }
    const s = rows[lo],
      margin = Math.min(6, Math.max(1, p.accuracy * 0.5));
    if (
      s &&
      ((lo > 0 && rows[lo - 1].value !== s.value && match.progress - s.from < margin) ||
        (lo + 1 < rows.length && rows[lo + 1].value !== s.value && s.to - match.progress < margin))
    )
      return null;
    return s &&
      match.progress >= s.from &&
      match.progress < s.to &&
      Number.isInteger(s.value) &&
      s.value >= 5 &&
      s.value <= 150
      ? s.value
      : null;
  }
  function metadataAt(route, p, match, now = Date.now()) {
    const value = at(route, p, match, now);
    if (value === null) return null;
    let lo = 0,
      hi = route.speedLimits.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (route.speedLimits[mid].to <= match.progress) lo = mid + 1;
      else hi = mid;
    }
    return route.speedLimits[lo];
  }
  root.HCSpeedLimit = { parse, resolve, tagMap, segments, at, metadataAt, comfort };
  if (typeof module !== 'undefined') module.exports = root.HCSpeedLimit;
})(typeof window === 'undefined' ? globalThis : window);
