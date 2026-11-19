package fr.hypercruise;

import android.content.Context;
import java.io.*;
import java.net.*;
import java.security.*;
import java.util.*;
import org.json.*;

public final class LocalEngine {

    public interface Progress {
        void send(String text);
    }

    private final Context context;
    private final File segments, profiles;
    private final MapStore maps;

    public LocalEngine(Context c) {
        context = c;
        segments = new File(c.getFilesDir(), "segments");
        profiles = new File(c.getFilesDir(), "routing-policy-0868");
        maps = new MapStore(segments);
    }

    public boolean ready() {
        return maps.count() > 0;
    }

    public JSONObject status() throws Exception {
        int count = maps.count();
        return new JSONObject()
            .put("ready", count > 0)
            .put("complete", count == MapStore.FILES.length)
            .put("installed", count)
            .put("tiles", MapStore.FILES.length)
            .put("megabytes", 1127)
            .put("region", "France métropolitaine et Corse")
            .put("downloadBase", MapStore.BASE);
    }

    // Profils vérifiés une fois par processus : une mise à jour de l'application tue le processus.
    private static volatile boolean profilesChecked;

    /**
     * Copie les profils de routage embarqués dans le dossier du moteur. Un fichier déjà présent est
     * remplacé s'il diffère de celui de l'APK : sans cela, un profil corrigé n'arrivait jamais sur un
     * téléphone qui avait déjà installé les cartes (AUDIT n° 10).
     */
    private void profiles() throws Exception {
        if (profilesChecked && profiles.exists()) return;
        if (!profiles.exists() && !profiles.mkdirs()) throw new IOException(
            "Espace de stockage indisponible"
        );
        for (String name : new String[] {
            "lookups.dat",
            "hypercruise-306-thermal.brf",
            "hypercruise-reference-temps.brf",
        }) {
            byte[] bundled;
            try (InputStream in = context.getAssets().open("routing/" + name)) {
                bundled = readAll(in);
            }
            File file = new File(profiles, name);
            if (file.exists() && file.length() == bundled.length) {
                byte[] current;
                try (InputStream in = new FileInputStream(file)) {
                    current = readAll(in);
                }
                if (Arrays.equals(current, bundled)) continue;
            }
            File tmp = new File(profiles, name + ".tmp");
            try (OutputStream out = new FileOutputStream(tmp)) {
                out.write(bundled);
            }
            if (!tmp.renameTo(file)) {
                if (!file.delete() || !tmp.renameTo(file)) throw new IOException("Profil de routage non installé");
            }
        }
        profilesChecked = true;
    }

    private static byte[] readAll(InputStream in) throws IOException {
        ByteArrayOutputStream buffer = new ByteArrayOutputStream();
        byte[] b = new byte[8192];
        int n;
        while ((n = in.read(b)) != -1) buffer.write(b, 0, n);
        return buffer.toByteArray();
    }

    public JSONObject install(Progress progress) throws Exception {
        maps.install(progress::send);
        profiles();
        return status();
    }

    public JSONObject importMaps(InputStream source, Progress progress) throws Exception {
        maps.importZip(source, progress::send);
        profiles();
        return status();
    }

    private int routingMemory() {
        long heap = Runtime.getRuntime().maxMemory() / 1048576;
        return heap >= 256 ? 96 : heap >= 192 ? 64 : 32;
    }

    // Lu et remplacé depuis deux fils : celui des calculs et celui qui ouvre ou annule une session.
    private volatile Session current;
    private final Set<String> closed = Collections.synchronizedSet(new LinkedHashSet<>());

    private static final class Session {

        final String id = UUID.randomUUID().toString();
        final long start = System.nanoTime();
        final boolean extreme;
        final Map<String, String> params;
        final Map<String, LocalRouter.Result> raw = new HashMap<>();
        private boolean cancelled;
        private btools.router.RoutingEngine active;

        Session(Map<String, String> p, boolean e) {
            params = p;
            extreme = e;
        }

        long remaining() {
            return 150000 - (System.nanoTime() - start) / 1000000;
        }

        synchronized boolean cancelled() {
            return cancelled;
        }

        /** Arrête le moteur en cours : le job en cours rend la main en quelques instants. */
        synchronized void cancel() {
            cancelled = true;
            if (active != null) active.terminate();
        }

        synchronized void started(btools.router.RoutingEngine engine) {
            active = engine;
            if (cancelled) engine.terminate();
        }
    }

    // Un seul jeu gardé, dix minutes au plus : quelques Mo de tracés bruts, pas plus.
    private static final long RETAIN_NANOS = 10L * 60 * 1000000000L;
    private Retained retained;

