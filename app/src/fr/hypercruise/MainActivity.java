package fr.hypercruise;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.location.*;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.AtomicFile;
import android.view.WindowManager;
import android.webkit.*;
import java.io.*;
import java.net.*;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;

public class MainActivity extends Activity implements LocationListener {

    private long lastGpsFixNanos;
    private WebView web;
    private Handler ui = new Handler(Looper.getMainLooper());
    private LocalEngine engine;
    private ExecutorService localPool = Executors.newSingleThreadExecutor();
    private String exportData;
    private String importId;
    private final PlaceSearch placeSearch = new PlaceSearch();
    private final java.util.concurrent.atomic.AtomicLong searchGeneration =
        new java.util.concurrent.atomic.AtomicLong();
    private final ExecutorService searchPool = Executors.newFixedThreadPool(2);
    private ExecutorService pool = Executors.newFixedThreadPool(2);
    private LocationManager lm;
    private TrafficTomTom trafficTomTom;
    private TrafficFeed trafficFeed;
    private GuidanceAudio guidanceAudio;
    private boolean requestedGps = false;
    private static final String BASE = "https://appassets.androidplatform.net/";

    @Override
    public void onCreate(Bundle b) {
        super.onCreate(b);
        if (!BuildIntegrity.verifySigner(this)) {
            new android.app.AlertDialog.Builder(this)
                .setTitle("Hypercruise")
                .setMessage("Intégrité de la signature invalide. Réinstalle la version officielle.")
                .setCancelable(false)
                .setPositiveButton("Fermer", (d, w) -> finish())
                .show();
            return;
        }
        WebView.setWebContentsDebuggingEnabled(false);
        // Plein écran bord à bord (format réel du téléphone, ex. S24 Ultra 19,5:9) : la page passe sous la
        // barre d'état et la barre de gestes ; leurs marges sont transmises à la page (variables CSS
        // --safe-*), qui décale ses panneaux. Seul le clavier réduit la WebView.
        android.view.Window w = getWindow();
        w.setStatusBarColor(android.graphics.Color.TRANSPARENT);
        w.setNavigationBarColor(android.graphics.Color.TRANSPARENT);
        if (android.os.Build.VERSION.SDK_INT >= 29) {
            w.setStatusBarContrastEnforced(false);
            w.setNavigationBarContrastEnforced(false);
        }
        WindowManager.LayoutParams attrs = w.getAttributes();
        attrs.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        w.setAttributes(attrs);
        int uiFlags =
            android.view.View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR |
            android.view.View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
        if (android.os.Build.VERSION.SDK_INT >= 30) w.setDecorFitsSystemWindows(false);
        else uiFlags |=
            android.view.View.SYSTEM_UI_FLAG_LAYOUT_STABLE |
            android.view.View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN |
            android.view.View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION;
        w.getDecorView().setSystemUiVisibility(uiFlags);
        w.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        trafficTomTom = new TrafficTomTom(this);
        engine = new LocalEngine(this);
        web = new WebView(this);
        android.widget.FrameLayout frame = new android.widget.FrameLayout(this);
        frame.setBackgroundColor(0xfff8faf8);
        frame.addView(web, new android.widget.FrameLayout.LayoutParams(-1, -1));
        setContentView(frame);
        frame.setOnApplyWindowInsetsListener((v, insets) -> {
            int top, bottom, left, right, ime;
            if (android.os.Build.VERSION.SDK_INT >= 30) {
                android.graphics.Insets bars = insets.getInsets(
                    android.view.WindowInsets.Type.systemBars() | android.view.WindowInsets.Type.displayCutout()
                );
                top = bars.top;
                bottom = bars.bottom;
                left = bars.left;
                right = bars.right;
                ime = insets.getInsets(android.view.WindowInsets.Type.ime()).bottom;
            } else {
                top = insets.getStableInsetTop();
                bottom = insets.getStableInsetBottom();
                left = insets.getStableInsetLeft();
                right = insets.getStableInsetRight();
                ime = Math.max(0, insets.getSystemWindowInsetBottom() - bottom);
            }
            // Clavier ouvert : la WebView rétrécit au-dessus (comme avant) ; sinon elle occupe tout l'écran.
            v.setPadding(0, 0, 0, ime > 0 ? ime : 0);
            float d = getResources().getDisplayMetrics().density;
            safeAreaJson =
                "{\"top\":" + Math.round(top / d) +
                ",\"bottom\":" + Math.round((ime > 0 ? 0 : bottom) / d) +
                ",\"left\":" + Math.round(left / d) +
                ",\"right\":" + Math.round(right / d) + "}";
            js("window.onSafeArea&&onSafeArea(" + safeAreaJson + ")");
            return insets;
        });
        frame.requestApplyInsets();
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        // Interface d'app : pas de zoom de page (la carte garde son propre pincement).
        s.setSupportZoom(false);
        s.setBuiltInZoomControls(false);
        s.setDisplayZoomControls(false);
        s.setUserAgentString(s.getUserAgentString() + " " + AppInfo.USER_AGENT);
        web.addJavascriptInterface(new Bridge(), "Native");
        web.setWebViewClient(
            new WebViewClient() {
                @Override
                public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) {
                    String u = r.getUrl().toString();
                    if (!u.startsWith(BASE)) return null;
                    String path = r.getUrl().getPath().substring(1);
                    if (path.isEmpty()) path = "index.html";
                    if (path.contains("..")) return null;
                    if (path.startsWith("tomtom-traffic/")) return trafficTomTom.tile(path);
                    String mime = path.endsWith(".html")
                        ? "text/html"
                        : path.endsWith(".js")
                            ? "application/javascript"
                            : path.endsWith(".css")
                                ? "text/css"
                                : path.endsWith(".ttf")
                                    ? "font/ttf"
                                    : path.endsWith(".png")
                                        ? "image/png"
                                        : path.endsWith(".ogg") ? "audio/ogg" : "application/json";
                    try {
                        return new WebResourceResponse(
                            mime,
                            "UTF-8",
                            BuildIntegrity.checkedAsset(MainActivity.this, path)
                        );
                    } catch (Exception e) {
                        return new WebResourceResponse(
                            "text/plain",
                            "UTF-8",
                            404,
                            "Not Found",
                            Collections.emptyMap(),
                            new ByteArrayInputStream(new byte[0])
                        );
                    }
                }

                @Override
                public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
                    if (r.getUrl().toString().startsWith(BASE)) return false;
                    String host = r.getUrl().getHost();
                    if (
                        r.hasGesture() &&
                        "https".equals(r.getUrl().getScheme()) &&
                        Arrays.asList(
                            "openfreemap.org",
                            "www.openstreetmap.org",
                            "openmaptiles.org",
                            "maplibre.org",
                            "my.tomtom.com",
                            "www.tomtom.com"
                        ).contains(host)
                    ) try {
                        startActivity(new Intent(Intent.ACTION_VIEW, r.getUrl()));
                    } catch (Exception ignored) {}
                    return true;
                }
            }
        );
        lm = (LocationManager) getSystemService(LOCATION_SERVICE);
        guidanceAudio = new GuidanceAudio(this, () -> js("window.onVoiceError&&onVoiceError()"));
        web.loadUrl(BASE + "index.html");
    }

    private void js(String code) {
        ui.post(() -> {
            if (web != null) web.evaluateJavascript(code, null);
        });
    }

    /** Message sans rapport avec le GPS (export, sauvegarde) : simple notification côté interface. */
    private void notice(String text) {
        js("window.onNotice&&onNotice(" + JSONObject.quote(text) + ")");
    }

    private void gpsStatus(String text) {
        js("window.onGpsError&&onGpsError(" + JSONObject.quote(text) + ")");
    }

    private void beginGps() {
        if (!requestedGps) return;
        if (
            checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) !=
                PackageManager.PERMISSION_GRANTED &&
            checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(
                new String[] {
                    Manifest.permission.ACCESS_FINE_LOCATION,
                    Manifest.permission.ACCESS_COARSE_LOCATION,
                },
                42
            );
            return;
        }
        try {
            boolean active = false;
            for (String provider : new String[] {
                LocationManager.GPS_PROVIDER,
                LocationManager.NETWORK_PROVIDER,
            }) if (lm.isProviderEnabled(provider)) {
                lm.requestLocationUpdates(provider, 1000, 1, this);
                active = true;
            }
            if (!active) gpsStatus("Active la localisation dans les réglages Android.");
        } catch (Exception e) {
            gpsStatus("Impossible de démarrer le GPS.");
        }
    }

    @Override
    public void onRequestPermissionsResult(int r, String[] p, int[] g) {
        super.onRequestPermissionsResult(r, p, g);
        if (r == 42) {
            if (
                g.length > 0 && Arrays.stream(g).anyMatch(x -> x == PackageManager.PERMISSION_GRANTED)
            ) beginGps();
            else {
                requestedGps = false;
                gpsStatus("Permission GPS refusée. Tu peux utiliser la carte et le mode démo.");
            }
        }
    }

    @Override
    public void onLocationChanged(Location l) {
        try {
            long now = android.os.SystemClock.elapsedRealtimeNanos();
            boolean gps = LocationManager.GPS_PROVIDER.equals(l.getProvider());
            // Position ancienne (retour d'arrière-plan, cache du système) : jamais un point de guidage.
            if (now - l.getElapsedRealtimeNanos() > 10_000_000_000L) return;
            // Tant que le GPS répond, les positions Wi-Fi/antennes sont ignorées : elles n'ont ni cap ni
            // vitesse et peuvent tomber sur la chaussée d'en face, ce qui déclenchait des recalculs.
            if (gps) lastGpsFixNanos = now;
            else if (lastGpsFixNanos != 0 && now - lastGpsFixNanos < 10_000_000_000L) return;
            JSONObject o = new JSONObject();
            o.put("provider", gps ? "gps" : "network");
            o.put("lat", l.getLatitude());
            o.put("lon", l.getLongitude());
            o.put("accuracy", l.getAccuracy());
            o.put("speed", l.hasSpeed() ? l.getSpeed() * 3.6 : JSONObject.NULL);
            o.put("bearing", l.hasBearing() ? l.getBearing() : JSONObject.NULL);
            o.put(
                "bearingAccuracy",
                l.hasBearingAccuracy() ? l.getBearingAccuracyDegrees() : JSONObject.NULL
            );
            o.put("altitude", l.hasAltitude() ? l.getAltitude() : JSONObject.NULL);
            o.put("time", l.getTime());
            js("window.onPosition&&onPosition(" + o + ")");
        } catch (Exception ignored) {}
    }

    @Override
    public void onProviderEnabled(String p) {}

    @Override
    public void onProviderDisabled(String p) {
        gpsStatus("Signal GPS indisponible, vérifie la localisation.");
    }

    @Override
    public void onStatusChanged(String p, int s, Bundle b) {}

    @Override
    protected void onPause() {
        super.onPause();
        if (trafficTomTom != null) trafficTomTom.foreground(false);
        // Pendant un guidage, le service de premier plan garde le GPS et la voix actifs écran éteint.
        if (NavigationService.isRunning()) return;
        if (lm != null) lm.removeUpdates(this);
        if (guidanceAudio != null) guidanceAudio.stop();
        js("window.onBackground&&onBackground()");
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (trafficTomTom != null) trafficTomTom.foreground(true);
        if (lm != null && requestedGps) beginGps();
        js("window.onForeground&&onForeground()");
    }

    @Override
    protected void onDestroy() {
        NavigationService.stop(this);
        if (lm != null) lm.removeUpdates(this);
        pool.shutdownNow();
        searchPool.shutdownNow();
        localPool.shutdownNow();
        if (guidanceAudio != null) guidanceAudio.close();
        if (web != null) {
            web.removeJavascriptInterface("Native");
            web.destroy();
            web = null;
        }
        super.onDestroy();
    }

    @Override
    public void onBackPressed() {
        js("window.handleBack&&handleBack()");
    }

    @Override
    protected void onActivityResult(int code, int result, Intent data) {
        super.onActivityResult(code, result, data);
        if (code == 82) {
            String id = importId;
            importId = null;
            if (id == null) return;
            if (result != RESULT_OK || data == null || data.getData() == null) {
                replyImport(id, null, "Import annulé");
                return;
            }
            android.net.Uri uri = data.getData();
            localPool.submit(() -> {
                try (InputStream in = getContentResolver().openInputStream(uri)) {
                    if (in == null) throw new IOException("Fichier inaccessible");
                    replyImport(
                        id,
                        engine.importMaps(in, text ->
                            js("window.onLocalProgress&&onLocalProgress(" + JSONObject.quote(text) + ")")
                        ),
                        null
                    );
                } catch (Exception e) {
                    replyImport(id, null, e.getMessage());
                }
            });
            return;
        }
        if (code != 81) return;
        String content = exportData;
        exportData = null;
        if (result != RESULT_OK || data == null || data.getData() == null) {
            js("window.onExportSaved&&onExportSaved(false)");
            return;
        }
        pool.submit(() -> {
            try (OutputStream out = getContentResolver().openOutputStream(data.getData())) {
                if (out == null) throw new IOException();
                out.write(content.getBytes("UTF-8"));
                js("window.onExportSaved&&onExportSaved(true)");
            } catch (Exception e) {
                notice("Impossible d’enregistrer le fichier.");
            }
        });
    }

    private void replyImport(String id, JSONObject value, String error) {
        if (value != null) js(
            "onResponse(" +
            JSONObject.quote(id) +
            ",true,JSON.parse(" +
            JSONObject.quote(value.toString()) +
            "))"
        );
        else js(
            "onResponse(" +
            JSONObject.quote(id) +
            ",false," +
            JSONObject.quote(error == null ? "Import impossible" : error) +
            ")"
        );
    }

    private volatile String safeAreaJson = "{}";

    public class Bridge {

        /** Marges du système (barre d'état, barre de gestes, encoche) en px CSS. */
        @JavascriptInterface
        public String safeArea() {
            return safeAreaJson;
        }

        @JavascriptInterface
        public void setAppearance(boolean night) {
            ui.post(() -> {
                int flags = getWindow().getDecorView().getSystemUiVisibility(), light =
                    android.view.View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR |
                    android.view.View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                getWindow().getDecorView().setSystemUiVisibility(night ? flags & ~light : flags | light);
            });
        }

        @JavascriptInterface
        public void request(String id, String kind, String payload) {
            if (kind.equals("localImport")) {
                ui.post(() -> {
                    if (importId != null) {
                        replyImport(id, null, "Un import est déjà ouvert");
                        return;
                    }
                    importId = id;
                    Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                    intent.addCategory(Intent.CATEGORY_OPENABLE);
                    intent.setType("*/*");
                    try {
                        startActivityForResult(intent, 82);
                    } catch (Exception e) {
                        importId = null;
                        replyImport(id, null, "Aucun sélecteur de fichier disponible");
                    }
                });
                return;
            }
            final long searchToken = kind.equals("search") ? searchGeneration.incrementAndGet() : 0;
            Runnable job = () -> {
                try {
                    if (kind.equals("search") && searchToken != searchGeneration.get()) throw new IOException(
                        "Recherche remplacée"
                    );
                    JSONObject p = new JSONObject(payload);
                    JSONObject value;
                    if (kind.equals("localStatus")) value = engine.status();
                    else if (kind.equals("localInstall")) value = engine.install(text ->
                        js("window.onLocalProgress&&onLocalProgress(" + JSONObject.quote(text) + ")")
                    );
                    else if (kind.equals("localBegin")) value = engine.begin(p);
                    else if (kind.equals("localJob")) value = engine.job(p);
                    else if (kind.equals("localEnd")) value = engine.end(p);
                    else if (kind.equals("localCancel")) value = engine.cancel(p);
                    else if (kind.equals("traceLoad") || kind.equals("planLoad")) {
                        synchronized (MainActivity.this) {
                            File traceFile = new File(
                                getFilesDir(),
                                kind.equals("traceLoad") ? "last-trace.json" : "last-plan.json"
                            );
                            value = new JSONObject();
                            if (traceFile.exists()) try (
                                InputStream in = new AtomicFile(traceFile).openRead()
                            ) {
                                ByteArrayOutputStream out = new ByteArrayOutputStream();
                                byte[] b = new byte[8192];
                                int n;
                                while ((n = in.read(b)) != -1) out.write(b, 0, n);
                                value.put(
                                    kind.equals("traceLoad") ? "trace" : "plan",
                                    new JSONObject(out.toString("UTF-8"))
                                );
                            }
                        }
                    } else if (kind.equals("trafficRoute")) value = trafficTomTom.routeFlow(p);
                    else if (kind.equals("trafficConfig")) value = trafficTomTom.configure(p);
                    else if (kind.equals("traffic")) {
                        if (trafficFeed == null) trafficFeed = new TrafficFeed(MainActivity.this);
                        value = trafficFeed.load(p);
                    } else if (kind.equals("search")) value = placeSearch.search(p.getString("q"));
                    else throw new IOException("Requête inconnue");
                    js(
                        "onResponse(" +
                        JSONObject.quote(id) +
                        ",true,JSON.parse(" +
                        JSONObject.quote(value.toString()) +
                        "))"
                    );
                } catch (Throwable e) {
                    js(
                        "onResponse(" +
                        JSONObject.quote(id) +
                        ",false," +
                        JSONObject.quote(
                            e.getMessage() == null
                                ? "Mémoire ou données insuffisantes pour ce calcul"
                                : e.getMessage()
                        ) +
                        ")"
                    );
                }
            };
            if (kind.equals("search")) searchPool.submit(job);
            // Ouvrir ou annuler une session ne doit pas attendre le job en cours sur le fil de calcul :
            // c'est justement ce qui arrête ce job.
            else if (kind.equals("localBegin") || kind.equals("localCancel")) pool.submit(job);
            else if (kind.startsWith("local")) localPool.submit(job);
            else pool.submit(job);
        }

        @JavascriptInterface
        public void checkpointTrace(String contents) {
            checkpoint("last-trace.json", contents);
        }

        @JavascriptInterface
        public void checkpointPlan(String contents) {
            checkpoint("last-plan.json", contents);
        }

        private void checkpoint(String name, String contents) {
            if (contents.length() > 16000000) return;
            pool.submit(() -> {
                synchronized (MainActivity.this) {
                    AtomicFile file = new AtomicFile(new File(getFilesDir(), name));
                    FileOutputStream out = null;
                    try {
                        new JSONObject(contents);
                        out = file.startWrite();
                        out.write(contents.getBytes("UTF-8"));
                        file.finishWrite(out);
                    } catch (Exception e) {
                        if (out != null) file.failWrite(out);
                        notice("La sauvegarde a échoué : exporte avant de fermer.");
                    }
                }
            });
        }

        @JavascriptInterface
        public void exportFile(String name, String mime, String contents) {
            ui.post(() -> {
                if (exportData != null) {
                    notice("Un export est déjà ouvert.");
                    return;
                }
                if (contents.length() > 16000000) {
                    notice("Export trop volumineux.");
                    return;
                }
                exportData = contents;
                Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType(mime);
                intent.putExtra(Intent.EXTRA_TITLE, name.replaceAll("[^a-zA-Z0-9._-]", "_"));
                try {
                    startActivityForResult(intent, 81);
                } catch (Exception e) {
                    exportData = null;
                    notice("Aucune application ne permet d’enregistrer ce fichier.");
                }
            });
        }

        @JavascriptInterface
        public void startGps() {
            ui.post(() -> {
                requestedGps = true;
                beginGps();
            });
        }

        @JavascriptInterface
        public void stopGps() {
            ui.post(() -> {
                requestedGps = false;
                lm.removeUpdates(MainActivity.this);
            });
        }

        @JavascriptInterface
        public void keepAwake(boolean enabled) {
            ui.post(() -> {
                if (enabled) getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            });
        }

        /** Début ou fin d'un guidage réel (jamais en démonstration). */
        @JavascriptInterface
        public void setNavigating(boolean active) {
            ui.post(() -> {
                if (!active) {
                    NavigationService.stop(MainActivity.this);
                    return;
                }
                if (
                    android.os.Build.VERSION.SDK_INT >= 33 &&
                    checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) !=
                    PackageManager.PERMISSION_GRANTED
                ) requestPermissions(new String[] { Manifest.permission.POST_NOTIFICATIONS }, 43);
                // Le service exige la permission de localisation : sans elle, pas de guidage écran éteint.
                if (
                    checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) ==
                        PackageManager.PERMISSION_GRANTED ||
                    checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) ==
                    PackageManager.PERMISSION_GRANTED
                ) try {
                    NavigationService.start(MainActivity.this);
                } catch (RuntimeException e) {
                    notice("Guidage écran éteint indisponible : garde l’écran allumé.");
                }
            });
        }

        @JavascriptInterface
        public void playGuidance(String id) {
            ui.post(() -> {
                if (guidanceAudio != null) guidanceAudio.play(id);
            });
        }

        @JavascriptInterface
        public void silence() {
            ui.post(() -> {
                if (guidanceAudio != null) guidanceAudio.stop();
            });
        }
    }
}
