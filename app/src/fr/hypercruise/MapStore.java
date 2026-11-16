package fr.hypercruise;

import btools.mapaccess.PhysicalFile;
import java.io.*;
import java.net.*;
import java.nio.file.*;
import java.security.*;
import java.util.*;
import java.util.zip.*;

/** Fixed upstream URLs, bounded transfers, graph CRC/version verification and rollback. */
public final class MapStore {

    public interface Progress {
        void send(String text);
    }

    public static final String BASE = "https://brouter.de/brouter/segments4/";
    public static final String[] FILES = {
        "W10_N45.rd5",
        "W5_N40.rd5",
        "W5_N45.rd5",
        "W5_N50.rd5",
        "E0_N40.rd5",
        "E0_N45.rd5",
        "E0_N50.rd5",
        "E5_N40.rd5",
        "E5_N45.rd5",
        "E5_N50.rd5",
    };
    public static final long ESTIMATED_BYTES = 1126500919L,
        MAX_FILE = 450000000L;
    private final File dir;

    public MapStore(File d) {
        dir = d;
        for (String n : FILES) {
            File old = new File(dir, n + ".backup");
            if (old.isFile()) {
                try {
                    if (present(n)) old.delete();
                    else {
                        Files.move(
                            old.toPath(),
                            new File(dir, n).toPath(),
                            StandardCopyOption.REPLACE_EXISTING
                        );
                        receipt(new File(dir, n));
                    }
                } catch (Exception ignored) {}
            }
        }
    }

    private boolean allowed(String n) {
        return Arrays.asList(FILES).contains(n);
    }

    public static String tile(double lon, double lat) {
        int x = (int) Math.floor(lon / 5) * 5,
            y = (int) Math.floor(lat / 5) * 5;
        return (x < 0 ? "W" + -x : "E" + x) + "_" + (y < 0 ? "S" + -y : "N" + y) + ".rd5";
    }

    private static String sha(File f) throws Exception {
        MessageDigest d = MessageDigest.getInstance("SHA-256");
        try (InputStream in = new FileInputStream(f)) {
            byte[] b = new byte[65536];
            int n;
            while ((n = in.read(b)) != -1) d.update(b, 0, n);
        }
        StringBuilder s = new StringBuilder();
        for (byte b : d.digest()) s.append(String.format(Locale.ROOT, "%02x", b & 255));
        return s.toString();
    }

    public boolean present(String n) {
        if (!allowed(n)) return false;
        File f = new File(dir, n),
            receipt = new File(dir, n + ".verified");
        // Keep the previously delivered, pinned Sud-Ouest graph usable during migration.
        if (
            !receipt.isFile() &&
            ((n.equals("W5_N40.rd5") && f.length() == 91590083L) ||
                (n.equals("E0_N40.rd5") && f.length() == 119742663L))
        ) {
            try {
                validate(f);
                String h = sha(f);
                if (
                    !h.equals(
                        n.startsWith("W5")
                            ? "accbba6d749a46a90b84e24ad554dbb831425d367b674a13d791f3bd3f5212b7"
                            : "3f89da18b2cc0687ed120559923f1f2c414ec664289d8cc12b483088d87a8e23"
                    )
                ) return false;
                receipt(f);
            } catch (Exception e) {
                return false;
            }
        }
        if (f.length() < 200 || !receipt.isFile()) return false;
        try {
            List<String> r = Files.readAllLines(receipt.toPath());
            return (
                r.size() == 3 &&
                Long.parseLong(r.get(0)) == f.length() &&
                Long.parseLong(r.get(1)) == f.lastModified() &&
                PhysicalFile.checkVersionIntegrity(f) == 11
            );
        } catch (Exception e) {
            return false;
        }
    }

    public int count() {
        int n = 0;
        for (String s : FILES) if (present(s)) n++;
        return n;
    }

    public boolean contains(double lon, double lat) {
        return (
            Double.isFinite(lon) &&
            Double.isFinite(lat) &&
            lat >= 41 &&
            lat <= 51.6 &&
            lon >= -5.6 &&
            lon <= 9.8 &&
            present(tile(lon, lat))
        );
    }

    private void validate(File f) throws Exception {
        if (
            f.length() < 200 || f.length() > MAX_FILE || PhysicalFile.checkVersionIntegrity(f) != 11
        ) throw new IOException("Carte incompatible avec cette version du moteur");
        PhysicalFile.checkFileIntegrity(f);
    }

    private void receipt(File f) throws Exception {
        File tmp = new File(dir, f.getName() + ".verified.part");
        Files.write(
            tmp.toPath(),
            Arrays.asList(Long.toString(f.length()), Long.toString(f.lastModified()), sha(f))
        );
        Files.move(
            tmp.toPath(),
            new File(dir, f.getName() + ".verified").toPath(),
            StandardCopyOption.REPLACE_EXISTING
        );
    }

    private void prepare() throws IOException {
        if (!dir.exists() && !dir.mkdirs()) throw new IOException("Espace de stockage indisponible");
    }

