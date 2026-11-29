import btools.codec.*;
import btools.expressions.*;
import btools.mapaccess.*;
import java.io.*;
import java.util.*;

/** Oracle du langage de profils : jeux de tags vus par le validateur sur un degré carré, sorties way/node. */
public class ExprOracle {
  static String hex(byte[] b) { StringBuilder sb = new StringBuilder(); for (byte x : b) sb.append(String.format("%02x", x)); return sb.toString(); }
  static String bits(BExpressionContext c, int n) { StringBuilder sb = new StringBuilder("["); for (int i = 0; i < n; i++) { if (i > 0) sb.append(','); sb.append(Float.floatToIntBits(c.getBuildInVariable(i))); } return sb.append(']').toString(); }
  static final String[] WAY_EXTRA = {"maxspeed_explicit", "minspeed", "cruise_speedlimit", "thermal_preference_lpkm", "thermal_road_penalty_spkm", "thermal_structure"};
  static final String[] NODE_EXTRA = {"maxspeed", "thermal_wait_seconds", "thermal_signal"};

  public static void main(String[] a) throws Exception {
    String dir = a[0], profile = a[1], rd5 = a[2]; int lonDeg = Integer.parseInt(a[3]), latDeg = Integer.parseInt(a[4]);
    Map<String, String> kv = new TreeMap<>();
    for (int i = 5; i < a.length; i++) { String[] p = a[i].split("="); kv.put(p[0], p[1]); }
    BExpressionMetaData meta = new BExpressionMetaData();
    BExpressionContextWay way = new BExpressionContextWay(512, meta);
    BExpressionContextNode node = new BExpressionContextNode(0, meta);
    node.setForeignContext(way);
    meta.readMetaData(new File(dir, "lookups.dat"));
    way.parseFile(new File(profile), "global", kv.isEmpty() ? null : kv);
    node.parseFile(new File(profile), "global", kv.isEmpty() ? null : kv);
    for (String n : WAY_EXTRA) way.getOutputVariableIndex(n, false);
    for (String n : NODE_EXTRA) node.getOutputVariableIndex(n, false);
    int nWay = 20 + WAY_EXTRA.length, nNode = 1 + NODE_EXTRA.length;
    PrintStream out = new PrintStream(new BufferedOutputStream(System.out), false, "UTF-8");
    out.println("{\"usedTags\":\"" + way.usedTagList() + "\"}");
    List<byte[]> seen = new ArrayList<>(); Set<String> seenHex = new HashSet<>();
    StringBuilder access = new StringBuilder();
    TagValueValidator spy = new TagValueValidator() {
      public int accessType(byte[] t) { int r = way.accessType(t); access.append(r); if (seenHex.add(hex(t))) seen.add(t); return r; }
      public byte[] unify(byte[] t, int o, int l) { return way.unify(t, o, l); }
      public boolean isLookupIdxUsed(int i) { return way.isLookupIdxUsed(i); }
      public void setDecodeForbidden(boolean f) { way.setDecodeForbidden(f); }
      public boolean checkStartWay(byte[] ab) { return way.checkStartWay(ab); }
    };
    DataBuffers db = new DataBuffers();
    PhysicalFile pf = new PhysicalFile(new File(rd5), db, -1, -1);
    OsmFile osmf = new OsmFile(pf, lonDeg, latDeg, db);
    int div = pf.divisor;
    for (int li = 0; li < div; li++) for (int la = 0; la < div; la++)
      osmf.createMicroCache(lonDeg * div + li, latDeg * div + la, db, spy, null, true, null);
    out.println("{\"accessTypes\":\"" + access + "\"}");
    for (byte[] t : seen) {
      way.evaluate(false, t); String fwd = bits(way, nWay);
      way.evaluate(true, t); String inv = bits(way, nWay);
      out.println("{\"way\":\"" + hex(t) + "\",\"fwd\":" + fwd + ",\"inv\":" + inv + ",\"desc\":\"" + way.getKeyValueDescription(false, t) + "\"}");
    }
    // Nœuds synthétiques : chaque valeur de quelques tags, évalués après une voie de chaque classe de priorité.
    String[][] nodeTags = {{"highway", "traffic_signals"}, {"crossing", "traffic_signals"}, {"highway", "stop"}, {"railway", "level_crossing"}, {"barrier", "toll_booth"}, {"barrier", "gate"}, {"access", "no"}, {"highway", "crossing"}};
    for (int k = 0; k < Math.min(seen.size(), 60); k++) {
      byte[] w = seen.get(k * Math.max(1, seen.size() / 60));
      for (String[] nt : nodeTags) {
        int[] ld = node.createNewLookupData();
        node.addLookupValue(nt[0], nt[1], ld);
        byte[] nb = node.encode(ld);
        if (nb == null) continue;
        way.evaluate(false, w);
        node.evaluate(false, nb); String r1 = bits(node, nNode);
        node.evaluate(true, nb); String r2 = bits(node, nNode);
        out.println("{\"node\":\"" + hex(nb) + "\",\"afterWay\":\"" + hex(w) + "\",\"fwd\":" + r1 + ",\"inv\":" + r2 + ",\"desc\":\"" + node.getKeyValueDescription(false, nb) + "\"}");
      }
    }
    out.flush();
  }
}
