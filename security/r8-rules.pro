# Android framework entry point; other members may be optimized and renamed.
-keep,allowoptimization class fr.hypercruise.MainActivity { public <init>(); }
# WebView invokes annotated public methods by name.
-keepclassmembers,allowoptimization class fr.hypercruise.MainActivity$Bridge {
    @android.webkit.JavascriptInterface public <methods>;
}
-keepattributes RuntimeVisibleAnnotations,AnnotationDefault
# BRF profiles instantiate KinematicModel by name. Retain package access.
-keeppackagenames btools.router
-keep,allowoptimization class btools.router.KinematicModel { <init>(); }
# Missing references must fail the build; no blanket dontwarn.
# Service de guidage déclaré dans le manifest (aucune règle générée depuis le manifest).
-keep class fr.hypercruise.NavigationService { <init>(); }
