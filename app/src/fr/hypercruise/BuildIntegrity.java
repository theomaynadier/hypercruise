package fr.hypercruise;

import android.content.Context;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import java.io.*;
import java.security.MessageDigest;
import java.util.*;

final class BuildIntegrity {

    private static final String CERT = "671d425a9af88f3ebba6b04b0e9225c02e2fded9704a22e3f6990c49d4d3d929";
    private static final Map<String, String> EXPECTED = new HashMap<>();

    static {
        EXPECTED.put("app.js", "18b94cd83a524682814690d470e693a158e33d6677d8d7c4e113064af40ed94c");
        EXPECTED.put("appearance.js", "cc00a4eb55e7b6afc5c8efbfc93c4fb3c82090ebd15a25ee1f64f21a6fcbf44e");
        EXPECTED.put("chrome.js", "254e8a24d5db9c9e2a435249ea27bfd5611247a8569e62165851d274fd3bdf73");
        EXPECTED.put(
            "compromise-options.js",
            "97291e391706728553da86ab6841e61d15309ea78384cca381ee370a8d7a8c92"
        );
        EXPECTED.put("core.js", "cf7c6ddecdea0755b610775d4ebcbd356290345ffcdca988405d45efa71634a9");
        EXPECTED.put("danger-data.js", "e08f3ed72d66b0207df13c191967d4df49d2b996ebdab544a4546802273d19cd");
        EXPECTED.put("danger-map.js", "5ba88425dfeee89f9102e25e2da4594a8cc004042a37ab69ea96993badc23e96");
        EXPECTED.put("danger-zones.js", "2398d81ed544ef341214764c35fd42bc59640b03939ab632ab97a47398d76863");
        EXPECTED.put("design.css", "49ac4866e4cb6546b9962699a9b9e6541d868a1b6b61c6d92e76ec8aeb952297");
        EXPECTED.put(
            "extreme-optimizer.js",
            "abf98d8b005842ade81bb7370f01a775051cb5f4fc39642da969e7ef14bf4e0f"
        );
        EXPECTED.put("guidance-voice.js", "52a65bad62e619d579c9e12093c99989cf86fe1bae89d2641512533fb3037504");
        EXPECTED.put(
            "hyper-map-style.js",
            "963a0ad42b4a537308275291dc084ddb2c22c3fca38a6f5e20af83f732dcb97c"
        );
        EXPECTED.put("icons.js", "2920070a360a8d577891ff7e8e368fa2cac1b5f0496301011a0f556ee6ed8686");
        EXPECTED.put("index.html", "b1397853242153f869691eccc48bd150a5d7475b873b1443e817567b3ce50597");
        EXPECTED.put("local-planner.js", "6bf12c5e532c52ddc48742e4c2b59f5630ff701e4707fc5aa83f1330a286bedb");
        EXPECTED.put("main-axes.js", "27c43618e4cc6aa254e97361343e01cf5cb326c0ed4ad57d07dd9fbed91040e8");
        EXPECTED.put("map-adapter.js", "6313c14fdba992475aac0a61709ca6aaf5ab8ea8e1073350447e153b5ed642e9");
        EXPECTED.put("mix-seeds.js", "54f9329fc35fa00602d332523bb06239489b75a339d38d8dd488b6309ec6b06b");
        EXPECTED.put("nav-arrows.js", "2ca0d8cb955959506b9998e905f26a434104ce9537828eb4fe602d01bfc08682");
        EXPECTED.put("nav-camera.js", "00022432989d6b6e0a1a3c8d192a27fb3894005f6422087b143ce17a7f4edbaf");
        EXPECTED.put("nav-motion.js", "dc4ed683ff4f56da8dd4f58cf98949f39c38f807853367da0059f959ed29c044");
        EXPECTED.put("nav-policy.js", "2215e75674cb84603ac2ad1c84013edb0c42c86db48bd86c7f810622d3e0f32b");
        EXPECTED.put("planner.js", "203f8c68fb8007562f6014693ab4a1c161e4747efa16beeedfeca5b31af0e80e");
        EXPECTED.put("recorder.js", "1eeb6b2b8eb680cf6711051b4b4abfad58f976156e982bfd78f7138f6302bd25");
        EXPECTED.put("reroute-policy.js", "dc84aeab7316e106622b015e8c49c4099e8aff2b27c8ed2a95911086c5767349");
        EXPECTED.put("reroute.js", "ef59910a87c288ce575bb5517c91e64f31e898a3fc77100b00c6f70c9b1057ae");
        EXPECTED.put("route-selector.js", "f9bc9355e0dcf258948fdd2c49f4f75b9658d0b8b5964012d52d1717e772975b");
        EXPECTED.put("route-traffic.js", "cc565a7bd8b32ca0d083fb1c72ce7b298e66d7b30fc9bb51fb45864fcf22b71c");
        EXPECTED.put("speed-limit.js", "47eb3c1f8e28da39197893429919bc8fea8f2d9346c9f43f436ae360207feed6");
        EXPECTED.put("style.css", "f464329ffa7c5963c1fa17f0c97fc82983c19793cd44831553eae194b524f76f");
        EXPECTED.put("toll-cost.js", "80eaa90f6b1e78510d59e58087074ceb2ffa965e71151cbfaa706803e87710a3");
        EXPECTED.put("toll-data.js", "adcc0d31c3fcd5c3fcfb9c1e9c5a6583fbd23b51aafcd0663dddc4bddcedae0b");
        EXPECTED.put("toll-report.js", "4f1a687e6dceae9d6843a502339ce9cf03dce006890a537c4b21584f1569bb69");
        EXPECTED.put("toll-rules.js", "7730ab02f3006180badd7a251c886fe003955548b4fd708d8a9a8bcf52d5c882");
        EXPECTED.put("traffic-engine.js", "ec85baba6f99b442af24811dd3c7b81e605ec789b996d30fecc317a0c22a5caf");
        EXPECTED.put(
            "traffic-reference.json",
            "32ce6b59ac86c86553488ba179cf722e3e102d1513beaadd2d3edd5d9e5f5d98"
        );
        EXPECTED.put(
            "traffic-sections.json",
            "249a1f9b3535f233bc8cf40abef0818429a0d0dc828e13acd90e9e315241adf4"
        );
        EXPECTED.put("traffic-tomtom.js", "6ea8618a15d6878c4906768e288b316f713c4a70d0899c9337c940d59271020f");
        EXPECTED.put("traffic.js", "486f8332250b103421c6aba8ce21202472931cd7e539df849b16b0c15ba34ffa");
        EXPECTED.put(
            "voice/fr/arrive.ogg",
            "16932b94328b7522e6d17739d2473689f648da93d28025f336c8d70a79dbc900"
        );
        EXPECTED.put(
            "voice/fr/catalog.json",
            "86c4ca79210f59c28c2b3b4f31262ff4b88a1b89fccf8745fda5300618a632e8"
        );
        EXPECTED.put(
            "voice/fr/continue_100.ogg",
            "fa0c9528c4d92c8a805465af583e8d82cedfe3fa20824ec6c69782addf8d24c1"
        );
        EXPECTED.put(
            "voice/fr/continue_200.ogg",
            "91c4327f94abc7959e29c47c47b5007f24d12dfedae77595e9260a174af22ee3"
        );
        EXPECTED.put(
            "voice/fr/continue_300.ogg",
            "0741c064c88f3c7bd19e09e70454e2a29ec2a06320a187d05c463e66d1335281"
        );
        EXPECTED.put(
            "voice/fr/continue_500.ogg",
            "0e30a42fb24aab65af7125c74663e262924d052afe04490c62c628b7e4540270"
        );
        EXPECTED.put(
            "voice/fr/continue_800.ogg",
            "70578da6c4e5841976895dc1f29162eddb75b6571da7409371cdd85cf919646b"
        );
        EXPECTED.put(
            "voice/fr/continue_now.ogg",
            "fbfbac720afa2a76e12fe9228f818c13cd374cbfe137649ffbbdd869346f950b"
        );
        EXPECTED.put("voice/fr/demo.ogg", "9ca66cfed4e951499ebcc44990963cac91182e7f99f49bf4cd3e4a0421254ed4");
        EXPECTED.put(
            "voice/fr/exit_left_100.ogg",
            "ecb9decfc263b6dc24fce1e96b7a1e30c8a66948edd6148255b0c6c12827f8f1"
        );
        EXPECTED.put(
            "voice/fr/exit_left_200.ogg",
            "537d4b66ab04c9b958eb00c70fffd3007173c8dc0b94a3bdc5a54d4a3828ab75"
        );
        EXPECTED.put(
            "voice/fr/exit_left_300.ogg",
            "ee7f7394de4809680962fa8760a1147f10bf582d1f2bd3b55326a46f7ced9d3c"
        );
        EXPECTED.put(
            "voice/fr/exit_left_500.ogg",
            "8119b889e8e4c9757346ba624912703bd12f3e11df7cd5616e66a604f74e639e"
        );
        EXPECTED.put(
            "voice/fr/exit_left_800.ogg",
            "ad09357e88d739efe06ba378e6fd19cde65c95c9dc5a11d91afc657677efb660"
        );
        EXPECTED.put(
            "voice/fr/exit_left_now.ogg",
            "7767a82fc780b8b2c1b2f928fa1362045980a1f55f65346fe9fedbf40189a494"
        );
        EXPECTED.put(
            "voice/fr/exit_right_100.ogg",
            "91c7b9bcdb50c8c2c6c3e451631786c641b0ba1da5fd1515ab7c8bbf0b962918"
        );
        EXPECTED.put(
            "voice/fr/exit_right_200.ogg",
            "714f4dafefd14892912eaaf4aa7269a0b34f2f0220936a4f309b6463829e4ac6"
        );
        EXPECTED.put(
            "voice/fr/exit_right_300.ogg",
            "4d9477e206225500f06d8994ddb17a90eed780106b9ace2585dc6778d3559513"
        );
        EXPECTED.put(
            "voice/fr/exit_right_500.ogg",
            "c7ea33e346bcbedd52bef4902dbcc0697b8f878c65cf4d7ede4dd206e90fe367"
        );
        EXPECTED.put(
            "voice/fr/exit_right_800.ogg",
            "e2b87a342f9d20ab7aa74ac678b646a53011f5f342dde5117593999b1ecb7301"
        );
        EXPECTED.put(
            "voice/fr/exit_right_now.ogg",
            "f14c75924d7c43c1a522cfca71b269335e0e06f9302e4cbed7c9432f320111a4"
        );
        EXPECTED.put(
            "voice/fr/gps_found.ogg",
            "5c70b7c6aa503785180711f18b297ff4bb28dfeb04aff56ffb484da52a854beb"
        );
        EXPECTED.put(
            "voice/fr/gps_lost.ogg",
            "0f844ebd039e11282a11260a081372800237811f6327080b19d5e6dfce639f44"
        );
        EXPECTED.put(
            "voice/fr/keep_left_100.ogg",
            "ec5576c7ee5fa153fedfffe5a8e067c0fd7cefcc871043536b1b8e2b52d6de8c"
        );
        EXPECTED.put(
            "voice/fr/keep_left_200.ogg",
            "1816c863c6bcdcbf8f30a34287cec39f8edd2888ee3ba72716e20c10bd821a37"
        );
        EXPECTED.put(
            "voice/fr/keep_left_300.ogg",
            "a4b6236b640b0d4867f740099f559fdcb446958ba08bfa1606bc2dc46f77100d"
        );
        EXPECTED.put(
            "voice/fr/keep_left_500.ogg",
            "e2a359c0ca8ac8012960e7bcc80e6bd187abbc95a529e916fb6930363f55c738"
        );
        EXPECTED.put(
            "voice/fr/keep_left_800.ogg",
            "875d4aebb35a4bc18235873b08e3a84ee0f3932f09ad79a24397a62526368ec0"
        );
        EXPECTED.put(
            "voice/fr/keep_left_now.ogg",
            "3b80dc621980a094a7247bf8f2710fc180b3ec2c913993e1aec08df95faa3fd6"
        );
        EXPECTED.put(
            "voice/fr/keep_right_100.ogg",
            "805f4347c66447bf9522f29114540a4f72d8a5f7097a25caf7c3a094b24d92ff"
        );
        EXPECTED.put(
            "voice/fr/keep_right_200.ogg",
            "0cd0aec8f0ddb5c28ce34034f3ee4ef34cafa63f51c84d408b0fe8fd5d72f985"
        );
        EXPECTED.put(
            "voice/fr/keep_right_300.ogg",
            "0acf3e28e1f272c6803901aaa2d96030aa032fcd06944834b5e151404331b762"
        );
        EXPECTED.put(
            "voice/fr/keep_right_500.ogg",
            "c9d0d4fb3de4f4d2df4fceaabc893849563f1758509b5f79edc343c0591487d3"
        );
        EXPECTED.put(
            "voice/fr/keep_right_800.ogg",
            "93297adab6ceffc7112fdf4cf2fe63bb968158a6dc134bfaf4289723397b700e"
        );
        EXPECTED.put(
            "voice/fr/keep_right_now.ogg",
            "57cac2509fffea93fac1274ea5c1bd89a55d2a84714393c3101bb57a1f5b5d63"
        );
        EXPECTED.put(
            "voice/fr/left_100.ogg",
            "53b6d807f54890cb40f778e8830b44085a0fc82b1417d6a1ee64bae314e5cc3d"
        );
        EXPECTED.put(
            "voice/fr/left_200.ogg",
            "a0b7ba0b285b3522afbc18d9cf4e4ab529af2ecac22485660ef73dc5c3006901"
        );
        EXPECTED.put(
            "voice/fr/left_300.ogg",
            "0109c82656c9d5b1188de5f59c1539493c7157e36cfe281fc915f86e3d263b84"
        );
        EXPECTED.put(
            "voice/fr/left_500.ogg",
            "f66ce8e2425f5a737c6c64538ecb95e5db895c5884d7345f12945ced0517d652"
        );
        EXPECTED.put(
            "voice/fr/left_800.ogg",
            "b3dbbd29dfb3f2ee5a96f521f868cacd129f7b35d95c02bc98880072bb571c07"
        );
        EXPECTED.put(
            "voice/fr/left_now.ogg",
            "b429f825da4a1324a38f74cac6e7ab239f5ae7058f29b0bc3e65f62799bbff62"
        );
        EXPECTED.put(
            "voice/fr/merge_100.ogg",
            "e6203b64e4f1cdacfbea86671cbf3f8853b35cb75c30766495d77d8d095e360d"
        );
        EXPECTED.put(
            "voice/fr/merge_200.ogg",
            "2a845690af318ca4d82e6c025ac8a0b3ac69152c52b2463271aca320ba4e80fd"
        );
        EXPECTED.put(
            "voice/fr/merge_300.ogg",
            "987ac999cdcc907a11aa2eb1410e6d40b40593b662705b012d4654db47a988ed"
        );
        EXPECTED.put(
            "voice/fr/merge_500.ogg",
            "dbfaa45fbd3f90b9cfc03a078f2409c8bd4ee71bea561fd9803d7375cdd9c8b1"
        );
        EXPECTED.put(
            "voice/fr/merge_800.ogg",
            "674023d7d0372edfcff51f655e9835687fce288b7141518276388d3210ed1f9a"
        );
        EXPECTED.put(
            "voice/fr/merge_now.ogg",
            "4ca918551bde70f50a62ff0b5455f1573b05db0613c4db5cdee1030dd5c5f86f"
        );
        EXPECTED.put(
            "voice/fr/preview.ogg",
            "ac392db8f43df141cf170818ac2eaa2f4943501cd8bda8267302c49c5de0b44f"
        );
        EXPECTED.put(
            "voice/fr/ramp_100.ogg",
            "86ea61ed469418cfd5bf3e7a1f22b2d1cac7cf3784eaa1fe2e645095f8ac24bb"
        );
        EXPECTED.put(
            "voice/fr/ramp_200.ogg",
            "06694a425cac964587a703ac2b4ea4073641fa3b3942346a35c3f0f5e11cf4f9"
        );
        EXPECTED.put(
            "voice/fr/ramp_300.ogg",
            "ffeddba97edab0b13be64d5a8d1cd9bbe0eb2cc5d24f834f22e0cbb1272f2e76"
        );
        EXPECTED.put(
            "voice/fr/ramp_500.ogg",
            "75f731ac09b937b448e5817940f7c3ded98066281fc26428487159c61906e799"
        );
        EXPECTED.put(
            "voice/fr/ramp_800.ogg",
            "c43a31d96ecb6e01304988524841e443dcb785d6d92fe5d6ba0a010fc00c826e"
        );
        EXPECTED.put(
            "voice/fr/ramp_left_100.ogg",
            "55f52ff6febe74a0b04660d27f29bd32a7b88b107622266417f629685d859040"
        );
        EXPECTED.put(
            "voice/fr/ramp_left_200.ogg",
            "64fe2806f98b198127428b62f2cfbbe517e8e9468b64b6047bb7412ee7b8286a"
        );
        EXPECTED.put(
            "voice/fr/ramp_left_300.ogg",
            "3066bb505b5752750f5c4278ae27b9b1ebf30fe4ac1264c3c98a8e57e2bd77ef"
        );
        EXPECTED.put(
            "voice/fr/ramp_left_500.ogg",
            "db19b3cfb342eecb4712225328e8bf6f1160420ade543c92f9b08fb71890b1c6"
        );
        EXPECTED.put(
            "voice/fr/ramp_left_800.ogg",
            "370af1c550340ad1fc8462798ac34492d89a5cdf2bc44deb17c4d7faf56779b2"
        );
        EXPECTED.put(
            "voice/fr/ramp_left_now.ogg",
            "14755ebbe09f29890bc4f0d7ab46f6d2dae0125da55c57ba885178ad2a234e3e"
        );
        EXPECTED.put(
            "voice/fr/ramp_now.ogg",
            "8a6b74290f595db967ad91aa48cbdd7f1b7f7d35417db431a9c6743cffc5cf06"
        );
        EXPECTED.put(
            "voice/fr/ramp_right_100.ogg",
            "6ba6ec2b30559378c9b50890393c2eb64012702e65aad35979ffdb677e2f1c94"
        );
        EXPECTED.put(
            "voice/fr/ramp_right_200.ogg",
            "ce2b5e004eb8e62c2beb67c4f1a063f0a0394c477c1f1b2e71e739f7eed41995"
        );
        EXPECTED.put(
            "voice/fr/ramp_right_300.ogg",
            "e90761342522d894ddfdcb7f702d9e1783246a300430628ab6c6534a71fcc2db"
        );
        EXPECTED.put(
            "voice/fr/ramp_right_500.ogg",
            "bf6d196d379efff5b02b47c3e0f5a495e74de5ffa17950cd051cc65033334dee"
        );
        EXPECTED.put(
            "voice/fr/ramp_right_800.ogg",
            "50e6fc642388f4d9d19b81dae4b2d2bbfc71aa7e6fa23ac87bfe1dd0dcfa131a"
        );
        EXPECTED.put(
            "voice/fr/ramp_right_now.ogg",
            "55cd346584c81ca5efc07af34453418cbfb0812c19f70a1361b1d319c91150a0"
        );
        EXPECTED.put(
            "voice/fr/recalculated.ogg",
            "8e42f6fa56098bbeb54b47894035a304a1f462a60979826ec3955ed90344af14"
        );
        EXPECTED.put(
            "voice/fr/right_100.ogg",
            "c5b78e9273bc9137929957c5f6d82e811733097a5a5d86ed3f29a6ddeb5f3681"
        );
        EXPECTED.put(
            "voice/fr/right_200.ogg",
            "98af21be1dfab97d19eb6b8c83033d60aac0f32818a60232644eade398a502ab"
        );
        EXPECTED.put(
            "voice/fr/right_300.ogg",
            "f82f8e824858f3c486782d5d44b692e98f69cd73456e859b4b3d40b161193b43"
        );
        EXPECTED.put(
            "voice/fr/right_500.ogg",
            "9b221651f1d886090e7e7647c62f437cb58d785b10ebfda85fb706456e28160c"
        );
        EXPECTED.put(
            "voice/fr/right_800.ogg",
            "10f29241c8b36470f3935ac28b5281e66117aea86462a9ee709308c652ca0578"
        );
        EXPECTED.put(
            "voice/fr/right_now.ogg",
            "1209f26ed248ecbe094327475f1e0fb1a8a197ba156606e063a95f7f890f42c4"
        );
        EXPECTED.put(
            "voice/fr/round_1_100.ogg",
            "6566ce85a7a3f60701eb7a57f58446be5ffaf7f2b2201e947d33f4046df53ac8"
        );
        EXPECTED.put(
            "voice/fr/round_1_200.ogg",
            "12a78d999123d7844f89868f92e95934944567d077d874a6df9cd81d568ce645"
        );
        EXPECTED.put(
            "voice/fr/round_1_300.ogg",
            "a23f9950863e0a0fc9476000a9b6815ed7092fefc8c662cbbe4cc0ede0970b04"
        );
        EXPECTED.put(
            "voice/fr/round_1_500.ogg",
            "2f16c847de6ac467b203384aac32912b787cff7c3022ed54902e8a4809e4d6d7"
        );
        EXPECTED.put(
            "voice/fr/round_1_800.ogg",
            "72dcab72c06b20c6ce8fc8d24394c419757cba194510e7154ad7dd676dfa80a8"
        );
        EXPECTED.put(
            "voice/fr/round_1_now.ogg",
            "220223ec6e1a405f64fba611afc615c9e4e08fe4cc05eb2b5f7e84ad2fdbbfb5"
        );
        EXPECTED.put(
            "voice/fr/round_2_100.ogg",
            "ff0774e6457fbc56f4da37d09407fc12c608ab101ea126537cc014e46e323d67"
        );
        EXPECTED.put(
            "voice/fr/round_2_200.ogg",
            "19c6e97186e9725b66eebfc0ea8c67d63da320b2d239e0b583732b174f19b4cf"
        );
        EXPECTED.put(
            "voice/fr/round_2_300.ogg",
            "2ffeed25c459b3ec50216ba08948b24cb5dad8314e9077522f86dec7e9c70c75"
        );
        EXPECTED.put(
            "voice/fr/round_2_500.ogg",
            "cf9acca7244f6a62f178eebf080beb727a691d543d353d0e7e683e7bf7784deb"
        );
        EXPECTED.put(
            "voice/fr/round_2_800.ogg",
            "c95b9ecfd4f34579eeb43dc18568f8c96c16cd4da6e5431f5d6e7e0f3fcc689f"
        );
        EXPECTED.put(
            "voice/fr/round_2_now.ogg",
            "a6141db0ed3a8562d6264594538853e099803d1b131c677d80a4531073663e72"
        );
        EXPECTED.put(
            "voice/fr/round_3_100.ogg",
            "4972629427c22e52fd048b14b189b5f6ea114c0e70c150272318a9c6ffa5fd99"
        );
        EXPECTED.put(
            "voice/fr/round_3_200.ogg",
            "a3f6bce1c365862f1df25ad6ee6aa6a946ae9e89519e7c98b743e99122c71517"
        );
        EXPECTED.put(
            "voice/fr/round_3_300.ogg",
            "e08dcd190ce77040909b75d13a2893b3a3cbdc599005d70d91115a43ff17bf60"
        );
        EXPECTED.put(
            "voice/fr/round_3_500.ogg",
            "f46d946d770a35d7cbe492ce3be812c66c0da9a9fae169e7f85d4774d512268e"
        );
        EXPECTED.put(
            "voice/fr/round_3_800.ogg",
            "aafea6c541fe1c3db4f2579c624050c0bf87bcc18ede1306ccf1113548db35e2"
        );
        EXPECTED.put(
            "voice/fr/round_3_now.ogg",
            "a8f5ff1c1f7efa6b778f28789ffcd32a2647919e7dfb80334612d1db3e9f409a"
        );
        EXPECTED.put(
            "voice/fr/round_4_100.ogg",
            "25611d42eeb452d83e6a7bc5b749b1cbd956e65c221352d79ccded4a1b7eee7f"
        );
        EXPECTED.put(
            "voice/fr/round_4_200.ogg",
            "3e519a559527b505a649e068402766cb752cdbbeb0983c02cf33b7f967aa5dfd"
        );
        EXPECTED.put(
            "voice/fr/round_4_300.ogg",
            "ef9644752137902ea94c2749686d66597eb2a50f942ce1ee4b31ba1c7fce6072"
        );
        EXPECTED.put(
            "voice/fr/round_4_500.ogg",
            "c1e62c52dd46389a875dcc5ce2e71e2959c36341814b6fe22e71998030dea185"
        );
        EXPECTED.put(
            "voice/fr/round_4_800.ogg",
            "18f675e7cd9479bd7372e4ea6a0bdb4a4046b05157edd9038af729c957c4118c"
        );
        EXPECTED.put(
            "voice/fr/round_4_now.ogg",
            "16caad91d575e67f91effd2f2083aa76fd0664123b634d65e2fe530bfd5e0613"
        );
        EXPECTED.put(
            "voice/fr/round_5_100.ogg",
            "f58310a41043ae6ab7b4ea2f4981b4b9472a30a51332535090dc2e7113ca992b"
        );
        EXPECTED.put(
            "voice/fr/round_5_200.ogg",
            "aded001732ce8ea519249e647a17d88195bf040c5c56321fea282f23ac13491d"
        );
        EXPECTED.put(
            "voice/fr/round_5_300.ogg",
            "838440687c4d4e3c84d5929b4a2166c6e21d35fe675355b1ae60bfee96e89296"
        );
        EXPECTED.put(
            "voice/fr/round_5_500.ogg",
            "e44020357a610f09c77e7ec33aed93003c653db1a2b2488ab638803c103567c6"
        );
        EXPECTED.put(
            "voice/fr/round_5_800.ogg",
            "9c9928f5e45f97213475fb5ad878f101d9d30cc3869f93c2bb722c09d9052e57"
        );
        EXPECTED.put(
            "voice/fr/round_5_now.ogg",
            "14cc20f1ef73c3be7e5b87635ace03d4ce0f19358a753a816a2eefe35af27837"
        );
        EXPECTED.put(
            "voice/fr/round_6_100.ogg",
            "048aaa33371bc2681654c0449c6b93592dd796233268a0323054ee8e6c2d910c"
        );
        EXPECTED.put(
            "voice/fr/round_6_200.ogg",
            "3878394d2e142e5613953f41ad410a0dc55e558bda8f6d25d4a950ef15d8bfb7"
        );
        EXPECTED.put(
            "voice/fr/round_6_300.ogg",
            "d6f7a3007dc4d3dccf479aab7c2de3e088b0ac4bfc02986b1a00520e30f55650"
        );
        EXPECTED.put(
            "voice/fr/round_6_500.ogg",
            "31984460d80983bae525a49dad13e03aa43b6c31d3b78d324add61bf60f70e74"
        );
        EXPECTED.put(
            "voice/fr/round_6_800.ogg",
            "220ebedfbfecf837cc6bac28af3ccb65660e0d5e00d56a6838168c773a4a5ee5"
        );
        EXPECTED.put(
            "voice/fr/round_6_now.ogg",
            "7e560d512b80fdf25cbf2fe9ef04548dbc80373632ca66d32130c6b10aabe6d6"
        );
        EXPECTED.put(
            "voice/fr/round_7_100.ogg",
            "846fa027d6cffe8093d3e9b88d2c67c70cac8c907ebeee11de88be7de43015f4"
        );
        EXPECTED.put(
            "voice/fr/round_7_200.ogg",
            "864aecbc472d0d53e4b10ad57a6c3ff120f15b3c85d7efc1b6ebdb3a9435ef79"
        );
        EXPECTED.put(
            "voice/fr/round_7_300.ogg",
            "cd904930ae661029a6b3bd0bc9dbcd6a252e15165bb296ff557776ca1b2078aa"
        );
        EXPECTED.put(
            "voice/fr/round_7_500.ogg",
            "578cfb7f2b3f9faf13139ca87f0b30cd5391236be3560141424f0d289e0c65f6"
        );
        EXPECTED.put(
            "voice/fr/round_7_800.ogg",
            "efefd9b0b55797d7b5653c54904acf3db9cb544e63c9c4eb689b81d5e8701e2f"
        );
        EXPECTED.put(
            "voice/fr/round_7_now.ogg",
            "078c03b3b0d1795a5db13b42d8e1823bc3354f05f9b1ce843e824d4ce3ba74ad"
        );
        EXPECTED.put(
            "voice/fr/round_8_100.ogg",
            "3eb02811d284189576417cfb7916a9728d069043f841699628363a28b7f435e2"
        );
        EXPECTED.put(
            "voice/fr/round_8_200.ogg",
            "39136226ffe5ccc669be0dba0cf2e5f22eb99d1467a8a5d0d770aca90acc5355"
        );
        EXPECTED.put(
            "voice/fr/round_8_300.ogg",
            "0f3998423bc5d8fac0aa70bddbc2eb5b06afbe3aad966ec1beef7ae1742fef51"
        );
        EXPECTED.put(
            "voice/fr/round_8_500.ogg",
            "26e6b82534d1479025cc4f1f2f7b3c70955e862ab1807f33e3d844fe392549e4"
        );
        EXPECTED.put(
            "voice/fr/round_8_800.ogg",
            "132506b843d4fc114f6384aeb0e3ff8c58964730cff26ebb3b180d558970c27f"
        );
        EXPECTED.put(
            "voice/fr/round_8_now.ogg",
            "803e07198b9e3cdf0e1d4e72725a9d89fe25ae10774c7ed947301017a36a9091"
        );
        EXPECTED.put(
            "voice/fr/round_exit_100.ogg",
            "d911dd270851950e0e1482221154b15f2cb70f500d31c758c0401a553207d2f8"
        );
        EXPECTED.put(
            "voice/fr/round_exit_200.ogg",
            "ccf14bed038067d3647eee70782874e2e2cb78bef2e6a8045908495a5360b89c"
        );
        EXPECTED.put(
            "voice/fr/round_exit_300.ogg",
            "9b260533437d1d5cb96d9878b32843f8c5b92878c95196bfbbd87fac45a4beb9"
        );
        EXPECTED.put(
            "voice/fr/round_exit_500.ogg",
            "7638ce5f089a517e19d11d4f89e1c9e3b1def5f257cd25c60541b903960acae3"
        );
        EXPECTED.put(
            "voice/fr/round_exit_800.ogg",
            "558a59e2ef6ea98de11c28f90a7e85018d01b1fbf3ccda487189cd3370a6dcda"
        );
        EXPECTED.put(
            "voice/fr/round_exit_now.ogg",
            "3761941ef0438b5998a9499ae6d7956ace4e2dd4825ff7d78191f3db16f3ac24"
        );
        EXPECTED.put(
            "voice/fr/roundabout_100.ogg",
            "978d26152ddbc4309d38572475c5b091c333e42df4c6c6918c7900a0ef41dc30"
        );
        EXPECTED.put(
            "voice/fr/roundabout_200.ogg",
            "eba2dc94384fc925431ce69e4401c97b63e71b3491afdd6aa98d2960443259c6"
        );
        EXPECTED.put(
            "voice/fr/roundabout_300.ogg",
            "8490bf91cf9cff9446f222c25de1f651812b3753e42db16a1bb341f3e7472367"
        );
        EXPECTED.put(
            "voice/fr/roundabout_500.ogg",
            "ce89bb04cde175f8041512c26ceafe28711e913ccf91603a230cfc804ebb6f7c"
        );
        EXPECTED.put(
            "voice/fr/roundabout_800.ogg",
            "bdc3c87a68a2c05f79d4fde044be493bfdefb23f4064a3661d1a3bde818e887e"
        );
        EXPECTED.put(
            "voice/fr/roundabout_now.ogg",
            "b8bc7f0f26a4cb0df36ed5f70aa9f3f0628f44927e16a153321e2503f34057a5"
        );
        EXPECTED.put(
            "voice/fr/sharp_left_100.ogg",
            "aabe79f75a08eb0e348e36cf4f6ab67aff5fcd0160e0499bbc4994660bcfa197"
        );
        EXPECTED.put(
            "voice/fr/sharp_left_200.ogg",
            "ffa47d1f0bcc02dbb49cbc210161fa69288ada6de0750a56f15518d063ec28b7"
        );
        EXPECTED.put(
            "voice/fr/sharp_left_300.ogg",
            "5075a496267c7a5690965c326d6281b39669a567ae7998eb2a1621feffbf83d2"
        );
        EXPECTED.put(
            "voice/fr/sharp_left_500.ogg",
            "d1760417257e4de8948216c1a9c68dd94c9ad5d19c627be172dfec03a21c433e"
        );
        EXPECTED.put(
            "voice/fr/sharp_left_800.ogg",
            "0d33cc88fb5059f79512cefe6b1aa0837801f0d4c23853b883532465274fe482"
        );
        EXPECTED.put(
            "voice/fr/sharp_left_now.ogg",
            "9cb0ccf40063cb2d449bbf689c3c1c1dbd59f5bd463ec034381815175ab20f2b"
        );
        EXPECTED.put(
            "voice/fr/sharp_right_100.ogg",
            "dac9899f59a3872cce96124d655f8869d8ca4ab634c299f91add34c7cf9d2d9e"
        );
        EXPECTED.put(
            "voice/fr/sharp_right_200.ogg",
            "0dc742585988fee4a098ba2e7f563b25baba122f589bfb1fc8990ff33dbb4c10"
        );
        EXPECTED.put(
            "voice/fr/sharp_right_300.ogg",
            "b2a9ca40ede688c62a42c1f3d71a7a5ceb1af711baa0bed792edd7d8d3b82760"
        );
        EXPECTED.put(
            "voice/fr/sharp_right_500.ogg",
            "bb0195786bac5cbbc82a787c1e9fd6aa16a2e8de5877e67bba85be106d00e0a2"
        );
        EXPECTED.put(
            "voice/fr/sharp_right_800.ogg",
            "0dc49669ff90c99a348b4e37bb14ff8a5cba21ac5d02906e44eead5b8c00a03a"
        );
        EXPECTED.put(
            "voice/fr/sharp_right_now.ogg",
            "96c97919486c192c795622a5189c70f89bf5c2365eaa08f8f40fe3d52ed893b5"
        );
        EXPECTED.put(
            "voice/fr/slight_left_100.ogg",
            "17c235a57430862e094d42cfc81feaafe0296517cae9cbc4265d0ec03c12018a"
        );
        EXPECTED.put(
            "voice/fr/slight_left_200.ogg",
            "749718a5c56ce47f3b4018d7e66b3e6ce5267f59850cdfe913d5cec3acf0b184"
        );
        EXPECTED.put(
            "voice/fr/slight_left_300.ogg",
            "a41f24521745202db7a4b7fa1aa037f211b798d9d6c95031bd13df0d71a5a502"
        );
        EXPECTED.put(
            "voice/fr/slight_left_500.ogg",
            "60a701c3dd1c98d5d094f161446269d0fa450b4e2e1ef2caf44c5bd3bea5803e"
        );
        EXPECTED.put(
            "voice/fr/slight_left_800.ogg",
            "b9fd0fbfed5671404bd337154e418fbf52d8d666b76168528e9e8dae3bb4c691"
        );
        EXPECTED.put(
            "voice/fr/slight_left_now.ogg",
            "136f0e9f533d4489fd7159744922b12c0f170c6e43db9e92a1e802a57bfeb857"
        );
        EXPECTED.put(
            "voice/fr/slight_right_100.ogg",
            "eb1d9e1ce9ede4b497a31d682b9bd0abc7b9a3feb50331f53cc567a49147ea41"
        );
        EXPECTED.put(
            "voice/fr/slight_right_200.ogg",
            "2eb0d6ac9dea757808b5cbd0a0136e06c90709ae6ffdb8000e1ad9f12272df56"
        );
        EXPECTED.put(
            "voice/fr/slight_right_300.ogg",
            "39ba9c06f4018a2f689841c31c06585d640a00ed1884402fcccf65d083b1b1a7"
        );
        EXPECTED.put(
            "voice/fr/slight_right_500.ogg",
            "c2fff61a43ed09a011d04e2939ff61c29e6a74bca7ea91eaae33fabaa53ee15c"
        );
        EXPECTED.put(
            "voice/fr/slight_right_800.ogg",
            "250be84a922dba0fcdf73cbd1a9f1f85475e893bcb435da4e0106169d500b209"
        );
        EXPECTED.put(
            "voice/fr/slight_right_now.ogg",
            "878fd6b81024cfa3e72423920f997387149a3ea1f47e011118c1f0e594633a92"
        );
        EXPECTED.put(
            "voice/fr/start.ogg",
            "2cfe69076074b3dc7d6e7547f822c937233d05164836b2cc5790365dc2f59b08"
        );
        EXPECTED.put(
            "voice/fr/uturn_100.ogg",
            "91af66654e3565f55615f70512947f429db2d72379a61008f182f7051bb5de8c"
        );
        EXPECTED.put(
            "voice/fr/uturn_200.ogg",
            "97a7e9b4411577909c0265b613cf6ab863897d56f3391d05f888f671d8fafcac"
        );
        EXPECTED.put(
            "voice/fr/uturn_300.ogg",
            "6ddd63012527a69930eedfedd3826762f1233d136739ff594acad25e7d6e4f79"
        );
        EXPECTED.put(
            "voice/fr/uturn_500.ogg",
            "b5481dd667f269ed45ba66c16f1f9e2822c1f9bad396126add67326610bfa0f8"
        );
        EXPECTED.put(
            "voice/fr/uturn_800.ogg",
            "bfae5879838a47f204cdefdf395576afa0e7833bab54c68659bb57e1bfb93384"
        );
        EXPECTED.put(
            "voice/fr/uturn_now.ogg",
            "846832f908d0c5abc47284a0913aed5ebb4824eb4bb1c8b507da7f6c2b602315"
        );
    }