    private void promote(Map<String, File> files) throws Exception {
        List<String> backed = new ArrayList<>(),
            moved = new ArrayList<>();
        try {
            for (String n : files.keySet()) {
                File target = new File(dir, n);
                if (target.exists()) {
                    Files.move(
                        target.toPath(),
                        new File(dir, n + ".backup").toPath(),
                        StandardCopyOption.REPLACE_EXISTING
                    );
                    backed.add(n);
                }
                Files.move(files.get(n).toPath(), target.toPath(), StandardCopyOption.REPLACE_EXISTING);
                moved.add(n);
                receipt(target);
            }
        } catch (Exception e) {
            for (String n : moved) {
                new File(dir, n).delete();
                new File(dir, n + ".verified").delete();
            }
            for (String n : backed) {
                File old = new File(dir, n + ".backup");
                Files.move(old.toPath(), new File(dir, n).toPath(), StandardCopyOption.REPLACE_EXISTING);
                receipt(new File(dir, n));
            }
            throw e;
        }
        for (String n : backed) new File(dir, n + ".backup").delete();
    }

    public void install(Progress progress) throws Exception {
        prepare();
        int done = count();
        for (String n : FILES) {
            if (present(n)) continue;
            File tmp = new File(dir, n + ".part");
            if (dir.getUsableSpace() < MAX_FILE + 100000000L) throw new IOException(
                "Libère au moins 550 Mo pour poursuivre le téléchargement"
            );
            HttpURLConnection c = (HttpURLConnection) new URL(BASE + n).openConnection();
            c.setConnectTimeout(15000);
            c.setReadTimeout(45000);
            c.setRequestProperty("User-Agent", AppInfo.USER_AGENT + " map download");
            c.setRequestProperty("Accept-Encoding", "identity");
            try {
                if (c.getResponseCode() != 200) throw new IOException(
                    "Serveur de cartes indisponible ; réessaie plus tard"
                );
                long expected = c.getContentLengthLong();
                if (expected > MAX_FILE || (expected >= 0 && expected < 200)) throw new IOException(
                    "Réponse de cartes invalide"
                );
                long count = 0,
                    last = 0;
                try (InputStream in = c.getInputStream(); FileOutputStream out = new FileOutputStream(tmp)) {
                    byte[] b = new byte[65536];
                    int k;
                    while ((k = in.read(b)) != -1) {
                        if (Thread.currentThread().isInterrupted()) throw new IOException(
                            "Téléchargement interrompu"
                        );
                        count += k;
                        if (count > MAX_FILE) throw new IOException("Carte trop volumineuse");
                        out.write(b, 0, k);
                        if (count - last > 1048576) {
                            progress.send(
                                "France : " +
                                    done +
                                    "/" +
                                    FILES.length +
                                    " cartes · " +
                                    n +
                                    " · " +
                                    count / 1000000 +
                                    " Mo"
                            );
                            last = count;
                        }
                    }
                    out.getFD().sync();
                }
                if (expected >= 0 && count != expected) throw new IOException("Téléchargement incomplet");
                progress.send("Vérification de " + n + "…");
                validate(tmp);
                promote(Collections.singletonMap(n, tmp));
                done++;
            } finally {
                c.disconnect();
                tmp.delete();
            }
        }
    }

    public void importZip(InputStream input, Progress progress) throws Exception {
        prepare();
        Map<String, File> staged = new LinkedHashMap<>();
        try (ZipInputStream zip = new ZipInputStream(input)) {
            ZipEntry e;
            int entries = 0;
            long total = 0;
            while ((e = zip.getNextEntry()) != null) {
                if (++entries > 48) throw new IOException("Trop de fichiers dans cette archive");
                String path = e.getName();
                if (path.startsWith("/") || path.contains("..") || path.contains("\\")) throw new IOException(
                    "Chemin d’archive invalide"
                );
                if (e.isDirectory()) continue;
                String n = path.substring(path.lastIndexOf('/') + 1);
                if (!allowed(n)) {
                    if (!n.equals("map-pins.json") && !n.equals("README.txt")) throw new IOException(
                        "Archive invalide : sélectionne le ZIP de cartes RD5, pas un ZIP contenant des ZIP"
                    );
                    byte[] b = new byte[8192];
                    int k;
                    long skipped = 0;
                    while ((k = zip.read(b)) != -1)
                        if ((skipped += k) > 65536) throw new IOException("Métadonnées trop volumineuses");
                    continue;
                }
                if (staged.containsKey(n)) throw new IOException("Carte présente deux fois");
                File tmp = new File(dir, n + ".import");
                staged.put(n, tmp);
                long bytes = 0,
                    last = 0;
                try (FileOutputStream out = new FileOutputStream(tmp)) {
                    byte[] b = new byte[65536];
                    int k;
                    while ((k = zip.read(b)) != -1) {
                        if (Thread.currentThread().isInterrupted()) throw new IOException(
                            "Import interrompu"
                        );
                        bytes += k;
                        total += k;
                        if (bytes > MAX_FILE || total > 2000000000L) throw new IOException(
                            "Archive trop volumineuse"
                        );
                        out.write(b, 0, k);
                        if (bytes - last > 1048576) {
                            progress.send("Import : " + total / 1000000 + " Mo");
                            last = bytes;
                        }
                    }
                    out.getFD().sync();
                }
                progress.send("Vérification de " + n + "…");
                validate(tmp);
            }
            if (staged.isEmpty()) throw new IOException("Aucune carte RD5 dans cette archive");
            promote(staged);
        } finally {
            for (File f : staged.values()) f.delete();
        }
    }
}
