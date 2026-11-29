import fr.hypercruise.LocalEngine;
import java.io.*;
import java.lang.reflect.Field;
import org.json.*;

/** Rejoue begin + un job d'une bande et affiche les compteurs internes du moteur Java. */
public class JobStats {
  public static void main(String[] a) throws Exception {
    LocalEngine e = new LocalEngine(new android.content.Context(new File(a[0]), new File(a[1])));
    BufferedReader in = new BufferedReader(new FileReader(a[2]));
    String line; String session = null;
    while ((line = in.readLine()) != null) {
      JSONObject v = new JSONObject(line); JSONObject p = v.getJSONObject("payload");
      if (v.getString("kind").equals("localBegin")) { session = e.begin(p).getString("session"); continue; }
      p.put("session", session);
      long t0 = System.nanoTime();
      JSONObject r = e.job(p);
      long ms = (System.nanoTime() - t0) / 1000000;
      Field f = LocalEngine.class.getDeclaredField("current"); f.setAccessible(true);
      Object s = f.get(e);
      Field af = s.getClass().getDeclaredField("active"); af.setAccessible(true);
      btools.router.RoutingEngine eng = (btools.router.RoutingEngine) af.get(s);
      System.out.println(p.getString("tag") + " status=" + r.getString("status") + " ms=" + ms + " linksProcessed=" + eng.getLinksProcessed());
    }
  }
}
