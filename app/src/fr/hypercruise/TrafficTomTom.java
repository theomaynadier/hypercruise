package fr.hypercruise;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import android.webkit.WebResourceResponse;
import java.io.*;
import java.net.*;
import java.security.KeyStore;
import java.util.*;
import java.util.regex.*;
import javax.crypto.*;
import javax.crypto.spec.GCMParameterSpec;
import org.json.JSONObject;

/** Display-only Orbis v2 proxy. The credential never enters map URLs or JS responses. */
final class TrafficTomTom {

    private final SharedPreferences prefs;
    private final TrafficFlow routeFlow = new TrafficFlow(() -> this.foreground ? this.key : "");

    JSONObject routeFlow(JSONObject p) throws Exception {
        return routeFlow.load(p);
    }

    private static final String BUILTIN_KEY = "c3y2utp728DAakZ4uSqmk432XI3n7Ugm";
    private volatile String key = "",
        state = "absent";
    private volatile boolean enabled = false,
        foreground = true;
    private volatile long generation = 1,
        blockedUntil = 0,
        lastSuccess = 0;
    private boolean viewAllowed = false;
    private double west, south, east, north;
    private long cacheHits = 0,
        networkCalls = 0;
    private final Map<String, Object> tileLocks = new HashMap<>();
    private int requests = 0;
    private long window = 0;
    private static final long TTL = 120000;
    private static final String ALIAS = "hc-traffic-tomtom";
    private static final Pattern PATH = Pattern.compile(
        "tomtom-traffic/([0-9]{1,18})/([0-9]{1,2})/([0-9]{1,7})/([0-9]{1,7})\\.pbf"
    );
    private final LinkedHashMap<String, Tile> cache = new LinkedHashMap<String, Tile>(64, .75f, true) {
        protected boolean removeEldestEntry(Map.Entry<String, Tile> e) {
            return size() > 192;
        }
    };

    private static final class Tile {

        final byte[] bytes;
        final long time;

        Tile(byte[] b, long t) {
            bytes = b;
            time = t;
        }
    }

    TrafficTomTom(Context context) {
        prefs = context.getSharedPreferences("traffic-secrets", Context.MODE_PRIVATE);
        boolean upgrade = !"0.8.32".equals(prefs.getString("builtin-version", ""));
        if (upgrade) prefs
            .edit()
            .remove("credential")
            .putString("builtin-disabled", "false")
            .putString("builtin-version", "0.8.32")
            .commit();
        if (!"true".equals(prefs.getString("builtin-disabled", ""))) {
            key = BUILTIN_KEY;
            state = "ready";
        }
        try {
            String stored = upgrade ? "" : prefs.getString("credential", "");
            if (!stored.isEmpty()) {
                String[] p = stored.split(":");
                Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
                c.init(
                    Cipher.DECRYPT_MODE,
                    secret(),
                    new GCMParameterSpec(128, Base64.decode(p[0], Base64.NO_WRAP))
                );
                key = new String(c.doFinal(Base64.decode(p[1], Base64.NO_WRAP)), "UTF-8");
                state = "ready";
            }
        } catch (Exception ignored) {
            state = "storage";
        }
    }

    private javax.crypto.SecretKey secret() throws Exception {
        KeyStore ks = KeyStore.getInstance("AndroidKeyStore");
        ks.load(null);
        if (!ks.containsAlias(ALIAS)) {
            KeyGenerator g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
            g.init(
                new KeyGenParameterSpec.Builder(
                    ALIAS,
                    KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT
                )
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .build()
            );
            return g.generateKey();
        }
        return (javax.crypto.SecretKey) ks.getKey(ALIAS, null);
    }

