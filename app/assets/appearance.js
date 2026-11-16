/* Local solar cycle and presentation only; no routing/fuel speed assumptions. */
(function (root) {
  'use strict';
  const rad = Math.PI / 180;
  function sunAltitude(time, lat, lon) {
    if (
      !Number.isFinite(time) ||
      !Number.isFinite(lat) ||
      !Number.isFinite(lon) ||
      Math.abs(lat) > 90 ||
      Math.abs(lon) > 180
    )
      return null;
    const d = time / 864e5 + 2440587.5 - 2451545,
      L = (280.46 + 0.9856474 * d) * rad,
      g = (357.528 + 0.9856003 * d) * rad,
      lambda = L + (1.915 * Math.sin(g) + 0.02 * Math.sin(2 * g)) * rad,
      eps = (23.439 - 0.0000004 * d) * rad,
      ra = Math.atan2(Math.cos(eps) * Math.sin(lambda), Math.cos(lambda)),
      dec = Math.asin(Math.sin(eps) * Math.sin(lambda)),
      hour = (280.46061837 + 360.98564736629 * d + lon) * rad - ra;
    return (
      Math.asin(Math.sin(lat * rad) * Math.sin(dec) + Math.cos(lat * rad) * Math.cos(dec) * Math.cos(hour)) /
      rad
    );
  }
  function state(mode, time, lat, lon, tunnel = false, tunnelEnabled = true) {
    const altitude = sunAltitude(time, lat, lon),
      solarNight = altitude === null ? null : altitude < -0.833,
      night = mode === 'night' || (tunnelEnabled && tunnel) || (mode !== 'day' && solarNight === true);
    return {
      night,
      altitude,
      solarNight,
      reason:
        tunnelEnabled && tunnel
          ? 'tunnel'
          : mode === 'day'
            ? 'day'
            : mode === 'night'
              ? 'night'
              : solarNight === null
                ? 'unknown'
                : 'solar',
    };
  }
  function tunnelAt(route, match) {
    const rows = route?.speedLimits;
    if (!match || !Number.isFinite(match.progress) || !Array.isArray(rows)) return null;
    const s = rows.find((s) => match.progress >= s.from && match.progress < s.to);
    return s ? !!s.tunnel : null;
  }
  function nightPaint(layer, key) {
    const id = layer.id.toLowerCase();
    if (key === 'text-color') return '#c0cddd';
    if (key === 'text-halo-color') return '#17222f';
    if (key === 'icon-color') return '#9eb6ce';
    if (key === 'icon-halo-color') return '#17222f';
    if (key === 'background-color') return '#171f2a';
    if (/water/.test(id)) return '#102f46';
    if (/park|wood|grass|landcover/.test(id)) return '#1b302f';
    if (/hospital/.test(id)) return '#342c3d';
    if (/school|pitch/.test(id)) return '#30352f';
    if (/building/.test(id)) return key.includes('outline') ? '#35485b' : '#28394a';
    if (/casing/.test(id)) return '#1c2734';
    if (/motorway/.test(id)) return '#637e9c';
    if (/trunk|primary/.test(id)) return '#526b87';
    if (/secondary|tertiary|street|road|tunnel|bridge|transport/.test(id)) return '#3c5067';
    if (layer.type === 'line') return '#3b4a60';
    return '#1d2b38';
  }
  root.HCAppearance = { sunAltitude, state, tunnelAt, nightPaint };
  if (typeof module !== 'undefined') module.exports = root.HCAppearance;
})(typeof window === 'undefined' ? globalThis : window);
