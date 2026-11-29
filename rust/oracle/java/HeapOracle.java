import btools.util.SortedHeap;

/** Ordre de sortie de SortedHeap sur une suite pseudo-aléatoire (clés très souvent égales). */
public class HeapOracle {
  public static void main(String[] a) {
    SortedHeap<Integer> h = new SortedHeap<>();
    int x = 12345;
    long hash = 17;
    for (int i = 0; i < 200000; i++) {
      x = x * 1103515245 + 12345;
      int k = ((x >>> 8) % 300);
      h.add(k, i);
      if (i % 3 == 0) { hash = hash * 31 + h.popLowestKeyValue(); }
    }
    Integer v;
    while ((v = h.popLowestKeyValue()) != null) hash = hash * 31 + v;
    System.out.println(hash);
  }
}
