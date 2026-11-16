package fr.hypercruise;

import java.io.*;
import java.net.*;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;

/** Bounded route observations. Independent of map zoom and never an external route calculation. */
final class TrafficFlow {

    interface Credential {
        String get();
    }

    private final Credential credential;
    private long window = 0,
        blockedUntil = 0;
    private int count = 0;
    private volatile long networkCalls = 0;
    private String lastCredential = "";
    private volatile String lastFailure = "";
    private static final long TTL = 180000;
    private final Map<String, Entry> cache = new LinkedHashMap<String, Entry>(64, .75f, true) {
        protected boolean removeEldestEntry(Map.Entry<String, TrafficFlow.Entry> e) {
            return size() > 96;
        }
    };

    private static final class Entry {

        final JSONObject feature;
        final long time;
        final int size;

        Entry(JSONObject f) {
            feature = f;
            time = System.currentTimeMillis();
            size = f.toString().length() * 2;
        }
    }

    TrafficFlow(Credential c) {
        credential = c;
    }

    JSONObject load(JSONObject input) throws Exception {
        JSONArray points = input.optJSONArray("points");
        if (points == null || points.length() > 12) throw new IOException("Trop de points trafic");
        List<double[]> valid = new ArrayList<>();
        for (int i = 0; i < points.length(); i++) {
            JSONObject p = points.getJSONObject(i);
            double lat = p.optDouble("lat", Double.NaN),
                lon = p.optDouble("lon", Double.NaN);
            if (
                !Double.isFinite(lat) || !Double.isFinite(lon) || Math.abs(lat) > 85 || Math.abs(lon) > 180
            ) throw new IOException("Point trafic invalide");
            valid.add(new double[] { lat, lon });
        }
        String key = credential.get();
        synchronized (this) {
            if (!key.equals(lastCredential)) {
                cache.clear();
                blockedUntil = 0;
                count = 0;
                window = 0;
                lastCredential = key;
            }
        }
        JSONArray features = new JSONArray();
        if (key.isEmpty()) return new JSONObject().put("status", "disabled").put("features", features);
        ExecutorService workers = Executors.newFixedThreadPool(3);
        List<Callable<JSONObject>> jobs = new ArrayList<>();
        for (double[] p : valid) jobs.add(() -> fetch(p[0], p[1], key));
        try {
            for (Future<JSONObject> f : workers.invokeAll(jobs, 12, TimeUnit.SECONDS))
                try {
                    if (!f.isCancelled()) {
                        JSONObject item = f.get();
                        if (item != null) features.put(item);
                    }
                } catch (Exception ignored) {}
        } finally {
            workers.shutdownNow();
        }
        if (!key.equals(credential.get())) features = new JSONArray();
        return new JSONObject()
            .put("features", features)
            .put(
                "status",
                features.length() == valid.size() && features.length() > 0
                    ? "live"
                    : features.length() > 0
                      ? "partial"
                      : "unavailable"
            )
            .put("observedAt", System.currentTimeMillis())
            .put("networkCalls", networkCalls)
            .put("sampled", valid.size())
            .put("reason", lastFailure);
    }

    private JSONObject fetch(double lat, double lon, String key) {
        String id = key + ":" + Math.round(lat * 1000) + ":" + Math.round(lon * 1000);
        long now = System.currentTimeMillis();
        synchronized (this) {
            if (!key.equals(credential.get())) return null;
            Entry e = cache.get(id);
            if (e != null && now - e.time < TTL) return e.feature;
            if (now < blockedUntil) return null;
            if (now - window >= 300000) {
                window = now;
                count = 0;
            }
            if (count >= 24) return null;
            count++;
            networkCalls++;
        }
        HttpURLConnection c = null;
        try {
            String url =
                "https://api.tomtom.com/traffic/services/4/flowSegmentData/absolute/18/json?unit=kmph&thickness=1&point=" +
                lat +
                "," +
                lon +
                "&key=" +
                URLEncoder.encode(key, "UTF-8");
            c = (HttpURLConnection) new URL(url).openConnection();
            c.setInstanceFollowRedirects(false);
            c.setConnectTimeout(8000);
            c.setReadTimeout(8000);
            c.setRequestProperty("Accept", "application/json");
            int code = c.getResponseCode();
            if (code != 200) {
                lastFailure = "HTTP_" + code;
                if (code == 401 || code == 403 || code == 429) synchronized (this) {
                    blockedUntil = now + (code == 429 ? 60000 : 300000);
                }
                return null;
            }
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            try (InputStream in = c.getInputStream()) {
                byte[] b = new byte[8192];
                int n;
                while ((n = in.read(b)) != -1) {
                    if (out.size() + n > 196608) throw new IOException();
                    out.write(b, 0, n);
                }
            }
            JSONObject d = new JSONObject(out.toString("UTF-8")).getJSONObject("flowSegmentData");
            double speed = d.optDouble("currentSpeed", -1),
                free = d.optDouble("freeFlowSpeed", -1),
                confidence = d.optDouble("confidence", -1);
            if (
                !Double.isFinite(speed) ||
                !Double.isFinite(free) ||
                !Double.isFinite(confidence) ||
                speed < 0 ||
                speed > 250 ||
                free <= 0 ||
                free > 250 ||
                confidence < 0 ||
                confidence > 1
            ) throw new IOException();
            JSONArray coords = d.getJSONObject("coordinates").getJSONArray("coordinate"),
                line = new JSONArray();
            if (coords.length() < 2 || coords.length() > 2500) throw new IOException();
            for (int i = 0; i < coords.length(); i++) {
                JSONObject p = coords.getJSONObject(i);
                double la = p.getDouble("latitude"),
                    lo = p.getDouble("longitude");
                if (
                    !Double.isFinite(la) || !Double.isFinite(lo) || Math.abs(la) > 85 || Math.abs(lo) > 180
                ) throw new IOException();
                line.put(new JSONArray().put(lo).put(la));
            }
            JSONObject feature = new JSONObject()
                .put("type", "Feature")
                .put("geometry", new JSONObject().put("type", "LineString").put("coordinates", line))
                .put(
                    "properties",
                    new JSONObject()
                        .put("currentSpeed", speed)
                        .put("freeFlowSpeed", free)
                        .put("confidence", confidence)
                        .put("roadClosure", d.optBoolean("roadClosure"))
                        .put("observedAt", System.currentTimeMillis())
                        .put("source", "TomTom Flow")
                );
            synchronized (this) {
                if (key.equals(credential.get())) {
                    cache.put(id, new Entry(feature));
                    int bytes = cache
                        .values()
                        .stream()
                        .mapToInt(e -> e.size)
                        .sum();
                    Iterator<Entry> it = cache.values().iterator();
                    while (bytes > 4 * 1024 * 1024 && it.hasNext()) {
                        bytes -= it.next().size;
                        it.remove();
                    }
                }
            }
            return feature;
        } catch (Exception error) {
            lastFailure = error.getClass().getSimpleName();
            return null;
        } finally {
            if (c != null) c.disconnect();
        }
    }
}
