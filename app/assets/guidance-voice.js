(function (root) {
  'use strict';
  const distances = [100, 200, 300, 500, 800],
    types = {
      8: 'continue',
      9: 'slight_right',
      10: 'right',
      11: 'sharp_right',
      12: 'uturn',
      13: 'uturn',
      14: 'slight_left',
      15: 'left',
      16: 'sharp_left',
      17: 'ramp',
      18: 'ramp_right',
      19: 'ramp_left',
      20: 'exit_right',
      21: 'exit_left',
      22: 'continue',
      23: 'keep_right',
      24: 'keep_left',
      25: 'merge',
      26: 'roundabout',
      27: 'round_exit',
    };
  const statusIds = new Set(['arrive', 'recalculated', 'demo', 'gps_lost', 'gps_found', 'start', 'preview']);
  let webAudio = null;
  function action(step) {
    const type = Number(step?.type);
    if (type === 26) {
      const exit = Number(
        step.roundabout_exit_count ?? step.exit ?? /\bsortie\s+(\d+)\b/i.exec(step.instruction || '')?.[1],
      );
      if (Number.isInteger(exit) && exit >= 1 && exit <= 8) return 'round_' + exit;
    }
    return types[type] || null;
  }
  function valid(id) {
    if (statusIds.has(id)) return true;
    const m = /^([a-z_]+\d?)_(now|100|200|300|500|800)$/.exec(id);
    return !!m && (Object.values(types).includes(m[1]) || /^round_[1-8]$/.test(m[1]));
  }
  function cue(step, distance, speed, index, announced) {
    if (!Number.isFinite(distance) || distance < 0 || !announced) return null;
    const a = action(step);
    if (!a) return null;
    const v = Number.isFinite(speed) ? Math.max(0, speed) : 0,
      fast = v > 75,
      immediate = Math.max(30, Math.min(65, (v / 3.6) * 2.5));
    let stage;
    if (distance <= immediate) stage = 'now';
    else if (distance <= 220) stage = fast ? 'approach' : 'soon';
    else if (distance <= (fast ? 800 : 300)) stage = 'soon';
    else return null;
    const key = index + ':' + stage;
    if (announced.has(key) || (stage !== 'now' && announced.has(index + ':now'))) return null;
    const bucket =
      stage === 'now'
        ? 'now'
        : distances.reduce((a, b) => (Math.abs(b - distance) < Math.abs(a - distance) ? b : a), distances[0]);
    announced.add(key);
    if (stage === 'now') {
      announced.add(index + ':soon');
      announced.add(index + ':approach');
    }
    return { id: a + '_' + bucket, stage, key };
  }
  function status(text) {
    return (
      {
        'Mode démonstration. La position est simulée.': 'demo',
        'Itinéraire recalculé.': 'recalculated',
        'Vous êtes arrivé à destination.': 'arrive',
      }[text] || null
    );
  }
  function stop(native) {
    if (native?.silence) native.silence();
    if (webAudio) {
      webAudio.pause();
      webAudio = null;
    }
  }
  function play(id, native) {
    if (!valid(id)) return false;
    if (native) {
      if (typeof native.playGuidance === 'function') {
        native.playGuidance(id);
        return true;
      }
      return false;
    }
    if (typeof root.Audio !== 'function') return false;
    if (webAudio) webAudio.pause();
    webAudio = new root.Audio('voice/fr/' + id + '.ogg');
    webAudio.play().catch(() => {});
    return true;
  }
  root.HCGuidanceVoice = { action, cue, status, valid, play, stop, distances };
  if (typeof module !== 'undefined') module.exports = root.HCGuidanceVoice;
})(typeof window !== 'undefined' ? window : globalThis);
