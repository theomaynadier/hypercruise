package fr.hypercruise;

import android.content.Context;
import android.content.res.AssetFileDescriptor;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaPlayer;
import java.io.*;
import java.util.*;
import org.json.JSONObject;

/** Plays only the bundled French recordings. All methods run on the UI thread. */
final class GuidanceAudio {

    private final Context context;
    private final AudioManager manager;
    private final AudioAttributes attributes;
    private final AudioFocusRequest focus;
    private final Runnable failed;
    private final Set<String> available = new HashSet<>(),
        verified = new HashSet<>();
    private MediaPlayer player;
    private boolean focused = false,
        closed = false;
    private long generation = 0;

    GuidanceAudio(Context context, Runnable failed) {
        this.context = context;
        this.failed = failed;
        manager = (AudioManager) context.getSystemService(Context.AUDIO_SERVICE);
        attributes = new AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_ASSISTANCE_NAVIGATION_GUIDANCE)
            .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
            .build();
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
            .setAudioAttributes(attributes)
            .setAcceptsDelayedFocusGain(false)
            .setOnAudioFocusChangeListener(change -> {
                if (
                    change == AudioManager.AUDIOFOCUS_LOSS || change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT
                ) stop();
            })
            .build();
        try (
            InputStream in = BuildIntegrity.checkedAsset(context, "voice/fr/catalog.json");
            ByteArrayOutputStream out = new ByteArrayOutputStream()
        ) {
            byte[] buffer = new byte[8192];
            int n;
            while ((n = in.read(buffer)) != -1) {
                out.write(buffer, 0, n);
                if (out.size() > 262144) throw new IOException("Voice catalog too large");
            }
            JSONObject clips = new JSONObject(out.toString("UTF-8")).getJSONObject("clips");
            Iterator<String> keys = clips.keys();
            while (keys.hasNext()) {
                String id = keys.next();
                if (
                    id.matches("[a-z0-9_]{1,48}") &&
                    (id + ".ogg").equals(clips.getJSONObject(id).getString("file"))
                ) available.add(id);
            }
        } catch (Exception ignored) {
            available.clear();
        }
    }

    void play(String id) {
        if (closed || id == null || !available.contains(id)) return;
        stop();
        final long token = generation;
        try {
            if (
                manager == null || manager.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED
            ) return;
        } catch (RuntimeException denied) {
            failed.run();
            return;
        }
        focused = true;
        String path = "voice/fr/" + id + ".ogg";
        try {
            if (!verified.contains(id)) {
                try (InputStream in = BuildIntegrity.checkedAsset(context, path)) {
                }
                verified.add(id);
            }
            final MediaPlayer next = new MediaPlayer();
            player = next;
            next.setAudioAttributes(attributes);
            try (AssetFileDescriptor fd = context.getAssets().openFd(path)) {
                next.setDataSource(fd.getFileDescriptor(), fd.getStartOffset(), fd.getLength());
            }
            next.setOnPreparedListener(mp -> {
                if (player == mp && generation == token && !closed) {
                    try {
                        mp.start();
                    } catch (Exception error) {
                        stop();
                        failed.run();
                    }
                }
            });
            next.setOnCompletionListener(mp -> {
                if (player == mp) stop();
            });
            next.setOnErrorListener((mp, what, extra) -> {
                if (player == mp) {
                    stop();
                    failed.run();
                }
                return true;
            });
            next.prepareAsync();
        } catch (Exception ignored) {
            stop();
            failed.run();
        }
    }

    void stop() {
        generation++;
        MediaPlayer old = player;
        player = null;
        if (old != null) {
            old.setOnPreparedListener(null);
            old.setOnCompletionListener(null);
            old.setOnErrorListener(null);
            old.release();
        }
        if (focused) {
            focused = false;
            manager.abandonAudioFocusRequest(focus);
        }
    }

    void close() {
        stop();
        closed = true;
    }
}
