import fr.hypercruise.LocalEngine;
import java.io.*;
import java.util.concurrent.*;
import org.json.*;

/**
 * Pont natif comme dans MainActivity : les jobs passent par un seul fil, l'ouverture et l'annulation
 * d'une session par un autre. Chaque ligne d'entrée porte un id ; les réponses arrivent dans le
 * désordre. SERIAL=1 remet l'ouverture sur le fil des jobs (comportement d'avant 0.8.75).
 */
public class BridgeRunner0875 {

    public static void main(String[] a) throws Exception {
        LocalEngine e = new LocalEngine(new android.content.Context(new File(a[0]), new File(a[1])));
        if (!e.ready()) throw new IllegalStateException("cartes absentes");
        boolean serial = "1".equals(System.getenv("SERIAL"));
        ExecutorService jobs = Executors.newSingleThreadExecutor(), control = Executors.newFixedThreadPool(2);
        PrintStream out = System.out;
        out.println("{\"ready\":true}");
        out.flush();
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        String line;
        while ((line = in.readLine()) != null) {
            JSONObject input = new JSONObject(line);
            String id = input.getString("id"), kind = input.getString("kind");
            JSONObject p = input.getJSONObject("payload");
            Runnable job = () -> {
                JSONObject reply = new JSONObject();
                try {
                    JSONObject v = kind.equals("localBegin")
                        ? e.begin(p)
                        : kind.equals("localCancel")
                            ? e.cancel(p)
                            : kind.equals("localEnd") ? e.end(p) : e.job(p);
                    reply.put("id", id).put("ok", true).put("value", v);
                } catch (Throwable t) {
                    reply.put("id", id).put("ok", false).put("error", String.valueOf(t.getMessage()));
                }
                synchronized (out) {
                    out.println(reply.toString());
                    out.flush();
                }
            };
            boolean side = !serial && (kind.equals("localBegin") || kind.equals("localCancel"));
            (side ? control : jobs).submit(job);
        }
        jobs.shutdown();
        control.shutdown();
    }
}