    private static String sha(byte[] bytes) throws Exception {
        byte[] h = MessageDigest.getInstance("SHA-256").digest(bytes);
        StringBuilder b = new StringBuilder();
        for (byte x : h) b.append(String.format(Locale.ROOT, "%02x", x & 255));
        return b.toString();
    }

    static boolean verifySigner(Context c) {
        try {
            if (
                (c.getApplicationInfo().flags & android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE) != 0
            ) return false;
            Signature[] signers = c
                .getPackageManager()
                .getPackageInfo(c.getPackageName(), PackageManager.GET_SIGNING_CERTIFICATES)
                .signingInfo.getApkContentsSigners();
            return signers.length == 1 && CERT.equals(sha(signers[0].toByteArray()));
        } catch (Exception e) {
            return false;
        }
    }

    static InputStream checkedAsset(Context c, String path) throws Exception {
        InputStream in = c.getAssets().open(path);
        String expected = EXPECTED.get(path);
        if (expected == null) return in;
        try (InputStream owned = in; ByteArrayOutputStream out = new ByteArrayOutputStream()) {
            byte[] buf = new byte[16384];
            int n;
            while ((n = owned.read(buf)) != -1) out.write(buf, 0, n);
            byte[] data = out.toByteArray();
            if (!expected.equals(sha(data))) throw new SecurityException(
                "Protected resource integrity failure"
            );
            return new ByteArrayInputStream(data);
        }
    }
}
