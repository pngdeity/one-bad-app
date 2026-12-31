# Keep JavaScript interface methods callable from the WebView
-keepclassmembers class com.onebadapp.hole.SensorBridge {
    @android.webkit.JavascriptInterface <methods>;
}
