package fr.hypercruise;

import android.content.Context;
import java.io.*;
import java.net.*;
import java.time.*;
import java.util.*;
import java.util.regex.*;
import javax.xml.parsers.*;
import org.json.*;
import org.w3c.dom.*;

/** Presentation-only. No dependency on LocalEngine, route candidates or vehicle profiles. */
final class TrafficFeed {

    private static final String BASE =
        "https://tipi.bison-fute.gouv.fr/bison-fute-ouvert/publicationsDIR/TRAFICOLOR-DIR/";
    static final long TTL = 15 * 60 * 1000L;
    private final JSONArray regions;
    private final JSONObject sections;
    private final Map<String, JSONObject> cached = new HashMap<>();
    private final Map<String, Long> fetched = new HashMap<>();

    TrafficFeed(Context context) throws Exception {
        try (InputStream in = BuildIntegrity.checkedAsset(context, "traffic-reference.json")) {
            regions = new JSONObject(read(in, 500000)).getJSONArray("regions");
        }
        try (InputStream in = BuildIntegrity.checkedAsset(context, "traffic-sections.json")) {
            sections = new JSONObject(read(in, 4000000)).getJSONObject("sections");
        }
    }

    synchronized JSONObject load(JSONObject box) throws Exception {
        double w = box.getDouble("west"),
            s = box.getDouble("south"),
            e = box.getDouble("east"),
            n = box.getDouble("north");
        if (
            !Double.isFinite(w) ||
            !Double.isFinite(e) ||
            !Double.isFinite(s) ||
            !Double.isFinite(n) ||
            w >= e ||
            s >= n ||
            w < -180 ||
            e > 180 ||
            s < -85 ||
            n > 85
        ) throw new IOException("Zone invalide");
        List<JSONObject> selected = new ArrayList<>();
        Map<String, Integer> scores = new HashMap<>();
        for (int i = 0; i < regions.length(); i++) {
            JSONObject r = regions.getJSONObject(i);
            JSONArray sites = r.getJSONArray("sites");
            int count = 0;
            for (int j = 0; j < sites.length(); j++) {
                JSONArray p = sites.getJSONArray(j);
                double x = p.getDouble(1),
                    y = p.getDouble(2);
                if (
                    intersects(x, y, sectionCoordinates(r.getString("id") + ":" + p.getString(0)), w, s, e, n)
                ) count++;
            }
            if (count > 0) {
                selected.add(r);
                scores.put(r.getString("id"), count);
            }
        }
        selected.sort((a, b) ->
            Integer.compare(scores.get(b.optString("id")), scores.get(a.optString("id")))
        );
        JSONArray features = new JSONArray(),
            sources = new JSONArray();
        long now = System.currentTimeMillis();
        int measured = 0,
            failed = 0;
        boolean truncated = selected.size() > 3;
        for (int i = 0; i < Math.min(3, selected.size()); i++) {
            JSONObject r = selected.get(i);
            String id = r.getString("id");
            JSONObject result = cached.get(id);
            boolean unavailable = false;
            if (!fetched.containsKey(id) || now - fetched.get(id) > 60000) {
                try {
                    String index = get(BASE + id + "/", 1000000);
                    Matcher m = Pattern.compile(
                        "href=\"(" + Pattern.quote(id) + "[A-Za-z0-9_.-]*_DataTRT_[0-9]{8}_[0-9]{6}\\.xml)\""
                    ).matcher(index);
                    String latest = "";
                    while (m.find()) if (m.group(1).compareTo(latest) > 0) latest = m.group(1);
                    if (latest.isEmpty()) throw new IOException("Flux absent");
                    result = parse(get(BASE + id + "/" + latest, 2000000), r, now);
                    cached.put(id, result);
                    fetched.put(id, now);
                } catch (Exception ex) {
                    unavailable = true;
                    failed++;
                }
            }
            if (result == null) continue;
            JSONArray fs = result.getJSONArray("features");
            int local = 0;
            for (int j = 0; j < fs.length(); j++) {
                JSONObject f = fs.getJSONObject(j),
                    prop = f.getJSONObject("properties");
                JSONArray c = f.getJSONObject("geometry").getJSONArray("coordinates");
                double x = c.getDouble(0),
                    y = c.getDouble(1);
                long at = prop.getLong("observedAt");
                if (
                    intersects(x, y, sectionCoordinates(prop.getString("id")), w, s, e, n) && fresh(at, now)
                ) {
                    measured++;
                    if (!prop.getString("status").equals("freeFlow")) {
                        features.put(displayFeature(f, sections));
                        local++;
                    }
                }
            }
            sources.put(
                new JSONObject()
                    .put("name", r.getString("label"))
                    .put("observedAt", result.optLong("observedAt"))
                    .put("unavailable", unavailable)
                    .put("alerts", local)
            );
        }
        return new JSONObject()
            .put("type", "FeatureCollection")
            .put("features", features)
            .put("sources", sources)
            .put("measured", measured)
            .put("failed", failed)
            .put("supported", !selected.isEmpty())
            .put("partial", true)
            .put("truncated", truncated)
            .put("checkedAt", now);
    }

    private JSONArray sectionCoordinates(String id) {
        JSONObject section = sections.optJSONObject(id);
        return section == null ? null : section.optJSONArray("coordinates");
    }

