import btools.codec.*;
import btools.mapaccess.*;
import java.io.File;
public class CountNodes {
  public static void main(String[] a) throws Exception {
    for (String path : a) {
      File f = new File(path);
      DataBuffers db = new DataBuffers();
      PhysicalFile pf = new PhysicalFile(f, db, -1, -1);
      String n = f.getName();
      int lon0 = n.charAt(0)=='W' ? 180 - Integer.parseInt(n.substring(1, n.indexOf('_'))) : 180 + Integer.parseInt(n.substring(1, n.indexOf('_')));
      int lat0 = 90 + Integer.parseInt(n.substring(n.indexOf('_')+2, n.indexOf('.')));
      long nodes = 0, cells = 0, idsum = 0;
      int div = pf.divisor;
      for (int dlon = 0; dlon < 5; dlon++) for (int dlat = 0; dlat < 5; dlat++) {
        OsmFile osmf = new OsmFile(pf, lon0+dlon, lat0+dlat, db);
        if (!osmf.hasData()) continue;
        for (int li = 0; li < div; li++) for (int la = 0; la < div; la++) {
          MicroCache mc = osmf.createMicroCache((lon0+dlon)*div+li, (lat0+dlat)*div+la, db, null, null, true, null);
          if (mc.getSize() == 0) continue;
          cells++; nodes += mc.getSize();
          for (int i = 0; i < mc.getSize(); i++) idsum += mc.getIdForIndex(i) % 1000003;
        }
      }
      System.out.println(n + ": " + cells + " cases, " + nodes + " nœuds, idsum=" + idsum);
    }
  }
}
