package fr.hypercruise;

import android.content.Context;
import java.io.InputStream;

/**
 * Version de développement : aucun épinglage.
 *
 * <p>Le build release ({@code ./build.sh release}) remplace cette classe par une version générée dans
 * {@code build/generated/} par {@code security/generate-integrity.py} : elle épingle le certificat de
 * signature historique et le SHA-256 de chaque asset protégé. Ne pas coller de hachages ici.
 */
final class BuildIntegrity {

    private BuildIntegrity() {}

    static boolean verifySigner(Context c) {
        return true;
    }

    static InputStream checkedAsset(Context c, String path) throws Exception {
        return c.getAssets().open(path);
    }
}
