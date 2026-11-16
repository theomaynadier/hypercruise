package fr.hypercruise;

import java.io.*;
import java.net.*;
import org.json.*;

/** Address lookup only; independent from routing and traffic. */
final class PlaceSearch {

    interface Transport {
        JSONObject get(String url) throws Exception;
    }

    private final Transport transport;

    PlaceSearch() {
        this(PlaceSearch::download);
    }

    PlaceSearch(Transport transport) {
        this.transport = transport;
    }

    JSONObject search(String text) throws Exception {
        String q = text.trim();
        if (q.length() > 200) throw new IOException("Recherche trop longue");
        if (q.length() < 2) return empty();
        String encoded = URLEncoder.encode(q, "UTF-8");
        String[] urls = {
            "https://data.geopf.fr/geocodage/search?limit=6&q=" + encoded,
            "https://photon.komoot.io/api/?lang=fr&limit=6&q=" + encoded,
        };
        boolean answered = false;
        for (String url : urls)
            try {
                JSONObject data = transport.get(url);
                JSONArray input = data.optJSONArray("features");
                if (input == null) throw new IOException("Réponse de recherche invalide");
                JSONArray features = new JSONArray();
                for (int i = 0; i < input.length() && features.length() < 6; i++) {
                    JSONObject f = input.optJSONObject(i);
                    if (f == null) continue;
                    JSONObject g = f.optJSONObject("geometry"),
                        p = f.optJSONObject("properties");
                    JSONArray c = g == null ? null : g.optJSONArray("coordinates");
                    if (
                        p == null ||
                        g == null ||
                        !"Point".equals(g.optString("type")) ||
                        c == null ||
                        c.length() < 2
                    ) continue;
                    double lon = c.optDouble(0, Double.NaN),
                        lat = c.optDouble(1, Double.NaN);
                    if (
                        Double.isFinite(lon) &&
                        Double.isFinite(lat) &&
                        Math.abs(lon) <= 180 &&
                        Math.abs(lat) <= 90
                    ) features.put(f);
                }
                answered = true;
                if (features.length() > 0) return new JSONObject()
                    .put("type", "FeatureCollection")
                    .put("features", features);
            } catch (Exception e) {
                if (Thread.currentThread().isInterrupted()) throw e;
            }
        if (answered) return empty();
        throw new IOException(
            "Recherche indisponible sur les deux services. Vérifie Internet puis réessaie."
        );
    }

    private static JSONObject empty() throws JSONException {
        return new JSONObject().put("type", "FeatureCollection").put("features", new JSONArray());
    }

    private static JSONObject download(String url) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setConnectTimeout(5000);
        c.setReadTimeout(8000);
        c.setRequestProperty("User-Agent", "Hypercruise/0.8.57");
        c.setRequestProperty("Accept", "application/geo+json, application/json");
        try {
            if (c.getResponseCode() != 200) throw new IOException("Service de recherche indisponible");
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            try (InputStream in = c.getInputStream()) {
                byte[] buffer = new byte[8192];
                int n;
                while ((n = in.read(buffer)) != -1) {
                    bytes.write(buffer, 0, n);
                    if (bytes.size() > 1024 * 1024) throw new IOException("Réponse trop volumineuse");
                }
            }
            return new JSONObject(bytes.toString("UTF-8"));
        } finally {
            c.disconnect();
        }
    }
}
