package fr.hypercruise.rs;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.location.Location;
import android.location.LocationListener;
import android.location.LocationManager;
import android.media.AudioAttributes;
import android.media.MediaPlayer;
import android.os.Build;
import android.os.Bundle;
import android.os.Looper;
import android.view.WindowManager;

/**
 * Pont vers les capteurs et l'audio, appelé en JNI depuis le Rust (NativeActivity sans code Java propre).
 * Pas de lambda ni de classe anonyme : d8 34 plante sur les méthodes « bridge » de javac 21.
 */
public final class Bridge implements LocationListener, Runnable {
    private static final Bridge INSTANCE = new Bridge();
    private static Activity activity;
    private static LocationManager lm;
    private static MediaPlayer player;
    private static volatile double[] last;
    private static volatile String message = "";
    private static boolean updates;
    /** 0 : rien ; 1 : permission GPS ; 2 : écran allumé ; 3 : écran libre ; 4 : permission de notification. */
    private int mode;

    private Bridge() {}

    /** Appelé sur le fil principal par `runOnUiThread`. */
    @Override
    public void run() {
        if (activity == null) return;
        if (mode == 1) {
            activity.requestPermissions(
                    new String[] {Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION}, 7);
        } else if (mode == 2) {
            activity.getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        } else if (mode == 3) {
            activity.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        } else if (mode == 4) {
            activity.requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"}, 8);
        }
    }

    private static void ui(int m) {
        Bridge b = new Bridge();
        b.mode = m;
        activity.runOnUiThread(b);
    }

    /** 0 : indisponible (message), 1 : en attente / actif. Demande la permission au besoin. */
    public static int start(Activity a) {
        activity = a;
        if (a.checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) != PackageManager.PERMISSION_GRANTED) {
            message = "Autorise la localisation pour Hypercruise (Réglages > Applications).";
            ui(1);
            return 0;
        }
        lm = (LocationManager) a.getSystemService(Context.LOCATION_SERVICE);
        if (lm == null || !lm.isProviderEnabled(LocationManager.GPS_PROVIDER)) {
            message = "Active le GPS du téléphone.";
            return 0;
        }
        message = "";
        if (!updates) {
            try {
                lm.requestLocationUpdates(LocationManager.GPS_PROVIDER, 1000L, 0f, INSTANCE, Looper.getMainLooper());
                updates = true;
            } catch (SecurityException e) {
                message = "Localisation refusée.";
                return 0;
            }
        }
        return 1;
    }

    public static void stop() {
        if (lm != null && updates) {
            lm.removeUpdates(INSTANCE);
            updates = false;
        }
        last = null;
    }

    public static String message() {
        return message;
    }

    /** {lat, lon, précision m, vitesse km/h, cap (NaN si inconnu), heure ms} ; consommé à la lecture. */
    public static double[] take() {
        double[] f = last;
        last = null;
        return f;
    }

    @Override
    public void onLocationChanged(Location l) {
        double bearing = l.hasBearing() ? l.getBearing() : Double.NaN;
        double speed = l.hasSpeed() ? l.getSpeed() * 3.6 : 0.0;
        double acc = l.hasAccuracy() ? l.getAccuracy() : 25.0;
        last = new double[] {l.getLatitude(), l.getLongitude(), acc, speed, bearing, (double) l.getTime()};
    }

    @Override
    public void onProviderDisabled(String p) {
        message = "GPS désactivé.";
    }

    @Override
    public void onProviderEnabled(String p) {
        message = "";
    }

    @Override
    public void onStatusChanged(String p, int s, Bundle b) {}

    /** Joue un fichier OGG en remplaçant l'annonce en cours. */
    public static boolean play(String path) {
        try {
            stopAudio();
            MediaPlayer p = new MediaPlayer();
            p.setAudioAttributes(new AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_ASSISTANCE_NAVIGATION_GUIDANCE)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                    .build());
            p.setDataSource(path);
            p.prepare();
            p.start();
            player = p;
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    public static void stopAudio() {
        if (player != null) {
            try {
                player.stop();
                player.release();
            } catch (Exception e) {
                // déjà arrêté
            }
            player = null;
        }
    }

    public static void keepAwake(boolean on) {
        if (activity != null) ui(on ? 2 : 3);
    }

    /** Début ou fin d'un vrai guidage : service de premier plan, pour garder le trajet en changeant d'application. */
    public static void guidance(Activity a, boolean on) {
        activity = a;
        Intent service = new Intent(a, GuidanceService.class);
        if (!on) {
            a.stopService(service);
            return;
        }
        if (a.checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) != PackageManager.PERMISSION_GRANTED) return;
        if (Build.VERSION.SDK_INT >= 33
                && a.checkSelfPermission("android.permission.POST_NOTIFICATIONS") != PackageManager.PERMISSION_GRANTED) {
            ui(4);
        }
        try {
            a.startForegroundService(service);
        } catch (RuntimeException e) {
            // Lancement refusé en arrière-plan : le guidage continue sans service.
        }
    }
}