    private static final class Retained {

        final String id;
        final long at = System.nanoTime();
        final Map<String, LocalRouter.Result> raw;

        Retained(String id, Map<String, LocalRouter.Result> raw) {
            this.id = id;
            this.raw = raw;
        }
    }

    private void close(Session s) {
        if (s == null) return;
        s.cancel();
        closed.add(s.id);
        // Quelques identifiants suffisent : seuls les jobs encore en file peuvent les citer.
        synchronized (closed) {
            Iterator<String> it = closed.iterator();
            while (closed.size() > 16 && it.hasNext()) {
                it.next();
                it.remove();
            }
        }
    }

    private static JSONObject cancelled() throws Exception {
        return new JSONObject()
            .put("status", "cancelled")
            .put("error", "Calcul annulé")
            .put("routes", new JSONArray());
    }

    /** Annule la session nommée (ou la session en cours) sans attendre le job qui tourne. */
    public JSONObject cancel(JSONObject input) throws Exception {
        String id = input.optString("session");
        synchronized (this) {
            Session s = current;
            if (s != null && (id.isEmpty() || s.id.equals(id))) {
                current = null;
                close(s);
            }
        }
        return new JSONObject().put("cancelled", true);
    }

    public JSONObject begin(JSONObject input) throws Exception {
        if (!ready()) throw new IOException("Installe les cartes dans les réglages avant de comparer");
        profiles();
        JSONObject p = input.getJSONObject("profile");
        double mass = p.optDouble("mass", 1300), referenceMass = p.optDouble("calibrationMass", 1300), base =
            p.optDouble("base", 3.5), v = 75 / 3.6;
        double roll = mass * 9.81 * .012, eff =
            ((referenceMass * 9.81 * .012 + .39 * v * v + 700 / v) * 100000) / (base * 36e6);
        if (
            !Double.isFinite(eff) || eff <= 0 || eff >= .55 || mass < 500 || mass > 5000
        ) throw new IOException("Profil véhicule incohérent");
        Map<String, String> params = new HashMap<>();
        params.put("totalweight", String.valueOf(mass));
        params.put("f_roll", String.valueOf(roll));
        params.put("thermal_efficiency", String.valueOf(eff));
        params.put("force_main_axes", p.optBoolean("forceMainAxes", false) ? "1" : "0");
        params.put("thermal_time_lph", "0");
        params.put("lab_snap_retries", "12");
        params.put("lab_alt_heuristic", "5");
        params.put("lab_alt_core_fraction", "0.6");
        Session next = new Session(params, p.optBoolean("extreme", false));
        String reuse = input.optString("reuse");
        int reused = 0;
        synchronized (this) {
            // Un nouveau calcul remplace l'ancien : on arrête l'ancien au lieu d'attendre sa fin.
            close(current);
            if (retained != null && System.nanoTime() - retained.at > RETAIN_NANOS) retained = null;
            if (retained != null && retained.id.equals(reuse)) {
                next.raw.putAll(retained.raw);
                reused = retained.raw.size();
            }
            current = next;
        }
        return new JSONObject()
            .put("session", next.id)
            .put("reused", reused)
            .put("budgetMs", 150000)
            .put("engine", "Hypercruise local " + AppInfo.VERSION + " · modèle 13");
    }

    private Session session(JSONObject input) throws Exception {
        Session s = current;
        if (s == null || !s.id.equals(input.getString("session"))) throw new IOException(
            "Calcul expiré : relance Comparer"
        );
        return s;
    }

    public JSONObject end(JSONObject input) throws Exception {
        String id = input.getString("session");
        if (closed.contains(id)) return new JSONObject().put("elapsedMs", 0).put("cancelled", true);
        Session s = session(input);
        long elapsed = 150000 - s.remaining();
        JSONArray keep = input.optJSONArray("keep");
        int kept = 0;
        synchronized (this) {
            if (current == s) current = null;
            if (keep != null) {
                // Tracés bruts des candidats d'un plan normal : Extremiling les rejoue sans les rechercher.
                Map<String, LocalRouter.Result> raw = new HashMap<>();
                for (int i = 0; i < keep.length(); i++) {
                    LocalRouter.Result r = s.raw.get(keep.getString(i));
                    if (r != null && r.raw != null) raw.put(keep.getString(i), r);
                }
                retained = new Retained(s.id, raw);
                kept = raw.size();
            }
        }
        s.raw.clear();
        return new JSONObject().put("elapsedMs", elapsed).put("kept", kept);
    }