    synchronized JSONObject configure(JSONObject p) throws Exception {
        if (p.optBoolean("remove")) {
            if (
                !prefs.edit().remove("credential").putString("builtin-disabled", "true").commit()
            ) throw new IOException("Suppression impossible");
            key = "";
            state = "absent";
            reset();
        } else if (p.has("key")) {
            String next = p.getString("key").trim();
            if (!next.matches("[A-Za-z0-9_-]{16,128}")) throw new IOException(
                "Vérifie la clé TomTom saisie."
            );
            try {
                Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
                c.init(Cipher.ENCRYPT_MODE, secret());
                String encrypted =
                    Base64.encodeToString(c.getIV(), Base64.NO_WRAP) +
                    ":" +
                    Base64.encodeToString(c.doFinal(next.getBytes("UTF-8")), Base64.NO_WRAP);
                if (
                    !prefs
                        .edit()
                        .putString("credential", encrypted)
                        .putString("builtin-disabled", "false")
                        .commit()
                ) throw new IOException();
            } catch (Exception e) {
                throw new IOException("Impossible de protéger la clé sur ce téléphone.");
            }
            key = next;
            state = "ready";
            reset();
        }
        if (p.has("enabled")) {
            boolean next = p.optBoolean("enabled");
            if (next != enabled) {
                enabled = next;
                generation++;
            }
        }
        if (p.has("view")) {
            JSONObject v = p.optJSONObject("view");
            double width = v == null ? Double.NaN : v.optDouble("widthMeters", Double.NaN),
                w = v == null ? Double.NaN : v.optDouble("west", Double.NaN),
                e = v == null ? Double.NaN : v.optDouble("east", Double.NaN),
                s = v == null ? Double.NaN : v.optDouble("south", Double.NaN),
                n = v == null ? Double.NaN : v.optDouble("north", Double.NaN);
            boolean allow =
                v != null &&
                v.optBoolean("allowed") &&
                Double.isFinite(width) &&
                width > 0 &&
                width <= 50000 &&
                Double.isFinite(w) &&
                Double.isFinite(e) &&
                Double.isFinite(s) &&
                Double.isFinite(n) &&
                w >= -180 &&
                e <= 180 &&
                w < e &&
                s >= -85 &&
                n <= 85 &&
                s < n;
            if (allow) {
                if (viewAllowed && (w > east || e < west || s > north || n < south)) generation++;
                west = w;
                east = e;
                south = s;
                north = n;
            }
            if (allow != viewAllowed) {
                viewAllowed = allow;
                generation++;
            }
        }
        if (System.currentTimeMillis() >= blockedUntil && blockedUntil != 0) {
            blockedUntil = 0;
            state = key.isEmpty() ? "absent" : "ready";
            generation++;
        }
        return status();
    }

    private void reset() {
        generation++;
        blockedUntil = 0;
        lastSuccess = 0;
        cache.clear();
    }

    synchronized void foreground(boolean value) {
        foreground = value;
        if (!value) {
            generation++;
            viewAllowed = false;
        }
    }

    synchronized JSONObject status() throws Exception {
        return new JSONObject()
            .put("viewAllowed", viewAllowed)
            .put("cacheHits", cacheHits)
            .put("networkCalls", networkCalls)
            .put("configured", !key.isEmpty())
            .put("builtin", key.equals(BUILTIN_KEY))
            .put("state", state)
            .put("generation", generation)
            .put("lastSuccess", lastSuccess)
            .put("retryAt", blockedUntil);
    }

    private WebResourceResponse response(byte[] b, int code) {
        Map<String, String> h = new HashMap<>();
        h.put("Cache-Control", "no-store");
        return new WebResourceResponse(
            "application/vnd.mapbox-vector-tile",
            null,
            code,
            code == 200 ? "OK" : "Unavailable",
            h,
            new ByteArrayInputStream(b)
        );
    }

    WebResourceResponse tile(String path) {
        Object lock;
        synchronized (this) {
            lock = tileLocks.computeIfAbsent(path, k -> new Object());
        }
        try {
            synchronized (lock) {
                return loadTile(path);
            }
        } finally {
            synchronized (this) {
                if (tileLocks.get(path) == lock) tileLocks.remove(path);
            }
        }
    }

    private void storeTile(String id, Tile tile) {
        cache.put(id, tile);
        long bytes = cache
            .values()
            .stream()
            .mapToLong(t -> t.bytes.length)
            .sum();
        Iterator<Tile> it = cache.values().iterator();
        while (bytes > 8 * 1024 * 1024 && it.hasNext()) {
            bytes -= it.next().bytes.length;
            it.remove();
        }
    }

    private WebResourceResponse empty() {
        return response(new byte[0], 200);
    }