    static boolean intersects(
        double x,
        double y,
        JSONArray line,
        double w,
        double s,
        double e,
        double n
    ) throws Exception {
        if (x >= w && x <= e && y >= s && y <= n) return true;
        if (line == null) return false;
        for (int i = 1; i < line.length(); i++) {
            JSONArray a = line.getJSONArray(i - 1),
                b = line.getJSONArray(i);
            double ax = a.getDouble(0),
                ay = a.getDouble(1),
                bx = b.getDouble(0),
                by = b.getDouble(1);
            if (
                Math.max(ax, bx) >= w &&
                Math.min(ax, bx) <= e &&
                Math.max(ay, by) >= s &&
                Math.min(ay, by) <= n
            ) return true;
        }
        return false;
    }

    static JSONObject displayFeature(JSONObject point, JSONObject sections) throws Exception {
        JSONObject section = sections.optJSONObject(point.getJSONObject("properties").getString("id"));
        if (section == null) return point;
        JSONArray coordinates = section.optJSONArray("coordinates");
        if (coordinates == null || coordinates.length() < 2) return point;
        JSONObject result = new JSONObject(point.toString());
        result.put("geometry", new JSONObject().put("type", "LineString").put("coordinates", coordinates));
        result.getJSONObject("properties").put("sectionMeters", section.getInt("length"));
        return result;
    }

    static boolean fresh(long time, long now) {
        return time > 0 && time <= now + 120000 && now - time <= TTL;
    }

    static long timestamp(String text) {
        try {
            return OffsetDateTime.parse(text).toInstant().toEpochMilli();
        } catch (Exception ignored) {
            return 0;
        }
    }

    static String severity(String text) {
        if (text.equals("heavy")) return "slow";
        if (text.equals("congested") || text.equals("impossible")) return "jam";
        if (text.equals("freeFlow")) return "freeFlow";
        return "unknown";
    }

    static JSONObject parse(String xml, JSONObject region, long now) throws Exception {
        String upper = xml.toUpperCase(Locale.ROOT);
        if (upper.contains("<!DOCTYPE") || upper.contains("<!ENTITY")) throw new IOException(
            "XML non autorisé"
        );
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setNamespaceAware(true);
        factory.setExpandEntityReferences(false);
        DocumentBuilder builder = factory.newDocumentBuilder();
        builder.setEntityResolver((publicId, systemId) -> {
            throw new org.xml.sax.SAXException("Référence externe interdite");
        });
        Document document = builder.parse(new ByteArrayInputStream(xml.getBytes("UTF-8")));
        Map<String, JSONArray> sites = new HashMap<>();
        JSONArray refs = region.getJSONArray("sites");
        for (int i = 0; i < refs.length(); i++) {
            JSONArray a = refs.getJSONArray(i);
            sites.put(a.getString(0), a);
        }
        JSONArray features = new JSONArray();
        long newest = 0;
        NodeList records = document.getElementsByTagNameNS("*", "siteMeasurements");
        for (int i = 0; i < records.getLength(); i++) {
            Element record = (Element) records.item(i);
            NodeList ids = record.getElementsByTagNameNS("*", "measurementSiteReference");
            if (ids.getLength() != 1) continue;
            String id = ((Element) ids.item(0)).getAttribute("id");
            JSONArray ref = sites.get(id);
            if (ref == null) continue;
            long at = timestamp(text(record, "measurementTimeDefault"));
            String status = severity(text(record, "trafficStatusValue"));
            if (!fresh(at, now) || status.equals("unknown")) continue;
            // A zero-input status is not a reliable observation (some feeds publish synthetic freeFlow).
            NodeList values = record.getElementsByTagNameNS("*", "trafficStatus");
            boolean valid = false;
            for (int j = 0; j < values.getLength(); j++) try {
                if (
                    Integer.parseInt(((Element) values.item(j)).getAttribute("numberOfInputValuesUsed")) > 0
                ) valid = true;
            } catch (Exception ignored) {}
            if (!valid) continue;
            newest = Math.max(newest, at);
            JSONObject p = new JSONObject()
                .put("id", region.getString("id") + ":" + id)
                .put("road", ref.getString(3))
                .put("direction", ref.getString(4))
                .put("status", status)
                .put("observedAt", at)
                .put("source", region.getString("label"));
            features.put(
                new JSONObject()
                    .put("type", "Feature")
                    .put("properties", p)
                    .put(
                        "geometry",
                        new JSONObject()
                            .put("type", "Point")
                            .put("coordinates", new JSONArray().put(ref.getDouble(1)).put(ref.getDouble(2)))
                    )
            );
        }
        return new JSONObject().put("features", features).put("observedAt", newest);
    }

    private static String text(Element e, String tag) {
        NodeList a = e.getElementsByTagNameNS("*", tag);
        return a.getLength() == 0 ? "" : a.item(0).getTextContent().trim();
    }

    private static String get(String url, int limit) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setInstanceFollowRedirects(false);
        c.setConnectTimeout(8000);
        c.setReadTimeout(8000);
        c.setRequestProperty("User-Agent", "Hypercruise/0.8.29");
        try {
            if (c.getResponseCode() != 200) throw new IOException("Trafic indisponible");
            try (InputStream in = c.getInputStream()) {
                return read(in, limit);
            }
        } finally {
            c.disconnect();
        }
    }

    private static String read(InputStream in, int limit) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] b = new byte[8192];
        int n;
        while ((n = in.read(b)) != -1) {
            if (out.size() + n > limit) throw new IOException("Flux trop volumineux");
            out.write(b, 0, n);
        }
        return out.toString("UTF-8");
    }
}
