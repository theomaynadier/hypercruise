import btools.expressions.*;
import btools.mapaccess.*;
import btools.util.Crc32;
import java.io.*;
import java.util.*;

/**
 * Oracle du graphe : appariement d'un point au réseau, puis parcours en largeur depuis le nœud
 * apparié (chargement des cases à la demande, nettoyage des impasses en mode 2), avec l'ordre exact
 * des liens de chaque nœud.
 * Usage : GraphOracle <dossier routing> <profil.brf> <dossier segments> <lon> <lat> <maxNœuds>
 */
public class GraphOracle {
  public static void main(String[] a) throws Exception {
    File dir = new File(a[0]);
    BExpressionMetaData meta = new BExpressionMetaData();
    BExpressionContextWay way = new BExpressionContextWay(512, meta);
    BExpressionContextNode node = new BExpressionContextNode(0, meta);
    node.setForeignContext(way);
    meta.readMetaData(new File(dir, "lookups.dat"));
    way.parseFile(new File(a[1]), "global", null);
    node.parseFile(new File(a[1]), "global", null);
    File segments = new File(a[2]);
    double lon = Double.parseDouble(a[3]), lat = Double.parseDouble(a[4]);
    int maxNodes = Integer.parseInt(a[5]);
    PrintStream out = new PrintStream(new BufferedOutputStream(System.out), false, "UTF-8");

    NodesCache nc = new NodesCache(segments, way, false, 64L * 1024 * 1024, null, false);
    MatchedWaypoint mwp = new MatchedWaypoint();
    mwp.waypoint = new OsmNode((int) ((lon + 180) * 1e6 + 0.5), (int) ((lat + 90) * 1e6 + 0.5));
    mwp.name = "from";
    List<MatchedWaypoint> wps = new ArrayList<>(List.of(mwp));
    boolean ok = nc.matchWaypointsToNodes(wps, 250., new OsmNodePairSet(100));
    out.println("{\"waypoint\":[" + mwp.waypoint.ilon + "," + mwp.waypoint.ilat + "],\"ok\":" + ok
      + ",\"crosspoint\":[" + mwp.crosspoint.ilon + "," + mwp.crosspoint.ilat + "],\"node1\":[" + mwp.node1.ilon + "," + mwp.node1.ilat
      + "],\"node2\":[" + mwp.node2.ilon + "," + mwp.node2.ilat + "],\"radius\":" + Double.doubleToLongBits(mwp.radius)
      + ",\"directionDiff\":" + Double.doubleToLongBits(mwp.directionDiff) + "}");

    nc = new NodesCache(segments, way, false, 64L * 1024 * 1024, nc, false);
    nc.nodesMap.cleanupMode = 2;
    OsmNode start = nc.getGraphNode(mwp.node1);
    nc.obtainNonHollowNode(start);
    ArrayDeque<OsmNode> queue = new ArrayDeque<>(List.of(start));
    Set<Long> seen = new HashSet<>(List.of(start.getIdFromPos()));
    int count = 0;
    while (!queue.isEmpty() && count < maxNodes) {
      OsmNode n = queue.poll();
      count++;
      StringBuilder sb = new StringBuilder("{\"n\":" + n.getIdFromPos() + ",\"e\":" + n.selev + ",\"d\":" + (n.nodeDescription == null ? 0 : Crc32.crc(n.nodeDescription, 0, n.nodeDescription.length)) + ",\"tr\":" + (n.firstRestriction != null) + ",\"l\":[");
      boolean first = true;
      for (OsmLink l = n.firstlink; l != null; l = l.getNext(n)) {
        OsmNode t = l.getTarget(n);
        nc.obtainNonHollowNode(t);
        if (!first) sb.append(',');
        first = false;
        sb.append('[').append(t.getIdFromPos()).append(',').append(l.isReverse(n) ? 1 : 0).append(',')
          .append(l.descriptionBitmap == null ? 0 : Crc32.crc(l.descriptionBitmap, 0, l.descriptionBitmap.length)).append(',')
          .append(l.geometry == null ? 0 : l.geometry.length).append(',').append(t.isHollow() ? 1 : 0).append(']');
        if (!t.isHollow() && seen.add(t.getIdFromPos())) queue.add(t);
      }
      out.println(sb.append("]}"));
    }
    out.println("{\"nodesCreated\":" + nc.nodesMap.nodesCreated + "}");
    out.flush();
  }
}