    private boolean inView(int z, int x, int y) {
        double scale = 1L << z,
            pad = 360 / scale,
            w = (x / scale) * 360 - 180,
            e = ((x + 1) / scale) * 360 - 180,
            n = Math.toDegrees(Math.atan(Math.sinh(Math.PI * (1 - (2 * y) / scale)))),
            s = Math.toDegrees(Math.atan(Math.sinh(Math.PI * (1 - (2 * (y + 1)) / scale))));
        return e >= west - pad && w <= east + pad && n >= south - pad && s <= north + pad;
    }

    private WebResourceResponse loadTile(String path) {
        Matcher m = PATH.matcher(path);
        if (!m.matches()) return response(new byte[0], 404);
        long requested = Long.parseLong(m.group(1));
        int z = Integer.parseInt(m.group(2)),
            x = Integer.parseInt(m.group(3)),
            y = Integer.parseInt(m.group(4));
        if (z > 22 || x >= 1L << z || y >= 1L << z) return response(new byte[0], 404);
        final String credential;
        final long token;
        final String id = z + "/" + x + "/" + y;
        long now = System.currentTimeMillis();
        synchronized (this) {
            if (
                !enabled ||
                !foreground ||
                !viewAllowed ||
                !inView(z, x, y) ||
                key.isEmpty() ||
                requested != generation
            ) return empty();
            if (now < blockedUntil) return response(new byte[0], 503);
            Tile hit = cache.get(id);
            if (hit != null && now - hit.time < TTL) {
                cacheHits++;
                return response(hit.bytes, 200);
            }
            if (now - window >= 60000) {
                window = now;
                requests = 0;
            }
            if (++requests > 120) {
                fail("budget", 60000);
                return response(new byte[0], 503);
            }
            networkCalls++;
            credential = key;
            token = generation;
        }
        HttpURLConnection c = null;
        try {
            c = (HttpURLConnection) new URL(
                "https://api.tomtom.com/maps/orbis/traffic/flow/vector/tile/" + id + "?apiVersion=2"
            ).openConnection();
            c.setInstanceFollowRedirects(false);
            c.setConnectTimeout(8000);
            c.setReadTimeout(8000);
            c.setRequestProperty("TomTom-Api-Key", credential);
            c.setRequestProperty("TomTom-Api-Version", "2");
            c.setRequestProperty(
                "Attributes",
                "tags(road_category,relative_speed,left_hand_traffic,road_closure,part_of_two_way_road)"
            );
            c.setRequestProperty("Accept", "application/vnd.mapbox-vector-tile");
            c.setRequestProperty("Accept-Encoding", "identity");
            int code = c.getResponseCode();
            if (code != 200) {
                synchronized (this) {
                    if (token == generation) fail(
                        code == 401 || code == 403 ? "auth" : code == 429 ? "quota" : "network",
                        code == 401 || code == 403 ? 300000 : 60000
                    );
                }
                return response(new byte[0], 503);
            }
            String type = c.getContentType();
            if (
                type == null || !type.toLowerCase(Locale.ROOT).contains("application/vnd.mapbox-vector-tile")
            ) throw new IOException();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            try (InputStream in = c.getInputStream()) {
                byte[] b = new byte[8192];
                int n;
                while ((n = in.read(b)) != -1) {
                    if (out.size() + n > 1024 * 1024) throw new IOException();
                    out.write(b, 0, n);
                }
            }
            byte[] bytes = out.toByteArray();
            synchronized (this) {
                if (credential.equals(key)) storeTile(id, new Tile(bytes, System.currentTimeMillis()));
                if (
                    token != generation || !enabled || !foreground || !viewAllowed || !inView(z, x, y)
                ) return empty();
                if (blockedUntil > System.currentTimeMillis()) return response(new byte[0], 503);
                lastSuccess = System.currentTimeMillis();
                state = "live";
            }
            return response(bytes, 200);
        } catch (Exception ignored) {
            synchronized (this) {
                if (token == generation) fail("network", 60000);
            }
            return response(new byte[0], 503);
        } finally {
            if (c != null) c.disconnect();
        }
    }

    private void fail(String reason, long delay) {
        state = reason;
        blockedUntil = System.currentTimeMillis() + delay;
        cache.clear();
        generation++;
    }
}
