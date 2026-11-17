package fr.hypercruise;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;

/**
 * Service de premier plan actif pendant un guidage.
 *
 * <p>Il ne fait aucun calcul : il garde le processus en vie et le droit à la localisation quand
 * l'écran est éteint ou qu'une autre application passe devant. {@link MainActivity} reste
 * propriétaire du GPS, de la WebView et de l'audio ; elle ne coupe plus le GPS en pause tant que
 * {@link #isRunning()} est vrai.
 */
public class NavigationService extends Service {

    private static final String CHANNEL = "guidage";
    private static final int NOTIFICATION_ID = 7;
    private static volatile boolean running;

    static boolean isRunning() {
        return running;
    }

    static void start(Context c) {
        Intent intent = new Intent(c, NavigationService.class);
        if (Build.VERSION.SDK_INT >= 26) c.startForegroundService(intent);
        else c.startService(intent);
    }

    static void stop(Context c) {
        c.stopService(new Intent(c, NavigationService.class));
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        NotificationManager manager = getSystemService(NotificationManager.class);
        if (Build.VERSION.SDK_INT >= 26 && manager.getNotificationChannel(CHANNEL) == null) {
            NotificationChannel channel = new NotificationChannel(
                CHANNEL,
                "Guidage en cours",
                NotificationManager.IMPORTANCE_LOW
            );
            channel.setShowBadge(false);
            manager.createNotificationChannel(channel);
        }
        Intent open = new Intent(this, MainActivity.class).addFlags(
            Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_REORDER_TO_FRONT
        );
        PendingIntent content = PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE);
        Notification.Builder builder = Build.VERSION.SDK_INT >= 26
            ? new Notification.Builder(this, CHANNEL)
            : new Notification.Builder(this);
        Notification notification = builder
            .setSmallIcon(android.R.drawable.ic_menu_mylocation)
            .setContentTitle("Hypercruise · guidage en cours")
            .setContentText("Le guidage continue écran éteint. Touche pour revenir à la carte.")
            .setContentIntent(content)
            .setOngoing(true)
            .setCategory(Notification.CATEGORY_NAVIGATION)
            .build();
        try {
            if (Build.VERSION.SDK_INT >= 29) startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION
            );
            else startForeground(NOTIFICATION_ID, notification);
            running = true;
        } catch (RuntimeException e) {
            // Permission de localisation retirée entre-temps : pas de premier plan possible.
            running = false;
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    @Override
    public void onDestroy() {
        running = false;
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
