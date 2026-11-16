package btools.router;

/** Queue ordering only: never deletes an edge or changes energy/time accounting. */
public final class LabAdaptivePriority {
  public static double penalty(int priority, double nearest, double radius, double bias) {
    if (priority >= 21 || !(radius > 0.) || !(bias > 0.) || nearest <= radius) return 0.;
    double t = Math.min(1., (nearest - radius) / radius);
    double fade = t * t * (3. - 2. * t);
    return bias * fade * (priority >= 20 ? .25 : 1.);
  }
}
