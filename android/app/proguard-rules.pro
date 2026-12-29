# SiftTab Android R8/ProGuard rules
-keepattributes *Annotation*
-keepclassmembers class * extends android.webkit.WebViewClient { *; }
-keepclassmembers class * extends android.webkit.WebChromeClient { *; }
-dontwarn javax.crypto.**