    public JSONObject job(JSONObject input) throws Exception {
        if (closed.contains(input.getString("session"))) return cancelled();
        Session s = session(input);
        LocalRouter.Watch watch = s::started;
        long ms = Math.min(input.getLong("maxMs"), s.remaining() - 500);
        if (ms < 150) return new JSONObject().put("status", "budget").put("routes", new JSONArray());
        String op = input.getString("op"), tag = input.getString("tag"), points = input.getString(
            "points"
        ), mode = input.getString("mode");
        if (!tag.matches("[a-zA-Z0-9_-]{1,96}")) throw new IOException("Nom de calcul invalide");
        String[] positions = points.split("\\|");
        if (op.equals("corridor")) {
            if (
                !mode.equals("compromise") || positions.length < 3 || positions.length > 14
            ) throw new IOException("Points de continuité invalides");
        } else if (positions.length != 2) throw new IOException("Deux points sont nécessaires");
        for (String point : positions) {
            String[] a = point.split(",");
            if (a.length != 2) throw new IOException("Coordonnées invalides");
            double lon = Double.parseDouble(a[0]), lat = Double.parseDouble(a[1]);
            if (
                !Double.isFinite(lon) || !Double.isFinite(lat) || !maps.contains(lon, lat)
            ) throw new IOException(
                "Carte manquante pour ce point : complète le téléchargement France dans les réglages"
            );
        }
        Map<String, String> params = new HashMap<>(s.params);
        params.put("vmax", String.valueOf(input.getInt("speed")));
        params.put("avoid_motorways", input.getBoolean("avoid") ? "1" : "0");
        params.put("avoid_toll", input.getBoolean("toll") ? "1" : "0");
        params.put("lab_alt_penalty", String.valueOf(input.getDouble("penalty")));
        params.put("thermal_local_preference", op.equals("fixed") ? "0" : "1");
        params.put("prefer_main_axes", "1");
        if (!op.equals("fixed") && mode.equals("compromise")) params.put("pass1coefficient", "1");
        int policy = mode.equals("fast") || mode.equals("compromise") ? 0 : s.extreme ? 2 : 1;
        if (input.has("drivingPolicy")) {
            int requested = input.getInt("drivingPolicy");
            if (requested < 0 || requested > 2) throw new IOException("Allure invalide");
            policy = requested;
        }
        params.put("lab_driving_policy", String.valueOf(policy));
        params.put("vmax", "130");
        params.put("lab_toll_disutility_lpkm", String.valueOf(input.optDouble("tollDisutility", 0)));
        params.put(
            "thermal_time_lph",
            !op.equals("fixed") && !mode.equals("fast")
                ? String.valueOf(input.optDouble("timeWeight", mode.equals("compromise") ? 8 : 0))
                : "0"
        );
        double heading = input.optDouble("heading", Double.NaN);
        if (!op.equals("fixed") && Double.isFinite(heading) && heading >= 0 && heading < 360) params.put(
            "lab_start_direction",
            String.valueOf((int) Math.round(heading) % 360)
        );
        if (!op.equals("fixed") && !mode.equals("fast")) params.put("pass2coefficient", "-1");
        if (!input.optString("nogo").isEmpty()) params.put("lab_nogo", input.getString("nogo"));
        if (input.has("timeCap")) {
            double cap = input.getDouble("timeCap");
            if (!(cap > 0) || !Double.isFinite(cap)) throw new IOException("Budget de temps invalide");
            if (!op.equals("fixed")) params.put("lab_time_cap", String.valueOf(cap));
        }
        boolean scout = input.optBoolean("scout", false);
        if (scout) {
            params.put("pass1coefficient", String.valueOf(input.optDouble("heuristic", 2.0)));
            params.put("pass2coefficient", "-1");
        }
        if (scout) {
            params.put("lab_spatial_bias", String.valueOf(input.optDouble("spatialBias", 0)));
            params.put("lab_access_radius", String.valueOf(input.optDouble("accessRadius", 3000)));
        }
        JSONArray routes = new JSONArray();
        long start = System.nanoTime();
        String error = null;
        try {
            if (op.equals("corridor")) {
                // Every section is searched on the native graph and receives the existing
                // physical/curve replay before FormatJson assembles the complete track.
                // Its sparse raw guide is intentionally not retained: the old runner only
                // exposes the last raw section for multi-waypoint searches.
                params.put("lab_initial_direction_only", "1");
                LocalRouter.Result r = LocalRouter.run(
                    segments,
                    profiles,
                    "hypercruise-306-thermal",
                    points,
                    params,
                    null,
                    ms,
                    routingMemory(),
                    watch
                );
                routes.put(new JSONObject().put("name", tag).put("data", new JSONObject(r.json)));
            } else if (op.equals("splice")) {
                LocalRouter.Result prior = s.raw.get(input.getString("last"));
                if (prior == null || prior.raw == null) throw new IOException(
                    "Reference raw track unavailable"
                );
                int from = LocalSplice.at(prior.raw, input.getDouble("cutFromMeters")), to = LocalSplice.at(
                    prior.raw,
                    input.getDouble("cutToMeters")
                );
                if (to <= from + 2) throw new IOException("Invalid local interval");
                Map<String, String> local = new HashMap<>(params);
                local.remove("lab_time_cap");
                local.put("lab_spatial_bias", "0");
                local.put("pass1coefficient", "1.5");
                local.put("pass2coefficient", "-1");
                long spliceStart = System.nanoTime();
                String localPoints =
                    LocalSplice.point(prior.raw.nodes.get(from)) +
                    "|" +
                    LocalSplice.point(prior.raw.nodes.get(to));
                LocalRouter.Result bypass = LocalRouter.run(
                    segments,
                    profiles,
                    "hypercruise-reference-temps",
                    localPoints,
                    local,
                    null,
                    Math.max(200, ms - 1800),
                    routingMemory(),
                    watch
                );
                btools.router.OsmTrack stitched = LocalSplice.join(prior.raw, bypass.raw, from, to);
                Map<String, String> full = new HashMap<>(params);
                full.remove("lab_nogo");
                full.remove("lab_time_cap");
                full.put("thermal_local_preference", "0");
                long remaining = ms - (System.nanoTime() - spliceStart) / 1000000;
                if (remaining < 200) throw new IOException("No time for full splice replay");
                LocalRouter.Result replay = LocalRouter.run(
                    segments,
                    profiles,
                    "hypercruise-reference-temps",
                    points,
                    full,
                    stitched,
                    remaining,
                    routingMemory(),
                    watch
                );
                LocalRouter.Result result = new LocalRouter.Result(replay.json, stitched);
                s.raw.put(tag, result);
                routes.put(
                    new JSONObject()
                        .put("name", tag)
                        .put("data", new JSONObject(result.json))
                        .put(
                            "splice",
                            new JSONObject()
                                .put("referenceNodes", prior.raw.nodes.size())
                                .put("bypassNodes", bypass.raw.nodes.size())
                                .put("joinedNodes", stitched.nodes.size())
                                .put("cutFrom", from)
                                .put("cutTo", to)
                                .put("exactDirectedJoins", true)
                        )
                );
            } else if (op.equals("pool")) {
                LocalRouter.Batch batch = LocalRouter.pool(
                    segments,
                    profiles,
                    points,
                    params,
                    ms,
                    routingMemory(),
                    input.getInt("last"),
                    watch
                );
                error = batch.error;
                for (int i = 0; i < batch.routes.size(); i++) {
                    LocalRouter.Result r = batch.routes.get(i);
                    if (r != null) {
                        String name = tag + "k" + i;
                        s.raw.put(name, r);
                        routes.put(new JSONObject().put("name", name).put("data", new JSONObject(r.json)));
                    }
                }
            } else {
                btools.router.OsmTrack guide = null;
                if (op.equals("fixed")) {
                    LocalRouter.Result prior = s.raw.get(input.getString("last"));
                    if (prior == null || prior.raw == null) throw new IOException("Tracé non rejouable");
                    guide = prior.raw;
                } else if (!op.equals("single")) throw new IOException("Calcul inconnu");
                LocalRouter.Result r = LocalRouter.run(
                    segments,
                    profiles,
                    mode.equals("fast") ? "hypercruise-reference-temps" : "hypercruise-306-thermal",
                    points,
                    params,
                    guide,
                    ms,
                    routingMemory(),
                    watch
                );
                if (!op.equals("fixed")) s.raw.put(tag, r);
                routes.put(new JSONObject().put("name", tag).put("data", new JSONObject(r.json)));
            }
        } catch (Exception e) {
            error = e.getMessage();
        }
        if (s.cancelled()) return cancelled().put("ms", (System.nanoTime() - start) / 1000000);
        return new JSONObject()
            .put("evaluation", op.equals("corridor") && error == null ? "native-complete-legs" : "standard")
            .put("status", error == null ? "ok" : routes.length() > 0 ? "partial" : "error")
            .put("error", error == null ? JSONObject.NULL : error)
            .put("routes", routes)
            .put("ms", (System.nanoTime() - start) / 1000000);
    }
}
