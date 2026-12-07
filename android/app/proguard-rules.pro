# Keep JNI bridge class and native method names intact for libvoltrex_android.so
-keep class com.voltrexdigital.voltrextv.core.VoltrexCoreBridge { *; }
-keepclasseswithmembernames class * {
    native <methods>;
}
