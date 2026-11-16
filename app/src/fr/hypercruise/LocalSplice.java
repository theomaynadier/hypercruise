package fr.hypercruise;

import btools.router.*;
import java.util.*;

/** Join verified native graph tracks: join native graph tracks at two identical directed edges.
 * No proximity join; junction turns are inherited from validated tracks. */
public final class LocalSplice {

    public static int at(OsmTrack t, double meters) {
        double sum = 0;
        for (int i = 1; i < t.nodes.size(); i++) {
            sum += t.nodes.get(i - 1).calcDistance(t.nodes.get(i));
            if (sum >= meters) return i;
        }
        return t.nodes.size() - 1;
    }

    public static String point(OsmPathElement p) {
        return p.getILon() / 1e6 - 180 + "," + (p.getILat() / 1e6 - 90);
    }

    private static boolean same(OsmPathElement a, OsmPathElement b) {
        return a.getIdFromPos() == b.getIdFromPos();
    }

    public static OsmTrack join(OsmTrack ref, OsmTrack bypass, int from, int to) {
        int ra = -1,
            ba = -1,
            rb = -1,
            bb = -1;
        start: for (int b = 0; b + 1 < bypass.nodes.size(); b++) for (
            int r = Math.max(0, from - 12);
            r + 1 < Math.min(ref.nodes.size(), from + 13);
            r++
        ) {
            if (
                same(ref.nodes.get(r), bypass.nodes.get(b)) &&
                same(ref.nodes.get(r + 1), bypass.nodes.get(b + 1))
            ) {
                ra = r;
                ba = b;
                break start;
            }
        }
        end: for (int b = bypass.nodes.size() - 2; b > ba + 1; b--) for (
            int r = Math.max(0, to - 12);
            r + 1 < Math.min(ref.nodes.size(), to + 13);
            r++
        ) {
            if (
                r > ra + 1 &&
                same(ref.nodes.get(r), bypass.nodes.get(b)) &&
                same(ref.nodes.get(r + 1), bypass.nodes.get(b + 1))
            ) {
                rb = r + 1;
                bb = b + 1;
                break end;
            }
        }
        if (ra < 0 || rb < 0 || ba >= bb) throw new IllegalArgumentException(
            "No exact directed-edge joins for local bypass"
        );
        OsmTrack out = new OsmTrack();
        out.nodes.addAll(ref.nodes.subList(0, ra + 1));
        out.nodes.addAll(bypass.nodes.subList(ba + 1, bb + 1));
        out.nodes.addAll(ref.nodes.subList(rb + 1, ref.nodes.size()));
        Set<Long> visited = new HashSet<>();
        for (OsmPathElement n : out.nodes)
            if (!visited.add(n.getIdFromPos())) throw new IllegalArgumentException(
                "Repeated graph node in stitched route"
            );
        if (
            !same(out.nodes.get(0), ref.nodes.get(0)) ||
            !same(out.nodes.get(out.nodes.size() - 1), ref.nodes.get(ref.nodes.size() - 1))
        ) throw new IllegalArgumentException("Route endpoints changed");
        return out;
    }
}
